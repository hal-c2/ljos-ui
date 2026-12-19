//! A scene's light, traced into lightmaps.
//!
//! Each model with a key gets a map laid out by [`super::unwrap`]. For
//! every texel a surface covers, the light of the lights baked whole is
//! summed with rays to each for its shadows, and the light that bounces
//! off the scene's other surfaces is gathered by paths traced from it.
//! The sums are those `lit.wgsl` draws a diffuse surface by, a light's
//! colour times its brightness, faded and coned, times the cosine; a
//! texel holds what multiplies a surface's colour, so a lightmapped
//! surface is drawn as its colour times the map.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::file::{Entry, Lightmaps, Part};
use super::trace::{Bvh, Hit, Tri, V3, add, cross, dot, length, mul, normalize, scale, sub};
use super::unwrap::{Layout, unwrap};
use crate::math::{Mat4, Vec3};
use crate::mesh::{Mesh, Topology};
use crate::scene::{
    AlphaMode, BakeMode, Light, Lightmapper, Material, MeshSource, NodeId, NodeKind, Scene,
};
use crate::texture::{PixelEncoding, Texture};

/// The widest map a bake makes, a side; what every device of the last
/// decade samples.
pub const MAX_SIDE: u32 = 4096;

/// A texel's alpha where a chart covers it.
const COVERED: f32 = 1.0;
/// A texel's alpha where `dilate` filled it beside a chart.
const FILLED: f32 = 0.5;

/// What a bake is doing, for whoever shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub stage: Stage,
    /// 0 to 1 of the whole bake.
    pub fraction: f32,
    /// A line for the log, when something worth one happened.
    pub message: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Preparing,
    Baking,
    Denoising,
    Done,
    Cancelled,
    Failed,
}

