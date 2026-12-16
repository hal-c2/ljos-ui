//! Baked lightmaps: `BakedLightmap`, `Lightmapper` and the bake behind
//! `--bake-lightmaps`.
//!
//! A bake lays each keyed model's mesh out in a map of its own
//! ([`unwrap`]), traces the scene's light into it ([`bake()`]), smooths
//! the noise of the paths out ([`denoise()`]) and writes the maps and the
//! meshes they are laid out on into one file ([`file`]). A scene that
//! loads the file draws each model by its own mesh, laid out so, with its
//! map: [`geometry`] and [`texture`] make the two. A model drawn by its
//! mesh's sub-meshes has them laid out together in its one map, and each
//! is drawn by its own run of the mesh ([`Part`]).

mod bake;
mod denoise;
pub mod file;
mod trace;
mod unwrap;

pub use bake::{BakeError, Baked, MAX_SIDE, Progress, Stage, bake, denoise};
pub use file::{Entry, FileError, Lightmaps, Part, read, write};

use std::sync::Arc;

use crate::geometry::{ComponentType, CustomGeometry, PrimitiveType, Semantic};
use crate::math::Vec3;
use crate::mesh::Mesh;
use crate::texture::{Filter, PixelEncoding, Sampling, Texture, TextureImage, Tiling};
use crate::texture_data::{DataPixels, rgbe};

/// A baked mesh as a geometry a model draws: positions, normals, both UV
/// sets it had, its colours if it had them and its place in the map.
pub fn geometry(mesh: &Mesh) -> CustomGeometry {
    let has_uv1 = !mesh.uv1.is_empty();
    let has_colors = !mesh.colors.is_empty();
    let floats = 3 + 3 + 2 + 2 + if has_uv1 { 2 } else { 0 } + if has_colors { 4 } else { 0 };
    let mut data = Vec::with_capacity(mesh.positions.len() * floats * 4);
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for (i, p) in mesh.positions.iter().enumerate() {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
        let n = mesh.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]);
        // A geometry's v runs up, as Qt's numbers have it; a mesh's down.
        let uv = mesh.uvs.get(i).map_or([0.0; 2], |t| [t[0], 1.0 - t[1]]);
        let lm = mesh.lightmap_uvs.get(i).copied().unwrap_or([0.0; 2]);
        let mut put = |f: &[f32]| f.iter().for_each(|x| data.extend(x.to_le_bytes()));
        put(p);
        put(&n);
        put(&uv);
        put(&lm);
        if has_uv1 {
            let t = mesh.uv1[i];
            put(&[t[0], 1.0 - t[1]]);
        }
        if has_colors {
            put(&mesh.colors.get(i).copied().unwrap_or([1.0; 4]));
        }
    }
    let mut g = CustomGeometry::new();
    g.set_vertex_data(data);
    g.set_stride(floats * 4);
    g.add_attribute(Semantic::Position, 0, ComponentType::F32);
    g.add_attribute(Semantic::Normal, 12, ComponentType::F32);
    g.add_attribute(Semantic::TexCoord0, 24, ComponentType::F32);
    g.add_attribute(Semantic::LightmapUv, 32, ComponentType::F32);
    if has_uv1 {
        g.add_attribute(Semantic::TexCoord1, 40, ComponentType::F32);
    }
    if has_colors {
        let at = if has_uv1 { 48 } else { 40 };
        g.add_attribute(Semantic::Color, at, ComponentType::F32);
    }
    g.set_index_data(mesh.indices.iter().flat_map(|i| i.to_le_bytes()).collect());
    g.add_attribute(Semantic::Index, 0, ComponentType::U32);
    g.set_primitive_type(PrimitiveType::Triangles);
    if !mesh.positions.is_empty() {
        g.set_bounds(
            Vec3::new(lo[0], lo[1], lo[2]),
            Vec3::new(hi[0], hi[1], hi[2]),
        );
    }
    g
}

/// `part`'s triangles of `mesh`, with only the vertices they use.
fn run_of(mesh: &Mesh, part: &Part) -> Mesh {
    let (first, count) = (part.first as usize, part.count as usize);
    let mut out = Mesh {
        topology: mesh.topology,
        ..Mesh::default()
    };
    let mut copies = std::collections::HashMap::new();
    for &old in &mesh.indices[first..first + count] {
        let new = *copies.entry(old).or_insert_with(|| {
            let o = old as usize;
            out.positions.push(mesh.positions[o]);
            if let Some(n) = mesh.normals.get(o) {
                out.normals.push(*n);
            }
            if let Some(t) = mesh.uvs.get(o) {
                out.uvs.push(*t);
            }
            if let Some(t) = mesh.uv1.get(o) {
                out.uv1.push(*t);
            }
            if let Some(c) = mesh.colors.get(o) {
                out.colors.push(*c);
            }
            if let Some(t) = mesh.lightmap_uvs.get(o) {
                out.lightmap_uvs.push(*t);
            }
            out.positions.len() as u32 - 1
        });
        out.indices.push(new);
    }
    out
}

/// An entry's map as the texture a model is drawn with: linear light in
/// Radiance's shared exponent, read smoothly and never repeated.
pub fn texture(entry: &Entry) -> Texture {
    let pixels = entry
        .texels
        .iter()
        .flat_map(|t| rgbe(t[0], t[1], t[2]))
        .collect();
    let mut texture = Texture::new(TextureImage::new(DataPixels {
        id: crate::texture::fresh_pixels_id(),
        size: [entry.width, entry.height],
        encoding: PixelEncoding::Rgbe,
        opaque: true,
        pixels,
    }));
    texture.sampling = Sampling {
        min: Filter::Linear,
        mag: Filter::Linear,
        mip: Filter::None,
        tiling_u: Tiling::ClampToEdge,
        tiling_v: Tiling::ClampToEdge,
        generate_mipmaps: false,
    };
    texture
}