impl Stage {
    /// As `LightmapperOutputWindow.stage` says it.
    pub fn label(self) -> &'static str {
        match self {
            Stage::Preparing => "Preparing...",
            Stage::Baking => "Baking...",
            Stage::Denoising => "Denoising...",
            Stage::Done => "Done",
            Stage::Cancelled => "Cancelled",
            Stage::Failed => "Failed",
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum BakeError {
    #[error("no model is used in baked lighting with a lightmap key")]
    NothingToBake,
    #[error("the bake was cancelled")]
    Cancelled,
}

/// What a bake made: the maps as they are drawn, and before they were
/// denoised, from which `--denoise-lightmaps` denoises them again.
#[derive(Clone, Debug, PartialEq)]
pub struct Baked {
    pub lightmaps: Lightmaps,
    pub raw: Lightmaps,
}

/// A surface of the scene the bake sees.
struct Surface {
    albedo: [f32; 3],
    map: Option<ColourMap>,
    opacity: f32,
}

/// A colour map read once, in linear light, for the colour a ray meets.
struct ColourMap {
    width: usize,
    height: usize,
    texels: Vec<[f32; 3]>,
    rows: [[f32; 3]; 2],
}

impl ColourMap {
    fn read(texture: &Texture) -> Option<ColourMap> {
        let [w, h] = texture.image.size();
        let (width, height) = (w as usize, h as usize);
        let encoding = texture.image.encoding();
        let mut texels = Vec::new();
        texture.image.with_pixels(&mut |p| {
            if p.len() != width * height * 4 {
                return;
            }
            texels = p
                .as_chunks::<4>()
                .0
                .iter()
                .map(|t| match encoding {
                    PixelEncoding::Rgbe => crate::texture_data::rgbe_to_linear(*t),
                    PixelEncoding::Srgb8Straight | PixelEncoding::Srgb8Premultiplied => {
                        let a = f32::from(t[3]) / 255.0;
                        let un = if encoding == PixelEncoding::Srgb8Premultiplied && a > 0.0 {
                            1.0 / a
                        } else {
                            1.0
                        };
                        [0, 1, 2].map(|c| srgb_to_linear((f32::from(t[c]) / 255.0 * un).min(1.0)))
                    }
                })
                .collect();
        });
        (!texels.is_empty()).then(|| ColourMap {
            width,
            height,
            texels,
            rows: texture.uv.rows(),
        })
    }

    /// The colour at mesh UV `uv`, the nearest texel, the map repeated.
    fn at(&self, uv: [f32; 2]) -> [f32; 3] {
        let [r0, r1] = self.rows;
        let u = r0[0] * uv[0] + r0[1] * uv[1] + r0[2];
        let v = r1[0] * uv[0] + r1[1] * uv[1] + r1[2];
        let x = ((u - u.floor()) * self.width as f32) as usize;
        let y = ((v - v.floor()) * self.height as f32) as usize;
        self.texels[y.min(self.height - 1) * self.width + x.min(self.width - 1)]
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// A light as the bake sums it.
struct BakeLight {
    mode: BakeMode,
    /// Colour times brightness, linear.
    radiance: V3,
    /// Where it is; `None` for a directional light.
    position: Option<V3>,
    /// The way it shines.
    direction: V3,
    /// Constant, linear and quadratic, per unit as the shader has them.
    fade: [f32; 3],
    /// The cosines of the cone's half angles, outer then inner; a light
    /// with no cone has none.
    cone: Option<[f32; 2]>,
}

/// A model a map is baked for.
struct Target {
    key: Arc<str>,
    layout: Layout,
    /// Its sub-meshes' runs of the laid out mesh, as the file keeps them.
    parts: Vec<Part>,
    /// Positions and normals of the laid out mesh in world space.
    world_positions: Vec<V3>,
    world_normals: Vec<V3>,
}

/// A texel a surface covers: where it is, which way it faces (shading,
/// then the face's own) and which chart it is in.
#[derive(Clone, Copy)]
struct Sample {
    position: V3,
    normal: V3,
    face: V3,
    chart: u32,
}

/// Bakes `scene`'s lightmaps with its environment's `Lightmapper` (the
/// defaults where it has none). `cancel` stops it between texels;
/// `progress` is told on the calling thread as it goes.
pub fn bake(
    scene: &Scene,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(&Progress),
) -> Result<Baked, BakeError> {
    let settings = scene.environment().lightmapper.clone().unwrap_or_default();
    let report = |progress: &mut dyn FnMut(&Progress), stage, fraction, message| {
        progress(&Progress {
            stage,
            fraction,
            message,
        });
    };
    report(progress, Stage::Preparing, 0.0, None);

    let mut surfaces: Vec<Surface> = Vec::new();
    let mut tris: Vec<Tri> = Vec::new();
    let mut lights: Vec<BakeLight> = Vec::new();
    let mut wanted: Vec<Wanted> = Vec::new();
    // The models a message was given for: a model drawn by sub-meshes
    // is a node for each, and is told of once.
    let mut told: HashSet<NodeId> = HashSet::new();
    let faded = scene.faded();
    for (id, node, world) in scene.walk() {
        match &node.kind {
            NodeKind::Light(light) if node.bake_mode != BakeMode::Disabled => {
                lights.push(bake_light(light, &world, node.bake_mode));
            }
            NodeKind::Model(model) => {
                let Some(baked) = &node.baked else {
                    continue;
                };
                let Some(mesh) = mesh_of(&model.mesh) else {
                    continue;
                };
                let surface = surfaces.len() as u32;
                // A node faded out with its parents stops no light, as it
                // casts no shadow when drawn.
                let mut surface_of = surface_of(&model.material);
                surface_of.opacity *= faded
                    .as_ref()
                    .map_or(1.0, |f| f.get(id).copied().unwrap_or(1.0));
                surfaces.push(surface_of);
                add_triangles(&mut tris, &mesh, &world, surface);
                let Some(key) = &baked.key else {
                    continue;
                };
                // A sub-mesh is the model's, its node's parent: they share
                // the key and its map.
                let owner = match baked.part {
                    Some(_) => node.parent().unwrap_or(id),
                    None => id,
                };
                // A map is laid on one pose, which joints move it out of.
                if node.skin.is_some() {
                    if told.insert(owner) {
                        report(
                            progress,
                            Stage::Preparing,
                            0.0,
                            Some(format!(
                                "Lightmap key \"{key}\": a skinned model moves; not baked"
                            )),
                        );
                    }
                    continue;
                }
                // A program that goes towards its targets itself finds them
                // by the vertex it draws, and the map's layout gives a
                // sub-mesh vertices of its own: the targets would move the
                // wrong ones. Its shape moves as a skinned one does, too.
                if matches!(&model.material, Material::Custom(c) if c.morphs.is_some()) {
                    if told.insert(owner) {
                        report(
                            progress,
                            Stage::Preparing,
                            0.0,
                            Some(format!(
                                "Lightmap key \"{key}\": a shape its material morphs moves; not baked"
                            )),
                        );
                    }
                    continue;
                }
                let piece = Piece {
                    part: baked.part,
                    mesh,
                    world,
                };
                match wanted.iter_mut().find(|w| w.key == *key) {
                    Some(w) if w.owner == owner && piece.part.is_some() => w.pieces.push(piece),
                    Some(_) => {
                        if told.insert(owner) {
                            report(
                                progress,
                                Stage::Preparing,
                                0.0,
                                Some(format!("Lightmap key \"{key}\" is used twice; baked once")),
                            );
                        }
                    }
                    None => wanted.push(Wanted {
                        key: key.clone(),
                        owner,
                        per_unit: if baked.texels_per_unit > 0.0 {
                            baked.texels_per_unit
                        } else {
                            settings.texels_per_unit
                        },
                        pieces: vec![piece],
                    }),
                }
            }
            _ => {}
        }
    }
    let mut targets: Vec<Target> = Vec::new();
    for w in wanted {
        let world = w.pieces[0].world;
        let Some((mesh, parts)) = joined(w.pieces) else {
            report(
                progress,
                Stage::Preparing,
                0.0,
                Some(format!(
                    "Lightmap key \"{}\": its model's transform flattens it; not baked",
                    w.key
                )),
            );
            continue;
        };
        let Some(target) = target(w.key.clone(), &mesh, &world, w.per_unit, parts) else {
            report(
                progress,
                Stage::Preparing,
                0.0,
                Some(format!(
                    "Lightmap key \"{}\": too many charts for a map \
                     {MAX_SIDE} texels wide; not baked",
                    w.key
                )),
            );
            continue;
        };
        targets.push(target);
    }
    if targets.is_empty() {
        report(
            progress,
            Stage::Failed,
            0.0,
            Some(BakeError::NothingToBake.to_string()),
        );
        return Err(BakeError::NothingToBake);
    }
    let bvh = Bvh::new(tris);
    let world = World {
        bvh: &bvh,
        surfaces: &surfaces,
        lights: &lights,
        settings: &settings,
    };

    let total: usize = targets
        .iter()
        .map(|t| (t.layout.width * t.layout.height) as usize)
        .sum();
    let mut done = 0usize;
    let mut raw = Lightmaps::default();
    let mut lightmaps = Lightmaps::default();
    for t in &targets {
        report(
            progress,
            Stage::Baking,
            done as f32 / total as f32 * 0.9,
            Some(format!(
                "Baking \"{}\": {}×{} texels",
                t.key, t.layout.width, t.layout.height
            )),
        );
        let samples = rasterize(t);
        let texels = world.light(&samples, cancel, &mut |n| {
            report(
                progress,
                Stage::Baking,
                (done + n) as f32 / total as f32 * 0.9,
                None,
            );
        });
        let Some(texels) = texels else {
            report(progress, Stage::Cancelled, done as f32 / total as f32, None);
            return Err(BakeError::Cancelled);
        };
        done += samples.len();
        let charts: Vec<u32> = samples
            .iter()
            .map(|s| s.map_or(u32::MAX, |s| s.chart))
            .collect();
        let entry = |texels: Vec<[f32; 4]>| Entry {
            key: t.key.clone(),
            mesh: t.layout.mesh.clone(),
            width: t.layout.width,
            height: t.layout.height,
            texels: dilate(texels, &charts, t.layout.width, t.layout.height),
            parts: t.parts.clone(),
        };
        report(
            progress,
            Stage::Denoising,
            done as f32 / total as f32 * 0.9,
            None,
        );
        let smooth = super::denoise::denoise(
            &texels,
            &charts,
            t.layout.width,
            t.layout.height,
            settings.denoise_sigma,
        );
        raw.entries.push(entry(texels));
        lightmaps.entries.push(entry(smooth));
        // A cancel asked for while the map was denoised is still a cancel.
        if cancel.load(Ordering::Relaxed) {
            report(progress, Stage::Cancelled, done as f32 / total as f32, None);
            return Err(BakeError::Cancelled);
        }
    }
    report(progress, Stage::Done, 1.0, None);
    Ok(Baked { lightmaps, raw })
}

/// `raw`'s maps denoised again with `sigma`: what `--denoise-lightmaps`
/// writes.
pub fn denoise(raw: &Lightmaps, sigma: f32) -> Lightmaps {
    Lightmaps {
        entries: raw
            .entries
            .iter()
            .map(|e| {
                // The charts are not in the file; texels that touch are
                // taken as one, which the room between charts keeps apart.
                let charts = regions(&e.texels, e.width, e.height);
                let mut smooth =
                    super::denoise::denoise(&e.texels, &charts, e.width, e.height, sigma);
                // The rings round the charts are filled again from what the
                // denoise made of their charts, as a fresh bake fills them.
                for t in &mut smooth {
                    if t[3] < COVERED {
                        *t = [0.0; 4];
                    }
                }
                Entry {
                    texels: dilate(smooth, &charts, e.width, e.height),
                    ..e.clone()
                }
            })
            .collect(),
    }
}

/// Covered texels numbered by the region of touching ones they are in.
/// Only covered ones: the ring `dilate` fills round each chart (alpha a
/// half) can meet the next chart's across the room between them.
fn regions(texels: &[[f32; 4]], width: u32, height: u32) -> Vec<u32> {
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![u32::MAX; w * h];
    let mut next = 0;
    for start in 0..w * h {
        if out[start] != u32::MAX || texels[start][3] < COVERED {
            continue;
        }
        let mut stack = vec![start];
        out[start] = next;
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (y > 0).then(|| i - w),
                (y + 1 < h).then(|| i + w),
            ];
            for j in near.into_iter().flatten() {
                if out[j] == u32::MAX && texels[j][3] >= COVERED {
                    out[j] = next;
                    stack.push(j);
                }
            }
        }
        next += 1;
    }
    out
}

fn mesh_of(source: &MeshSource) -> Option<Mesh> {
    let mesh = match source {
        MeshSource::Primitive(p) => Mesh::primitive(*p),
        MeshSource::Custom(g) => g.to_mesh().ok()?,
    };
    (mesh.topology == Topology::Triangles && !mesh.indices.is_empty()).then_some(mesh)
}

fn surface_of(material: &Material) -> Surface {
    match material {
        Material::Principled(m) => {
            let c = m.base_color.to_linear();
            let keep = 1.0 - m.metalness.clamp(0.0, 1.0);
            // As the renderer reads it: an opaque surface ignores its
            // colour's alpha, a masked one is whole or not there at all.
            let alpha = match m.alpha_mode {
                AlphaMode::Opaque => 1.0,
                AlphaMode::Mask if c[3] >= m.alpha_cutoff => 1.0,
                AlphaMode::Mask => 0.0,
                AlphaMode::Default | AlphaMode::Blend => c[3],
            };
            Surface {
                albedo: [c[0] * keep, c[1] * keep, c[2] * keep],
                map: m.maps.base_color.as_ref().and_then(ColourMap::read),
                opacity: m.opacity * alpha,
            }
        }
        Material::Default(m) => {
            let c = m.diffuse_color.to_linear();
            Surface {
                albedo: [c[0], c[1], c[2]],
                map: m.diffuse_map.as_ref().and_then(ColourMap::read),
                opacity: m.opacity * c[3],
            }
        }
        // What a shader makes of the light is not known before it runs:
        // a custom material is a white wall to the bake.
        Material::Custom(_) => Surface {
            albedo: [1.0; 3],
            map: None,
            opacity: 1.0,
        },
    }
}

fn point(world: &Mat4, p: [f32; 3]) -> V3 {
    let w = world.transform_point(Vec3::new(p[0], p[1], p[2]));
    [w.x, w.y, w.z]
}

fn direction(normal: &Mat4, n: [f32; 3]) -> V3 {
    let w = normal.transform_vector(Vec3::new(n[0], n[1], n[2]));
    normalize([w.x, w.y, w.z])
}

fn add_triangles(tris: &mut Vec<Tri>, mesh: &Mesh, world: &Mat4, surface: u32) {
    for t in mesh.indices.as_chunks::<3>().0 {
        let p = t.map(|i| point(world, mesh.positions[i as usize]));
        let uv = t.map(|i| mesh.uvs.get(i as usize).copied().unwrap_or([0.0; 2]));
        tris.push(Tri::new(p, surface, uv));
    }
}

/// A key a map is baked for: the model it is the model's, and the mesh or
/// sub-meshes it is drawn by.
struct Wanted {
    key: Arc<str>,
    owner: NodeId,
    per_unit: f32,
    pieces: Vec<Piece>,
}

struct Piece {
    part: Option<u32>,
    mesh: Mesh,
    world: Mat4,
}

/// The pieces as one mesh in the first one's space, the laid out map
/// keeping triangles in order, with each sub-mesh's run of it. None when
/// the first one's space has no way back (a scale of 0), which the others
/// could not be brought into.
fn joined(mut pieces: Vec<Piece>) -> Option<(Mesh, Vec<Part>)> {
    if let [Piece { part: None, .. }] = pieces.as_slice() {
        return Some((pieces.remove(0).mesh, Vec::new()));
    }
    // A sub-mesh is placed where its model is; one placed elsewhere is
    // brought into the first one's space.
    let back = pieces[0].world.inverse()?;
    let has_uv1 = pieces.iter().any(|p| !p.mesh.uv1.is_empty());
    let has_colors = pieces.iter().any(|p| !p.mesh.colors.is_empty());
    let mut out = Mesh {
        topology: Topology::Triangles,
        ..Mesh::default()
    };
    let mut parts = Vec::new();
    for piece in &pieces {
        let m = &piece.mesh;
        let to = back * piece.world;
        let moved = to != Mat4::IDENTITY;
        let normal = to.normal_matrix();
        let base = out.positions.len() as u32;
        for (i, p) in m.positions.iter().enumerate() {
            let n = m.normals.get(i).copied().unwrap_or([0.0; 3]);
            let uv = m.uvs.get(i).copied().unwrap_or([0.0; 2]);
            if moved {
                out.positions.push(point(&to, *p));
                out.normals.push(direction(&normal, n));
            } else {
                out.positions.push(*p);
                out.normals.push(n);
            }
            out.uvs.push(uv);
            if has_uv1 {
                // A mesh with one UV set has it serve as both.
                out.uv1.push(m.uv1.get(i).copied().unwrap_or(uv));
            }
            if has_colors {
                out.colors
                    .push(m.colors.get(i).copied().unwrap_or([1.0; 4]));
            }
        }
        parts.push(Part {
            part: piece.part.unwrap_or(0),
            first: out.indices.len() as u32,
            count: m.indices.len() as u32,
        });
        out.indices.extend(m.indices.iter().map(|i| base + i));
    }
    Some((out, parts))
}

fn target(
    key: Arc<str>,
    mesh: &Mesh,
    world: &Mat4,
    per_unit: f32,
    parts: Vec<Part>,
) -> Option<Target> {
    let layout = unwrap(mesh, world, per_unit, MAX_SIDE)?;
    let normal = world.normal_matrix();
    let world_positions = layout
        .mesh
        .positions
        .iter()
        .map(|p| point(world, *p))
        .collect();
    let world_normals = layout
        .mesh
        .normals
        .iter()
        .map(|n| direction(&normal, *n))
        .collect();
    Some(Target {
        key,
        layout,
        parts,
        world_positions,
        world_normals,
    })
}

fn bake_light(light: &Light, world: &Mat4, mode: BakeMode) -> BakeLight {
    let (color, brightness, _) = light.common();
    let c = color.to_linear();
    let p = world.translation();
    let d = world.forward();
    let mut out = BakeLight {
        mode,
        radiance: [c[0] * brightness, c[1] * brightness, c[2] * brightness],
        position: None,
        direction: [d.x, d.y, d.z],
        fade: [1.0, 0.0, 0.0],
        cone: None,
    };
    match *light {
        Light::Directional { .. } => {}
        Light::Point { fade, .. } => {
            out.position = Some([p.x, p.y, p.z]);
            out.fade = [fade.constant, fade.linear * 0.01, fade.quadratic * 0.0001];
        }
        Light::Spot {
            fade,
            cone_angle,
            inner_cone_angle,
            ..
        } => {
            out.position = Some([p.x, p.y, p.z]);
            out.fade = [fade.constant, fade.linear * 0.01, fade.quadratic * 0.0001];
            let outer = cone_angle.clamp(0.0, 180.0);
            let inner = inner_cone_angle.clamp(0.0, outer);
            out.cone = Some([
                (outer * 0.5).to_radians().cos(),
                (inner * 0.5).to_radians().cos(),
            ]);
        }
    }
    out
}

/// Each texel of `t`'s map that a triangle covers: by its centre, else,
/// for the texels its edges cross, by the nearest point of the triangle.
fn rasterize(t: &Target) -> Vec<Option<Sample>> {
    let (w, h) = (t.layout.width as usize, t.layout.height as usize);
    let mut out: Vec<Option<Sample>> = vec![None; w * h];
    let mut exact = vec![false; w * h];
    let indices = t.layout.mesh.indices.as_chunks::<3>().0;
    for (n, corners) in t.layout.corners.iter().enumerate() {
        let i = indices[n].map(|i| i as usize);
        let p = i.map(|i| t.world_positions[i]);
        let ns = i.map(|i| t.world_normals[i]);
        let face = normalize(cross(sub(p[1], p[0]), sub(p[2], p[0])));
        let lo = [0, 1].map(|k| corners.iter().map(|c| c[k]).fold(f32::MAX, f32::min));
        let hi = [0, 1].map(|k| corners.iter().map(|c| c[k]).fold(f32::MIN, f32::max));
        let x0 = (lo[0] - 1.0).floor().max(0.0) as usize;
        let y0 = (lo[1] - 1.0).floor().max(0.0) as usize;
        let x1 = ((hi[0] + 1.0).ceil() as usize).min(w);
        let y1 = ((hi[1] + 1.0).ceil() as usize).min(h);
        for y in y0..y1 {
            for x in x0..x1 {
                let centre = [x as f32 + 0.5, y as f32 + 0.5];
                let Some((b, inside)) = barycentric(corners, centre) else {
                    continue;
                };
                let k = y * w + x;
                if exact[k] || (!inside && out[k].is_some()) {
                    continue;
                }
                exact[k] = inside;
                let blend =
                    |v: [V3; 3]| add(add(scale(v[0], b[0]), scale(v[1], b[1])), scale(v[2], b[2]));
                let mut normal = normalize(blend(ns));
                if dot(normal, normal) < 0.5 {
                    normal = face;
                }
                out[k] = Some(Sample {
                    position: blend(p),
                    normal,
                    face,
                    chart: t.layout.charts[n],
                });
            }
        }
    }
    out
}

/// The weights of `p` against the triangle's corners, and whether it is
/// inside; a point outside is moved to the nearest of the triangle, and
/// one over most of a texel away has none.
fn barycentric(c: &[[f32; 2]; 3], p: [f32; 2]) -> Option<([f32; 3], bool)> {
    let weights = |p: [f32; 2]| {
        let d =
            (c[1][0] - c[0][0]) * (c[2][1] - c[0][1]) - (c[2][0] - c[0][0]) * (c[1][1] - c[0][1]);
        if d.abs() < 1e-12 {
            return None;
        }
        let b1 =
            ((p[0] - c[0][0]) * (c[2][1] - c[0][1]) - (c[2][0] - c[0][0]) * (p[1] - c[0][1])) / d;
        let b2 =
            ((c[1][0] - c[0][0]) * (p[1] - c[0][1]) - (p[0] - c[0][0]) * (c[1][1] - c[0][1])) / d;
        Some([1.0 - b1 - b2, b1, b2])
    };
    let b = weights(p)?;
    if b.iter().all(|w| *w >= 0.0) {
        return Some((b, true));
    }
    // The nearest point on the edges.
    let mut best = (f32::MAX, [0.0f32; 2]);
    for k in 0..3 {
        let (a, e) = (c[k], c[(k + 1) % 3]);
        let ab = [e[0] - a[0], e[1] - a[1]];
        let len = ab[0] * ab[0] + ab[1] * ab[1];
        let s = if len > 0.0 {
            (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = [a[0] + ab[0] * s, a[1] + ab[1] * s];
        let d = (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2);
        if d < best.0 {
            best = (d, q);
        }
    }
    // Half a texel's diagonal.
    if best.0 > 0.5 {
        return None;
    }
    let b = weights(best.1)?;
    Some((b.map(|w| w.clamp(0.0, 1.0)), false))
}

/// Fills the texels round each chart with the mean of the covered ones
/// beside them, twice, so that filtering at a chart's edge reads its own
/// light and not the dark between charts.
fn dilate(mut texels: Vec<[f32; 4]>, charts: &[u32], width: u32, height: u32) -> Vec<[f32; 4]> {
    let (w, h) = (width as i64, height as i64);
    let mut owner: Vec<u32> = charts.to_vec();
    for _ in 0..super::unwrap::PAD as usize {
        let before = texels.clone();
        let before_owner = owner.clone();
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if before[i][3] > 0.0 {
                    continue;
                }
                let mut sum = [0.0f32; 3];
                let mut n = 0.0;
                let mut chart = u32::MAX;
                for (dx, dy) in [
                    (-1, 0),
                    (1, 0),
                    (0, -1),
                    (0, 1),
                    (-1, -1),
                    (1, 1),
                    (-1, 1),
                    (1, -1),
                ] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w || ny >= h {
                        continue;
                    }
                    let j = (ny * w + nx) as usize;
                    if before[j][3] > 0.0 && (chart == u32::MAX || before_owner[j] == chart) {
                        chart = before_owner[j];
                        for c in 0..3 {
                            sum[c] += before[j][c];
                        }
                        n += 1.0;
                    }
                }
                if n > 0.0 {
                    texels[i] = [sum[0] / n, sum[1] / n, sum[2] / n, FILLED];
                    owner[i] = chart;
                }
            }
        }
    }
    // Filled texels are covered for the shader's filtering, not for the
    // next denoise: kept apart by a half.
    texels
}

/// What the rays are traced through.
struct World<'a> {
    bvh: &'a Bvh,
    surfaces: &'a [Surface],
    lights: &'a [BakeLight],
    settings: &'a Lightmapper,
}