/// A lightmap file as a scene draws it: each key's mesh as a geometry and
/// its map as a texture, made once, so that the models that read it again
/// keep their uploads.
#[derive(Debug, Default)]
pub struct Loaded {
    entries: std::collections::HashMap<Arc<str>, Keyed>,
}

#[derive(Debug)]
struct Keyed {
    whole: Arc<CustomGeometry>,
    parts: std::collections::HashMap<u32, Arc<CustomGeometry>>,
    texture: Texture,
}

impl Loaded {
    pub fn new(lightmaps: &Lightmaps) -> Loaded {
        let mut entries = std::collections::HashMap::new();
        for entry in &lightmaps.entries {
            entries.entry(entry.key.clone()).or_insert_with(|| Keyed {
                whole: Arc::new(geometry(&entry.mesh)),
                parts: entry
                    .parts
                    .iter()
                    .map(|p| (p.part, Arc::new(geometry(&run_of(&entry.mesh, p)))))
                    .collect(),
                texture: texture(entry),
            });
        }
        Loaded { entries }
    }

    /// The mesh and map baked for `key`.
    pub fn get(&self, key: &str) -> Option<(&Arc<CustomGeometry>, &Texture)> {
        self.entries.get(key).map(|k| (&k.whole, &k.texture))
    }

    /// The sub-mesh `part` of the model baked for `key`, and the map it
    /// shares with the model's other sub-meshes.
    pub fn part(&self, key: &str, part: u32) -> Option<(&Arc<CustomGeometry>, &Texture)> {
        let k = self.entries.get(key)?;
        k.parts.get(&part).map(|g| (g, &k.texture))
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Primitive;

    #[test]
    fn a_baked_mesh_comes_back_from_its_geometry() {
        let mut mesh = Mesh::primitive(Primitive::Cube);
        mesh.lightmap_uvs = (0..mesh.positions.len())
            .map(|i| [i as f32 / 100.0, 0.5])
            .collect();
        let back = geometry(&mesh).to_mesh().unwrap();
        assert_eq!(back.positions, mesh.positions);
        assert_eq!(back.indices, mesh.indices);
        assert_eq!(back.lightmap_uvs, mesh.lightmap_uvs);
        assert!(back.colors.is_empty());
        for (a, b) in back.uvs.iter().zip(&mesh.uvs) {
            assert!((a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
        }
    }

    #[test]
    fn a_baked_mesh_keeps_its_colours_and_second_uvs() {
        let mut mesh = Mesh::primitive(Primitive::Cube);
        let n = mesh.positions.len();
        mesh.lightmap_uvs = vec![[0.25, 0.5]; n];
        mesh.colors = (0..n).map(|i| [i as f32 / 100.0, 0.5, 0.25, 1.0]).collect();
        mesh.uv1 = (0..n).map(|i| [0.5, i as f32 / 100.0]).collect();
        let back = geometry(&mesh).to_mesh().unwrap();
        assert_eq!(back.colors, mesh.colors);
        assert_eq!(back.lightmap_uvs, mesh.lightmap_uvs);
        for (a, b) in back.uv1.iter().zip(&mesh.uv1) {
            assert!((a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
        }
    }

    #[test]
    fn each_sub_mesh_is_drawn_by_its_own_run_with_the_shared_map() {
        // Two triangles side by side, the second a sub-mesh of its own.
        let mesh = Mesh {
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [2.0, 0.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0; 2]; 4],
            lightmap_uvs: vec![[0.1, 0.1], [0.4, 0.1], [0.1, 0.4], [0.9, 0.1]],
            indices: vec![0, 1, 2, 1, 3, 2],
            ..Mesh::default()
        };
        let run = |part, first| Part {
            part,
            first,
            count: 3,
        };
        let loaded = Loaded::new(&Lightmaps {
            entries: vec![Entry {
                key: "pair".into(),
                mesh,
                width: 1,
                height: 1,
                texels: vec![[1.0; 4]],
                parts: vec![run(0, 0), run(1, 3)],
            }],
        });
        let (second, map) = loaded.part("pair", 1).unwrap();
        let second = second.to_mesh().unwrap();
        assert_eq!(second.indices, [0, 1, 2]);
        assert_eq!(
            second.positions,
            [[1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
        );
        assert_eq!(second.lightmap_uvs, [[0.4, 0.1], [0.9, 0.1], [0.1, 0.4]]);
        let (_, first_map) = loaded.part("pair", 0).unwrap();
        assert!(std::ptr::eq(map, first_map), "one map for the model");
        assert!(loaded.part("pair", 2).is_none());
    }

    #[test]
    fn a_map_keeps_light_beyond_one() {
        let entry = Entry {
            key: "k".into(),
            mesh: Mesh::default(),
            width: 1,
            height: 1,
            texels: vec![[3.0, 0.5, 0.0, 1.0]],
            parts: Vec::new(),
        };
        let t = texture(&entry);
        let mut got = [0.0; 3];
        t.image.with_pixels(&mut |p| {
            got = crate::texture_data::rgbe_to_linear([p[0], p[1], p[2], p[3]]);
        });
        assert!(
            (got[0] - 3.0).abs() < 0.02 && (got[1] - 0.5).abs() < 0.02,
            "{got:?}"
        );
        assert_eq!(t.sampling.tiling_u, Tiling::ClampToEdge);
    }
}