impl World<'_> {
    /// Each sample's light, on as many threads as there are cores, the
    /// calling one among them; `None` once `cancel` is set.
    fn light(
        &self,
        samples: &[Option<Sample>],
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(usize),
    ) -> Option<Vec<[f32; 4]>> {
        let group = self.settings.workgroup_size.max(1) as usize;
        let next = AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let work = |out: &mut Vec<(usize, [f32; 4])>| -> Option<usize> {
            let start = next.fetch_add(group, Ordering::Relaxed);
            if start >= samples.len() || cancel.load(Ordering::Relaxed) {
                return None;
            }
            let end = (start + group).min(samples.len());
            for (i, s) in samples[start..end].iter().enumerate() {
                if let Some(s) = s {
                    let rgb = self.texel(s, (start + i) as u32);
                    out.push((start + i, [rgb[0], rgb[1], rgb[2], COVERED]));
                }
            }
            Some(end)
        };
        let mut texels = vec![[0.0f32; 4]; samples.len()];
        let mut mine = Vec::new();
        let theirs = std::thread::scope(|scope| {
            let handles: Vec<_> = (1..threads)
                .map(|_| {
                    scope.spawn(|| {
                        let mut out = Vec::new();
                        while work(&mut out).is_some() {}
                        out
                    })
                })
                .collect();
            while let Some(end) = work(&mut mine) {
                progress(end.min(next.load(Ordering::Relaxed)).min(samples.len()));
            }
            handles
                .into_iter()
                .filter_map(|h| h.join().ok())
                .collect::<Vec<_>>()
        });
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        for (i, t) in mine.into_iter().chain(theirs.into_iter().flatten()) {
            texels[i] = t;
        }
        Some(texels)
    }

    fn solid(&self, surface: u32) -> bool {
        self.surfaces[surface as usize].opacity >= self.settings.opacity_threshold
    }

    /// How far off a surface a ray starts: the bias, more where the ray
    /// leaves at a slant if the bias adapts.
    fn bias(&self, face: V3, dir: V3) -> f32 {
        let b = self.settings.bias.max(0.0);
        if self.settings.adaptive_bias {
            b * (1.0 + 4.0 * (1.0 - dot(face, dir).abs()))
        } else {
            b
        }
    }

    /// The light of the lights `baked` takes that reaches `p`, facing `n`
    /// on face `face`, shadows and all.
    fn direct(&self, p: V3, n: V3, face: V3, baked: impl Fn(BakeMode) -> bool) -> V3 {
        let mut sum = [0.0; 3];
        for light in self.lights.iter().filter(|l| baked(l.mode)) {
            let (l, mut radiance) = match light.position {
                None => (scale(light.direction, -1.0), light.radiance),
                Some(at) => {
                    let to = sub(at, p);
                    let d = length(to);
                    let l = scale(to, 1.0 / d.max(1e-6));
                    let fade = light.fade[0] + light.fade[1] * d + light.fade[2] * d * d;
                    (l, scale(light.radiance, 1.0 / fade.max(1e-6)))
                }
            };
            if let Some([outer, inner]) = light.cone {
                let c = dot(scale(l, -1.0), light.direction);
                let k = if inner > outer {
                    let t = ((c - outer) / (inner - outer)).clamp(0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                } else if c < outer {
                    0.0
                } else {
                    1.0
                };
                radiance = scale(radiance, k);
            }
            let nl = dot(n, l);
            if nl <= 0.0 || radiance.iter().all(|c| *c <= 0.0) {
                continue;
            }
            // Leaving a face from behind it meets the face itself.
            let side = if dot(face, l) >= 0.0 {
                face
            } else {
                scale(face, -1.0)
            };
            let bias = self.bias(side, l);
            let from = add(p, scale(side, bias));
            // The shadow ray goes from where it starts to the light, not
            // along `l` from `p`, or a blocker near the light is missed.
            let (towards, reach) = match light.position {
                None => (l, f32::MAX),
                Some(at) => {
                    let to = sub(at, from);
                    let d = length(to);
                    (scale(to, 1.0 / d.max(1e-6)), d)
                }
            };
            if self.bvh.blocked(from, towards, reach, &|s| self.solid(s)) {
                continue;
            }
            sum = add(sum, scale(radiance, nl));
        }
        sum
    }

    /// The surface's colour where `hit` is.
    fn albedo(&self, hit: &Hit) -> V3 {
        let tri = &self.bvh.tris[hit.tri as usize];
        let s = &self.surfaces[tri.surface as usize];
        match &s.map {
            None => s.albedo,
            Some(map) => {
                let w = [1.0 - hit.u - hit.v, hit.u, hit.v];
                let uv = [0, 1].map(|k| (0..3).map(|c| tri.uvs[c][k] * w[c]).sum::<f32>());
                mul(s.albedo, map.at(uv))
            }
        }
    }

    /// A texel's light: the lights baked whole, and what bounces to it.
    fn texel(&self, s: &Sample, index: u32) -> V3 {
        let all = |m| m == BakeMode::All;
        let mut light = self.direct(s.position, s.normal, s.face, all);
        let settings = self.settings;
        if settings.indirect && settings.bounces > 0 && settings.samples > 0 {
            let mut gathered = [0.0; 3];
            let mut rng = Rng::new(index);
            for _ in 0..settings.samples {
                gathered = add(gathered, self.path(s, &mut rng));
            }
            let k = settings.indirect_factor / settings.samples as f32;
            light = add(light, scale(gathered, k));
        }
        light
    }

    /// The light one path from `s` brings back, bouncing off what it meets.
    fn path(&self, s: &Sample, rng: &mut Rng) -> V3 {
        let any = |m| m != BakeMode::Disabled;
        let mut throughput = [1.0f32; 3];
        let mut sum = [0.0; 3];
        let (mut at, mut normal, mut face) = (s.position, s.normal, s.face);
        for _ in 0..self.settings.bounces {
            let dir = cosine(normal, rng);
            let side = if dot(face, dir) >= 0.0 {
                face
            } else {
                scale(face, -1.0)
            };
            let from = add(at, scale(side, self.bias(side, dir)));
            let Some(hit) = self.bvh.closest(from, dir, f32::MAX, &|s| self.solid(s)) else {
                break;
            };
            // Surfaces are lit on their fronts alone.
            if !hit.front {
                break;
            }
            let tri = &self.bvh.tris[hit.tri as usize];
            at = add(from, scale(dir, hit.t));
            face = tri.normal;
            normal = tri.normal;
            throughput = mul(throughput, self.albedo(&hit));
            sum = add(sum, mul(throughput, self.direct(at, normal, face, any)));
            if throughput.iter().all(|c| *c < 1e-4) {
                break;
            }
        }
        sum
    }
}

/// A way out of a surface facing `n`, more of them where the cosine is
/// larger: what makes the mean of what the paths bring back the light.
fn cosine(n: V3, rng: &mut Rng) -> V3 {
    let (a, b) = (rng.next(), rng.next());
    let r = a.sqrt();
    let phi = std::f32::consts::TAU * b;
    let (x, y) = (r * phi.cos(), r * phi.sin());
    let z = (1.0 - a).max(0.0).sqrt();
    let helper = if n[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let t = normalize(cross(helper, n));
    let bt = cross(n, t);
    normalize(add(add(scale(t, x), scale(bt, y)), scale(n, z)))
}

/// O'Neill's PCG: numbers that are the same for a texel in every bake.
struct Rng(u64);

impl Rng {
    fn new(seed: u32) -> Self {
        let mut r =
            Rng(u64::from(seed).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x853C_49E6_748F_EA9B);
        r.next();
        r
    }

    /// From 0 up to but not 1.
    fn next(&mut self) -> f32 {
        let old = self.0;
        self.0 = old
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        let x = xorshifted.rotate_right(rot);
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Quat;

    /// Sub-meshes whose first one's transform flattens it are not joined:
    /// nothing brings the others back into its space.
    #[test]
    fn sub_meshes_under_a_flattening_transform_are_not_joined() {
        let piece = |part, s: Vec3| Piece {
            part: Some(part),
            mesh: Mesh {
                topology: Topology::Triangles,
                positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                indices: vec![0, 1, 2],
                ..Mesh::default()
            },
            world: Mat4::from_trs(Vec3::ZERO, Quat::IDENTITY, s),
        };
        let flat = Vec3::new(1.0, 1.0, 0.0);
        assert!(joined(vec![piece(0, flat), piece(1, Vec3::ONE)]).is_none());
        let (mesh, parts) = joined(vec![piece(0, Vec3::ONE), piece(1, Vec3::ONE)]).expect("joined");
        assert_eq!(mesh.indices.len(), 6);
        assert_eq!(parts.len(), 2);
    }
    use crate::scene::{
        BakedLighting, Color, Model, Node, Primitive, PrincipledMaterial, Transform,
    };

    fn baked_model(scene: &mut Scene, p: Primitive, t: Transform, key: Option<&str>) -> NodeId {
        let mut node = Node::new(NodeKind::Model(Model {
            mesh: MeshSource::Primitive(p),
            material: Material::Principled(PrincipledMaterial::default()),
        }))
        .with_transform(t);
        node.baked = Some(BakedLighting {
            key: key.map(Arc::from),
            texels_per_unit: 0.0,
            lightmap: None,
            part: None,
        });
        scene.add(None, node)
    }

    /// A floor under a sun, with a box on it that shades part of it.
    fn floor_and_box(indirect: bool) -> Scene {
        let mut scene = Scene::new();
        let mut settings = Lightmapper {
            samples: 16,
            bounces: 2,
            indirect,
            texels_per_unit: 0.05,
            ..Lightmapper::default()
        };
        settings.denoise_sigma = 0.0;
        scene.set_environment(crate::scene::Environment {
            lightmapper: Some(settings),
            ..Default::default()
        });
        // A 400-unit floor facing up.
        baked_model(
            &mut scene,
            Primitive::Rectangle,
            Transform {
                rotation: crate::math::Quat::from_euler_degrees(Vec3::new(-90.0, 0.0, 0.0)),
                scale: Vec3::new(4.0, 4.0, 1.0),
                ..Transform::default()
            },
            Some("floor"),
        );
        // A box on its middle, used in the bake with no map of its own.
        baked_model(
            &mut scene,
            Primitive::Cube,
            Transform {
                position: Vec3::new(0.0, 50.0, 0.0),
                ..Transform::default()
            },
            None,
        );
        // Straight down.
        let mut sun = Node::new(NodeKind::Light(Light::Directional {
            color: Color::WHITE,
            ambient_color: Color::BLACK,
            brightness: 1.0,
        }))
        .with_transform(Transform {
            rotation: crate::math::Quat::from_euler_degrees(Vec3::new(-90.0, 0.0, 0.0)),
            ..Transform::default()
        });
        sun.bake_mode = BakeMode::All;
        scene.add(None, sun);
        scene
    }

    /// The light at world point (x, z) on the floor's map.
    fn floor_at(entry: &Entry, x: f32, z: f32) -> [f32; 4] {
        // Find the vertex nearest (x, z) in world space and read beside it:
        // the floor's model space is its world space over 4, turned.
        let m = &entry.mesh;
        let mut best = (f32::MAX, [0.0f32; 2]);
        // The floor's mesh has its corners alone; place by them.
        let (lo, hi) = (
            m.positions
                .iter()
                .fold([f32::MAX; 2], |a, p| [a[0].min(p[0]), a[1].min(p[1])]),
            m.positions
                .iter()
                .fold([f32::MIN; 2], |a, p| [a[0].max(p[0]), a[1].max(p[1])]),
        );
        let _ = &mut best;
        // Model x is world x / 4; model y is world -z / 4 (turned -90 about x).
        let (mx, my) = (x / 4.0, -z / 4.0);
        // The rectangle's UVs in the map are a bilinear map of its corners.
        let corner = |cx: f32, cy: f32| {
            let i = m
                .positions
                .iter()
                .position(|p| (p[0] - cx).abs() < 1e-3 && (p[1] - cy).abs() < 1e-3)
                .unwrap();
            m.lightmap_uvs[i]
        };
        let (fx, fy) = (
            (mx - lo[0]) / (hi[0] - lo[0]),
            (my - lo[1]) / (hi[1] - lo[1]),
        );
        let (a, b, c) = (
            corner(lo[0], lo[1]),
            corner(hi[0], lo[1]),
            corner(lo[0], hi[1]),
        );
        let uv = [
            a[0] + (b[0] - a[0]) * fx + (c[0] - a[0]) * fy,
            a[1] + (b[1] - a[1]) * fx + (c[1] - a[1]) * fy,
        ];
        let (px, py) = (
            (uv[0] * entry.width as f32) as usize,
            (uv[1] * entry.height as f32) as usize,
        );
        entry.texels[py * entry.width as usize + px]
    }

    /// A model drawn by its mesh's sub-meshes: a group, used in baked
    /// lighting, with a node a sub-mesh under it, as a `.mesh` file's model
    /// is drawn.
    fn sub_mesh_model(
        scene: &mut Scene,
        key: Option<&str>,
        parts: &[(Primitive, Transform)],
    ) -> NodeId {
        let lighting = BakedLighting {
            key: key.map(Arc::from),
            ..BakedLighting::default()
        };
        let mut model = Node::new(NodeKind::Group);
        model.baked = Some(lighting.clone());
        let model = scene.add(None, model);
        for (i, (p, t)) in parts.iter().enumerate() {
            let mut node = Node::new(NodeKind::Model(Model {
                mesh: MeshSource::Primitive(*p),
                material: Material::Principled(PrincipledMaterial::default()),
            }))
            .with_transform(*t);
            node.baked = Some(BakedLighting {
                part: Some(i as u32),
                ..lighting.clone()
            });
            scene.add(Some(model), node);
        }
        model
    }

    /// A square facing up at world (x, z), 50 across.
    fn square_up(x: f32, z: f32) -> (Primitive, Transform) {
        (
            Primitive::Rectangle,
            Transform {
                position: Vec3::new(x, 1.0, z),
                rotation: crate::math::Quat::from_euler_degrees(Vec3::new(-90.0, 0.0, 0.0)),
                scale: Vec3::new(0.5, 0.5, 1.0),
            },
        )
    }

    #[test]
    fn a_models_sub_meshes_are_laid_out_in_its_one_map() {
        let mut scene = floor_and_box(false);
        sub_mesh_model(
            &mut scene,
            Some("pair"),
            &[square_up(-150.0, 150.0), square_up(150.0, 150.0)],
        );
        let baked = bake(&scene, &AtomicBool::new(false), &mut |_| {}).unwrap();
        let pair = baked.lightmaps.get("pair").expect("one map for the model");
        let run = |part, first| Part {
            part,
            first,
            count: 6,
        };
        assert_eq!(pair.parts, [run(0, 0), run(1, 6)]);
        assert_eq!(pair.mesh.indices.len(), 12);
        // Both squares lie in the sun: each run's texels are lit.
        for part in &pair.parts {
            let tris = &pair.mesh.indices[part.first as usize..][..part.count as usize];
            let uv = pair.mesh.lightmap_uvs[tris[0] as usize];
            let uv2 = pair.mesh.lightmap_uvs[tris[1] as usize];
            let uv3 = pair.mesh.lightmap_uvs[tris[2] as usize];
            let mid = [
                (uv[0] + uv2[0] + uv3[0]) / 3.0,
                (uv[1] + uv2[1] + uv3[1]) / 3.0,
            ];
            let (x, y) = (
                (mid[0] * pair.width as f32) as usize,
                (mid[1] * pair.height as f32) as usize,
            );
            let lit = pair.texels[y * pair.width as usize + x];
            assert!(lit[3] > 0.0 && lit[0] > 0.5, "part {} {lit:?}", part.part);
        }
        // The raw maps keep the parts too.
        assert_eq!(baked.raw.get("pair").unwrap().parts, pair.parts);
    }

    #[test]
    fn a_sub_mesh_model_without_a_key_still_casts_its_shadow() {
        let mut scene = floor_and_box(false);
        sub_mesh_model(
            &mut scene,
            None,
            &[(
                Primitive::Cube,
                Transform {
                    position: Vec3::new(150.0, 50.0, 150.0),
                    ..Transform::default()
                },
            )],
        );
        let baked = bake(&scene, &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert_eq!(baked.lightmaps.entries.len(), 1, "only the floor has a key");
        let floor = baked.lightmaps.get("floor").unwrap();
        let shaded = floor_at(floor, 150.0, 150.0);
        assert!(shaded[0] < 0.02, "under the sub-mesh {shaded:?}");
        let lit = floor_at(floor, -150.0, -150.0);
        assert!((lit[0] - 1.0).abs() < 0.02, "lit floor {lit:?}");
    }

    #[test]
    fn a_key_two_models_take_is_baked_once() {
        let mut scene = floor_and_box(false);
        sub_mesh_model(&mut scene, Some("floor"), &[square_up(150.0, 150.0)]);
        let mut told = Vec::new();
        let baked = bake(&scene, &AtomicBool::new(false), &mut |p| {
            told.extend(p.message.clone());
        })
        .unwrap();
        assert_eq!(baked.lightmaps.entries.len(), 1);
        assert!(baked.lightmaps.get("floor").unwrap().parts.is_empty());
        assert!(told.iter().any(|m| m.contains("used twice")), "{told:?}");
    }

    #[test]
    fn a_box_casts_its_shadow_into_the_floors_map() {
        let scene = floor_and_box(false);
        let baked = bake(&scene, &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert_eq!(baked.lightmaps.entries.len(), 1, "the box has no key");
        let floor = baked.lightmaps.get("floor").unwrap();
        // The sun straight down: brightness 1 times a cosine of 1.
        let lit = floor_at(floor, 150.0, 150.0);
        assert!((lit[0] - 1.0).abs() < 0.02, "lit floor {lit:?}");
        let shaded = floor_at(floor, 0.0, 0.0);
        assert!(shaded[0] < 0.02, "under the box {shaded:?}");
    }

    #[test]
    fn light_bounces_into_the_shade_when_indirect_light_is_on() {
        let scene = floor_and_box(true);
        let baked = bake(&scene, &AtomicBool::new(false), &mut |_| {}).unwrap();
        let floor = baked.lightmaps.get("floor").unwrap();
        // Beside the box, out of the sun: the box's lit top does not face
        // it, but the lit floor round it does nothing for a floor... the
        // box's sides are dark too. Light comes only off the box's sides,
        // which the sun does not light: so beside the box the floor gets
        // light only as the sun's, plus what its lit neighbours give back
        // off the box's walls.
        let beside = floor_at(floor, 60.0, 0.0);
        let far = floor_at(floor, 180.0, 180.0);
        assert!(beside[0] > far[0] - 0.02, "{beside:?} {far:?}");
        let plain = bake(&floor_and_box(false), &AtomicBool::new(false), &mut |_| {}).unwrap();
        let plain_beside = floor_at(plain.lightmaps.get("floor").unwrap(), 60.0, 0.0);
        assert!(
            beside[0] > plain_beside[0] + 0.01,
            "light off the box's wall reaches the floor beside it: {beside:?} against {plain_beside:?}"
        );
    }

    #[test]
    fn a_scene_with_no_keys_has_nothing_to_bake_and_a_cancel_stops_one() {
        let scene = Scene::new();
        assert_eq!(
            bake(&scene, &AtomicBool::new(false), &mut |_| {}),
            Err(BakeError::NothingToBake)
        );
        let scene = floor_and_box(true);
        let mut stages = Vec::new();
        let result = bake(&scene, &AtomicBool::new(true), &mut |p| {
            stages.push(p.stage)
        });
        assert_eq!(result, Err(BakeError::Cancelled));
        assert_eq!(stages.first(), Some(&Stage::Preparing));
        assert_eq!(stages.last(), Some(&Stage::Cancelled));
    }

    /// The keyless box `floor_and_box` puts on the floor.
    fn the_box(scene: &Scene) -> NodeId {
        scene
            .walk()
            .into_iter()
            .find(|(_, n, _)| n.baked.as_ref().is_some_and(|b| b.key.is_none()))
            .unwrap()
            .0
    }

    fn shade_under_the_box(scene: &Scene) -> f32 {
        let baked = bake(scene, &AtomicBool::new(false), &mut |_| {}).unwrap();
        floor_at(baked.lightmaps.get("floor").unwrap(), 0.0, 0.0)[0]
    }

    #[test]
    fn a_box_faded_out_casts_no_shadow() {
        let mut scene = floor_and_box(false);
        let id = the_box(&scene);
        scene.node_mut(id).unwrap().opacity = 0.0;
        let under = shade_under_the_box(&scene);
        assert!((under - 1.0).abs() < 0.02, "under a faded box {under}");
    }

    /// The box's colour see-through, drawn with `mode`.
    fn clear_box(scene: &mut Scene, mode: AlphaMode) {
        let id = the_box(scene);
        if let NodeKind::Model(Model {
            material: Material::Principled(m),
            ..
        }) = &mut scene.node_mut(id).unwrap().kind
        {
            m.base_color.a = 0.0;
            m.alpha_mode = mode;
        }
    }

    #[test]
    fn an_opaque_box_casts_its_shadow_whatever_its_colours_alpha() {
        let mut scene = floor_and_box(false);
        clear_box(&mut scene, AlphaMode::Opaque);
        assert!(shade_under_the_box(&scene) < 0.02);
        clear_box(&mut scene, AlphaMode::Default);
        assert!(shade_under_the_box(&scene) > 0.98);
    }

    #[test]
    fn a_skinned_model_is_left_out_of_the_bake() {
        let mut scene = floor_and_box(false);
        let floor = scene
            .walk()
            .into_iter()
            .find(|(_, n, _)| n.baked.as_ref().is_some_and(|b| b.key.is_some()))
            .unwrap()
            .0;
        scene.node_mut(floor).unwrap().skin = Some(crate::instancing::Skin {
            joints: Vec::new(),
            inverse_bind: Arc::from([]),
        });
        let mut said = Vec::new();
        let result = bake(&scene, &AtomicBool::new(false), &mut |p| {
            said.extend(p.message.clone())
        });
        assert_eq!(result, Err(BakeError::NothingToBake));
        assert!(said.iter().any(|m| m.contains("skinned")), "{said:?}");
    }

    #[test]
    fn a_shape_its_material_morphs_is_left_out_of_the_bake() {
        let mut scene = floor_and_box(false);
        let floor = scene
            .walk()
            .into_iter()
            .find(|(_, n, _)| n.baked.as_ref().is_some_and(|b| b.key.is_some()))
            .unwrap()
            .0;
        let NodeKind::Model(model) = &mut scene.node_mut(floor).unwrap().kind else {
            unreachable!()
        };
        model.material = morphing();
        let mut said = Vec::new();
        let result = bake(&scene, &AtomicBool::new(false), &mut |p| {
            said.extend(p.message.clone())
        });
        assert_eq!(result, Err(BakeError::NothingToBake));
        assert!(said.iter().any(|m| m.contains("morphs")), "{said:?}");
    }

    /// A material whose program moves its shape towards morph targets.
    fn morphing() -> Material {
        use crate::custom::{CustomMaterial, MorphTexels, Morphs, Program, ProgramKind};
        let program = Arc::new(Program::new(
            ProgramKind::Unshaded,
            String::new(),
            Vec::new(),
            Vec::new(),
            false,
        ));
        let mut custom = CustomMaterial::new(program);
        custom.morphs = Some(Morphs::new(
            Arc::new(MorphTexels::new(1, 4, 2, vec![0.0; 32])),
            vec![1.0],
            || Arc::new(crate::geometry::CustomGeometry::new()),
        ));
        Material::Custom(custom)
    }

    #[test]
    fn a_morphing_model_drawn_by_sub_meshes_is_told_of_once() {
        let mut scene = Scene::new();
        let model = sub_mesh_model(
            &mut scene,
            Some("moving"),
            &[square_up(-30.0, 0.0), square_up(30.0, 0.0)],
        );
        let parts: Vec<NodeId> = scene
            .walk()
            .into_iter()
            .filter(|(_, n, _)| n.parent() == Some(model))
            .map(|(id, _, _)| id)
            .collect();
        assert_eq!(parts.len(), 2);
        for part in parts {
            let NodeKind::Model(m) = &mut scene.node_mut(part).unwrap().kind else {
                unreachable!()
            };
            m.material = morphing();
        }
        let mut said = Vec::new();
        let _ = bake(&scene, &AtomicBool::new(false), &mut |p| {
            said.extend(p.message.clone())
        });
        let morphs = said.iter().filter(|m| m.contains("morphs")).count();
        assert_eq!(morphs, 1, "{said:?}");
    }

    #[test]
    fn a_cancel_asked_for_while_the_last_map_is_denoised_cancels() {
        let scene = floor_and_box(false);
        let cancel = AtomicBool::new(false);
        let mut stages = Vec::new();
        let result = bake(&scene, &cancel, &mut |p| {
            if p.stage == Stage::Denoising {
                cancel.store(true, Ordering::Relaxed);
            }
            stages.push(p.stage);
        });
        assert_eq!(result, Err(BakeError::Cancelled));
        assert_eq!(stages.last(), Some(&Stage::Cancelled));
    }

    #[test]
    fn charts_whose_filled_rings_meet_are_kept_apart() {
        // Two covered texels, the rings dilate filled round them touching
        // between: two regions, and the filled texels in none.
        let row = [COVERED, FILLED, FILLED, COVERED].map(|a| [1.0, 1.0, 1.0, a]);
        let charts = regions(&row, 4, 1);
        assert_ne!(charts[0], charts[3]);
        assert_eq!(charts[1], u32::MAX);
        assert_eq!(charts[2], u32::MAX);
    }

    #[test]
    fn a_denoise_does_not_carry_light_across_charts() {
        // A dark chart beside a bright one, their rings meeting.
        let mut texels = vec![[0.0, 0.0, 0.0, COVERED]; 3];
        texels.extend([[0.5, 0.5, 0.5, FILLED]; 2]);
        texels.extend([[1.0, 1.0, 1.0, COVERED]; 3]);
        let raw = Lightmaps {
            entries: vec![crate::lightmap::Entry {
                key: "row".into(),
                mesh: Mesh::default(),
                width: 8,
                height: 1,
                texels,
                parts: Vec::new(),
            }],
        };
        // Noise so loud that every texel of a region is taken as alike.
        let smooth = denoise(&raw, 1000.0);
        let texels = &smooth.entries[0].texels;
        assert!(texels[..3].iter().all(|t| t[0] < 1e-6), "{texels:?}");
        assert!(texels[5..].iter().all(|t| t[0] > 1.0 - 1e-6), "{texels:?}");
    }

    #[test]
    fn a_denoise_fills_each_ring_from_its_own_chart() {
        // Two rings of different light meet between a dark and a bright
        // chart; neither may take the other's.
        let mut texels = vec![[0.0, 0.0, 0.0, COVERED]; 3];
        texels.push([0.1, 0.1, 0.1, FILLED]);
        texels.push([0.9, 0.9, 0.9, FILLED]);
        texels.extend([[1.0, 1.0, 1.0, COVERED]; 3]);
        let raw = Lightmaps {
            entries: vec![crate::lightmap::Entry {
                key: "row".into(),
                mesh: Mesh::default(),
                width: 8,
                height: 1,
                texels,
                parts: Vec::new(),
            }],
        };
        let smooth = denoise(&raw, 1000.0);
        let texels = &smooth.entries[0].texels;
        assert_eq!(texels[3], [0.0, 0.0, 0.0, FILLED], "{texels:?}");
        assert_eq!(texels[4], [1.0, 1.0, 1.0, FILLED], "{texels:?}");
    }

    #[test]
    fn the_same_scene_bakes_the_same_maps() {
        let scene = floor_and_box(true);
        let a = bake(&scene, &AtomicBool::new(false), &mut |_| {}).unwrap();
        let b = bake(&scene, &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert_eq!(a, b);
    }
}
