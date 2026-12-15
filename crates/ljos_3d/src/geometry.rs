//! Geometry an application provides: Qt Quick 3D's `QQuick3DGeometry`.
//!
//! The application describes its vertices as bytes: a stride, and
//! attributes that say where in each vertex the position, normal and
//! texture coordinates are. The scene carries the description in an `Arc`
//! and the renderer decodes and uploads it once per revision.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use crate::math::Vec3;
use crate::mesh::{Mesh, Topology};

/// What an attribute of a vertex is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Semantic {
    /// The indices, in the index data rather than in each vertex.
    Index,
    /// Three `F32`: where the vertex is. Every geometry needs it.
    Position,
    /// Three `F32`, unit length. Without it the faces are flat.
    Normal,
    /// Two `F32`.
    TexCoord0,
    /// Two `F32`: the second UV set, which a texture's `indexUV` of 1
    /// reads.
    TexCoord1,
    /// Kept; nothing is drawn with it yet.
    Tangent,
    /// Kept; nothing is drawn with it yet.
    Binormal,
    /// A CustomMaterial's vertex snippet reads it as `COLOR`; the built-in
    /// materials do not.
    Color,
    /// Four joint indices the vertex follows, as `U16`, `U32` or whole
    /// `F32`; drawn when the model has a skin.
    Joint,
    /// Four `F32`: how much of each of the vertex's joints it follows.
    Weight,
    /// Two `F32`: where the vertex is in the model's baked lightmap, rows
    /// top first. A bake writes it; Qt names no such attribute.
    LightmapUv,
}

/// How an attribute's numbers are stored, little endian.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentType {
    U16,
    U32,
    F32,
}

impl ComponentType {
    pub fn size(self) -> usize {
        match self {
            ComponentType::U16 => 2,
            ComponentType::U32 | ComponentType::F32 => 4,
        }
    }
}

/// One attribute of a vertex, `offset` bytes into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub semantic: Semantic,
    pub offset: usize,
    pub component: ComponentType,
}

/// How the vertices, or the indices, make shapes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrimitiveType {
    Points,
    LineStrip,
    Lines,
    TriangleStrip,
    TriangleFan,
    #[default]
    Triangles,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum GeometryError {
    #[error("the geometry has no position attribute")]
    NoPosition,
    #[error("the geometry has no {0:?} attribute")]
    NoAttribute(Semantic),
    #[error("the {0:?} attribute must be {1}")]
    WrongType(Semantic, &'static str),
    #[error("the stride is zero")]
    NoStride,
    #[error("the {0:?} attribute does not fit in a stride of {1} bytes")]
    OutsideStride(Semantic, usize),
    #[error("index {index} is past the {vertices} vertices")]
    IndexOutOfRange { index: u32, vertices: usize },
}

/// A part of a geometry that a material of its own draws: `count` indices,
/// or vertices when it has no indices, from `offset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Subset {
    pub offset: usize,
    pub count: usize,
    /// Its box, which says how far away it is and whether it is seen. `None`
    /// keeps the whole geometry's.
    pub bounds: Option<(Vec3, Vec3)>,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A geometry as the application last committed it. One object keeps its
/// `id` through every revision, so a renderer can tell a changed geometry
/// from another one.
#[derive(Clone)]
pub struct CustomGeometry {
    id: u64,
    revision: u64,
    vertex_data: Vec<u8>,
    index_data: Vec<u8>,
    stride: usize,
    attributes: Vec<Attribute>,
    primitive: PrimitiveType,
    bounds: Option<(Vec3, Vec3)>,
    subsets: Vec<Subset>,
    // What culling and batching ask for every frame, found once: the box
    // and the sphere round it.
    found: OnceLock<((Vec3, Vec3), (Vec3, f32))>,
    // One upload each for as long as this revision lasts.
    parts: OnceLock<Vec<Arc<CustomGeometry>>>,
}

impl Default for CustomGeometry {
    fn default() -> Self {
        CustomGeometry {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            revision: 0,
            vertex_data: Vec::new(),
            index_data: Vec::new(),
            stride: 0,
            attributes: Vec::new(),
            primitive: PrimitiveType::default(),
            bounds: None,
            subsets: Vec::new(),
            found: OnceLock::new(),
            parts: OnceLock::new(),
        }
    }
}

impl fmt::Debug for CustomGeometry {
    // The bytes are large; their lengths say enough.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CustomGeometry")
            .field("id", &self.id)
            .field("revision", &self.revision)
            .field("vertex_bytes", &self.vertex_data.len())
            .field("index_bytes", &self.index_data.len())
            .field("stride", &self.stride)
            .field("primitive", &self.primitive)
            .finish_non_exhaustive()
    }
}

/// Two geometries are the same when they are one object at one revision:
/// comparing bytes would cost a scene its cheap "did anything change".
impl PartialEq for CustomGeometry {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.revision == other.revision
    }
}

impl CustomGeometry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Commits what was set: a renderer uploads the geometry again.
    pub fn update(&mut self) {
        self.revision += 1;
        self.parts = OnceLock::new();
    }

    pub fn set_vertex_data(&mut self, data: Vec<u8>) {
        self.vertex_data = data;
        self.found = OnceLock::new();
    }

    pub fn set_index_data(&mut self, data: Vec<u8>) {
        self.index_data = data;
    }

    pub fn set_stride(&mut self, stride: usize) {
        self.stride = stride;
        self.found = OnceLock::new();
    }

    pub fn add_attribute(&mut self, semantic: Semantic, offset: usize, component: ComponentType) {
        self.attributes.push(Attribute {
            semantic,
            offset,
            component,
        });
        self.found = OnceLock::new();
    }

    pub fn set_primitive_type(&mut self, primitive: PrimitiveType) {
        self.primitive = primitive;
    }

    /// The box the geometry lies in, which culling uses; without it the
    /// positions are searched.
    pub fn set_bounds(&mut self, min: Vec3, max: Vec3) {
        self.bounds = Some((min, max));
        self.found = OnceLock::new();
    }

    pub fn add_subset(&mut self, subset: Subset) {
        self.subsets.push(subset);
    }

    /// What each subset draws, in their order: the same vertices with its
    /// range of the indices, or its range of the vertices without any. Empty
    /// without subsets, when the geometry is all one.
    pub fn parts(&self) -> &[Arc<CustomGeometry>] {
        self.parts.get_or_init(|| {
            self.subsets
                .iter()
                .map(|s| Arc::new(self.part(s)))
                .collect()
        })
    }

    fn part(&self, s: &Subset) -> CustomGeometry {
        let range = |data: &[u8], size: usize| -> Vec<u8> {
            let start = s.offset.saturating_mul(size).min(data.len());
            let end = s
                .offset
                .saturating_add(s.count)
                .saturating_mul(size)
                .min(data.len());
            data[start..end].to_vec()
        };
        let mut part = CustomGeometry {
            stride: self.stride,
            attributes: self.attributes.clone(),
            primitive: self.primitive,
            bounds: s.bounds.or(self.bounds),
            revision: 1,
            ..CustomGeometry::default()
        };
        match self.attribute(Semantic::Index) {
            Some(index) => {
                part.vertex_data.clone_from(&self.vertex_data);
                part.index_data = range(&self.index_data, index.component.size());
            }
            None => part.vertex_data = range(&self.vertex_data, self.stride),
        }
        part
    }

    /// Back to nothing: no data, no attributes, no bounds. The `id` stays.
    pub fn clear(&mut self) {
        let (id, revision) = (self.id, self.revision);
        *self = CustomGeometry {
            id,
            revision,
            ..CustomGeometry::default()
        };
    }

    pub fn vertex_data(&self) -> &[u8] {
        &self.vertex_data
    }

    pub fn index_data(&self) -> &[u8] {
        &self.index_data
    }

    pub fn stride(&self) -> usize {
        self.stride
    }

    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    pub fn primitive_type(&self) -> PrimitiveType {
        self.primitive
    }

    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.bounds
    }

    fn attribute(&self, semantic: Semantic) -> Option<Attribute> {
        self.attributes
            .iter()
            .rev()
            .find(|a| a.semantic == semantic)
            .copied()
    }

    /// Whether [`CustomGeometry::to_mesh`] can build it.
    pub fn validate(&self) -> Result<(), GeometryError> {
        self.to_mesh().map(drop)
    }

    /// A sphere that holds the geometry, centre and radius in model space:
    /// what frustum culling tests. An empty or broken geometry has none
    /// to speak of and is not drawn anyway.
    pub fn bounding_sphere(&self) -> (Vec3, f32) {
        self.found().1
    }

    /// The box that holds the geometry in model space, least corner then
    /// most: its `bounds`, or its positions'.
    pub fn bounding_box(&self) -> (Vec3, Vec3) {
        self.found().0
    }

    fn found(&self) -> ((Vec3, Vec3), (Vec3, f32)) {
        *self.found.get_or_init(|| {
            let (min, max) = self
                .bounds
                .or_else(|| self.position_box())
                .unwrap_or_default();
            let centre = Vec3::new(
                (min.x + max.x) * 0.5,
                (min.y + max.y) * 0.5,
                (min.z + max.z) * 0.5,
            );
            let half = Vec3::new(max.x - centre.x, max.y - centre.y, max.z - centre.z);
            ((min, max), (centre, half.length()))
        })
    }

    fn position_box(&self) -> Option<(Vec3, Vec3)> {
        let mut found: Option<(Vec3, Vec3)> = None;
        for p in self.read_vec::<3>(Semantic::Position).ok()? {
            let (min, max) =
                found.unwrap_or((Vec3::new(p[0], p[1], p[2]), Vec3::new(p[0], p[1], p[2])));
            found = Some((
                Vec3::new(min.x.min(p[0]), min.y.min(p[1]), min.z.min(p[2])),
                Vec3::new(max.x.max(p[0]), max.y.max(p[1]), max.z.max(p[2])),
            ));
        }
        found
    }

    /// The vertices' `N` floats of `semantic`.
    fn read_vec<const N: usize>(&self, semantic: Semantic) -> Result<Vec<[f32; N]>, GeometryError> {
        let a = self.attribute(semantic).ok_or(match semantic {
            Semantic::Position => GeometryError::NoPosition,
            other => GeometryError::NoAttribute(other),
        })?;
        if a.component != ComponentType::F32 {
            return Err(GeometryError::WrongType(semantic, "F32"));
        }
        if self.stride == 0 {
            return Err(GeometryError::NoStride);
        }
        if a.offset + 4 * N > self.stride {
            return Err(GeometryError::OutsideStride(semantic, self.stride));
        }
        Ok(self
            .vertex_data
            .chunks_exact(self.stride)
            .map(|v| {
                let mut out = [0.0; N];
                for (i, f) in out.iter_mut().enumerate() {
                    let at = a.offset + 4 * i;
                    *f = f32::from_le_bytes([v[at], v[at + 1], v[at + 2], v[at + 3]]);
                }
                out
            })
            .collect())
    }

    /// The vertices' four joint indices. Qt's own geometries give them as
    /// integers or as floats holding whole numbers; both are read.
    fn joints(&self, a: Attribute) -> Result<Vec<[u16; 4]>, GeometryError> {
        if self.stride == 0 {
            return Err(GeometryError::NoStride);
        }
        if a.offset + 4 * a.component.size() > self.stride {
            return Err(GeometryError::OutsideStride(Semantic::Joint, self.stride));
        }
        let size = a.component.size();
        Ok(self
            .vertex_data
            .chunks_exact(self.stride)
            .map(|v| {
                std::array::from_fn(|i| {
                    let b = &v[a.offset + i * size..];
                    match a.component {
                        ComponentType::U16 => u16::from_le_bytes([b[0], b[1]]),
                        ComponentType::U32 => u32::from_le_bytes([b[0], b[1], b[2], b[3]])
                            .min(u32::from(u16::MAX))
                            as u16,
                        ComponentType::F32 => {
                            f32::from_le_bytes([b[0], b[1], b[2], b[3]]).clamp(0.0, 65535.0) as u16
                        }
                    }
                })
            })
            .collect())
    }

    fn indices(&self, vertices: usize) -> Result<Vec<u32>, GeometryError> {
        let indices: Vec<u32> = match self.attribute(Semantic::Index) {
            None => (0..vertices as u32).collect(),
            Some(a) => match a.component {
                ComponentType::U16 => self
                    .index_data
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| u32::from(u16::from_le_bytes(*b)))
                    .collect(),
                ComponentType::U32 => self
                    .index_data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| u32::from_le_bytes(*b))
                    .collect(),
                ComponentType::F32 => {
                    return Err(GeometryError::WrongType(Semantic::Index, "U16 or U32"));
                }
            },
        };
        match indices.iter().find(|i| **i as usize >= vertices) {
            Some(&index) => Err(GeometryError::IndexOutOfRange { index, vertices }),
            None => Ok(indices),
        }
    }

    /// The shapes of the geometry as vertex indices: three a triangle, two
    /// a segment, one a point.
    fn shapes(&self, vertices: usize) -> Result<(Topology, Vec<u32>), GeometryError> {
        let i = self.indices(vertices)?;
        let mut out = Vec::new();
        let topology = match self.primitive {
            PrimitiveType::Triangles => {
                out.extend(i.as_chunks::<3>().0.iter().flatten());
                Topology::Triangles
            }
            // Every other triangle is flipped so that all face one way.
            PrimitiveType::TriangleStrip => {
                for (k, w) in i.windows(3).enumerate() {
                    if k % 2 == 0 {
                        out.extend([w[0], w[1], w[2]]);
                    } else {
                        out.extend([w[1], w[0], w[2]]);
                    }
                }
                Topology::Triangles
            }
            PrimitiveType::TriangleFan => {
                for w in i.windows(2).skip(1) {
                    out.extend([i[0], w[0], w[1]]);
                }
                Topology::Triangles
            }
            PrimitiveType::Lines => {
                out.extend(i.as_chunks::<2>().0.iter().flatten());
                Topology::Lines
            }
            PrimitiveType::LineStrip => {
                for w in i.windows(2) {
                    out.extend([w[0], w[1]]);
                }
                Topology::Lines
            }
            PrimitiveType::Points => {
                out = i;
                Topology::Points
            }
        };
        Ok((topology, out))
    }

    /// Decodes the geometry for upload. Without normals each triangle gets
    /// its own vertices and the normal of its face, counter-clockwise
    /// being the front, so the geometry is lit flat.
    pub fn to_mesh(&self) -> Result<Mesh, GeometryError> {
        self.to_mesh_from().map(|(mesh, _)| mesh)
    }

    /// The mesh [`Self::to_mesh`] makes, and the geometry's vertex each of
    /// its vertices came from: a program reading a vertex's data by its
    /// index reads it by the mesh's.
    pub(crate) fn to_mesh_from(&self) -> Result<(Mesh, Vec<u32>), GeometryError> {
        let positions = self.read_vec::<3>(Semantic::Position)?;
        let (topology, triangles) = self.shapes(positions.len())?;
        let normals = self
            .attribute(Semantic::Normal)
            .map(|_| self.read_vec::<3>(Semantic::Normal))
            .transpose()?;
        let uvs = self
            .attribute(Semantic::TexCoord0)
            .map(|_| self.read_vec::<2>(Semantic::TexCoord0))
            .transpose()?;
        // Up a picture is v's way in Qt's numbers; it runs down one in a mesh.
        let up = |[u, v]: [f32; 2]| [u, 1.0 - v];
        let uv_of = |v: usize| uvs.as_ref().map_or([0.0; 2], |u| up(u[v]));
        let uv1 = self
            .attribute(Semantic::TexCoord1)
            .map(|_| self.read_vec::<2>(Semantic::TexCoord1))
            .transpose()?;
        let skin = match (
            self.attribute(Semantic::Joint),
            self.attribute(Semantic::Weight),
        ) {
            (Some(joints), Some(_)) => {
                Some((self.joints(joints)?, self.read_vec::<4>(Semantic::Weight)?))
            }
            _ => None,
        };
        // Where each vertex of the mesh came from in the geometry.
        let mut from: Vec<u32> = Vec::new();
        let mut mesh = Mesh {
            topology,
            ..Mesh::default()
        };
        // A segment or a point has no face to take a normal from: they face
        // the viewer's side of the model, +Z, unless the data says more.
        let normals = match (topology, normals) {
            (Topology::Triangles, n) => n,
            (_, Some(n)) => Some(n),
            (_, None) => Some(vec![[0.0, 0.0, 1.0]; positions.len()]),
        };
        match normals {
            Some(normals) => {
                mesh.positions = positions;
                mesh.normals = normals;
                mesh.uvs = (0..mesh.positions.len()).map(uv_of).collect();
                mesh.indices = triangles;
                from = (0..mesh.positions.len() as u32).collect();
            }
            None => {
                for t in triangles.as_chunks::<3>().0 {
                    let p = [t[0], t[1], t[2]].map(|v| positions[v as usize]);
                    let a = Vec3::new(p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]);
                    let b = Vec3::new(p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]);
                    let n = a.cross(b).normalized();
                    for (k, v) in t.iter().enumerate() {
                        mesh.positions.push(p[k]);
                        mesh.normals.push([n.x, n.y, n.z]);
                        mesh.uvs.push(uv_of(*v as usize));
                        mesh.indices.push(mesh.positions.len() as u32 - 1);
                        from.push(*v);
                    }
                }
            }
        }
        // Only as floats: colours kept any other way are not read.
        if let Some(colors) = self
            .attribute(Semantic::Color)
            .and_then(|_| self.read_vec::<4>(Semantic::Color).ok())
        {
            mesh.colors = from.iter().map(|v| colors[*v as usize]).collect();
        }
        if let Some(uv1) = uv1 {
            mesh.uv1 = from.iter().map(|v| up(uv1[*v as usize])).collect();
        }
        if self.attribute(Semantic::LightmapUv).is_some() {
            let lightmap = self.read_vec::<2>(Semantic::LightmapUv)?;
            mesh.lightmap_uvs = from.iter().map(|v| lightmap[*v as usize]).collect();
        }
        if let Some((joints, weights)) = skin {
            mesh.joints = from.iter().map(|v| joints[*v as usize]).collect();
            mesh.weights = from.iter().map(|v| weights[*v as usize]).collect();
        }
        Ok((mesh, from))
    }
}

#[cfg(test)]
mod subset_tests {
    use super::*;

    fn triangles(indexed: bool) -> CustomGeometry {
        let mut g = CustomGeometry::new();
        g.set_vertex_data((0..18u8).flat_map(|i| f32::from(i).to_le_bytes()).collect());
        g.set_stride(12);
        g.add_attribute(Semantic::Position, 0, ComponentType::F32);
        if indexed {
            g.set_index_data(
                [5u16, 4, 3, 2, 1, 0]
                    .iter()
                    .flat_map(|i| i.to_le_bytes())
                    .collect(),
            );
            g.add_attribute(Semantic::Index, 0, ComponentType::U16);
        }
        g.add_subset(Subset {
            offset: 3,
            count: 3,
            bounds: None,
        });
        g.update();
        g
    }

    #[test]
    fn a_subset_is_its_range_of_the_indices() {
        let g = triangles(true);
        assert_eq!(g.parts()[0].to_mesh().unwrap().indices.len(), 3);
        assert_eq!(g.parts()[0].to_mesh().unwrap().positions.len(), 3);
        assert_eq!(
            g.parts()[0].to_mesh().unwrap().positions[0],
            [6.0, 7.0, 8.0]
        );
    }

    #[test]
    fn without_indices_a_subset_is_its_range_of_the_vertices() {
        let g = triangles(false);
        assert_eq!(
            g.parts()[0].to_mesh().unwrap().positions[0],
            [9.0, 10.0, 11.0]
        );
    }

    #[test]
    fn an_update_makes_its_parts_again() {
        let mut g = triangles(true);
        let before = g.parts()[0].id();
        assert_eq!(g.parts()[0].id(), before);
        g.update();
        assert_ne!(g.parts()[0].id(), before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floats(v: &[f32]) -> Vec<u8> {
        v.iter().flat_map(|f| f.to_le_bytes()).collect()
    }

    fn quad() -> CustomGeometry {
        let mut g = CustomGeometry::new();
        g.set_vertex_data(floats(&[
            0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 10.0, 10.0, 0.0, 0.0, 10.0, 0.0,
        ]));
        g.set_stride(12);
        g.add_attribute(Semantic::Position, 0, ComponentType::F32);
        g
    }

    #[test]
    fn a_missing_normal_makes_flat_faces_that_face_the_front() {
        let mut g = quad();
        g.set_index_data(
            [0u16, 1, 2, 0, 2, 3]
                .iter()
                .flat_map(|i| i.to_le_bytes())
                .collect(),
        );
        g.add_attribute(Semantic::Index, 0, ComponentType::U16);
        let m = g.to_mesh().unwrap();
        assert_eq!(m.positions.len(), 6, "one vertex for each corner of a face");
        assert_eq!(m.indices.len(), 6);
        assert!(m.normals.iter().all(|n| *n == [0.0, 0.0, 1.0]));
    }

    #[test]
    fn a_normal_attribute_is_kept_and_vertices_are_shared() {
        let mut g = CustomGeometry::new();
        g.set_vertex_data(floats(&[
            0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0,
            0.0,
        ]));
        g.set_stride(24);
        g.add_attribute(Semantic::Position, 0, ComponentType::F32);
        g.add_attribute(Semantic::Normal, 12, ComponentType::F32);
        let m = g.to_mesh().unwrap();
        assert_eq!(m.positions.len(), 3);
        assert_eq!(m.normals[0], [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_fan_and_a_strip_make_triangles_that_face_one_way() {
        let mut fan = quad();
        fan.set_primitive_type(PrimitiveType::TriangleFan);
        let m = fan.to_mesh().unwrap();
        assert_eq!(m.indices, [0, 1, 2, 3, 4, 5]);
        assert!(m.normals.iter().all(|n| *n == [0.0, 0.0, 1.0]));
        // A strip turns every other triangle round so all face one way:
        // the corners (0, 1, 2, 3) of a zigzag make 012 and 213.
        let mut strip = CustomGeometry::new();
        strip.set_vertex_data(floats(&[
            0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0, 0.0, 10.0, 10.0, 0.0,
        ]));
        strip.set_stride(12);
        strip.add_attribute(Semantic::Position, 0, ComponentType::F32);
        strip.set_primitive_type(PrimitiveType::TriangleStrip);
        let m = strip.to_mesh().unwrap();
        assert_eq!(m.positions.len(), 6);
        assert!(
            m.normals.iter().all(|n| *n == [0.0, 0.0, 1.0]),
            "{:?}",
            m.normals
        );
    }

    #[test]
    fn lines_and_points_decode_to_segments_and_points() {
        let mut g = quad();
        g.set_primitive_type(PrimitiveType::Lines);
        let m = g.to_mesh().unwrap();
        assert_eq!((m.topology, m.indices), (Topology::Lines, vec![0, 1, 2, 3]));
        assert_eq!(m.normals, vec![[0.0, 0.0, 1.0]; 4]);
        g.set_primitive_type(PrimitiveType::LineStrip);
        let m = g.to_mesh().unwrap();
        assert_eq!(m.indices, vec![0, 1, 1, 2, 2, 3]);
        g.set_primitive_type(PrimitiveType::Points);
        let m = g.to_mesh().unwrap();
        assert_eq!(
            (m.topology, m.indices),
            (Topology::Points, vec![0, 1, 2, 3])
        );
    }

    #[test]
    fn a_missing_attribute_is_named_as_itself() {
        let g = quad();
        assert_eq!(
            g.read_vec::<3>(Semantic::Normal),
            Err(GeometryError::NoAttribute(Semantic::Normal))
        );
        assert_eq!(
            g.read_vec::<2>(Semantic::TexCoord0),
            Err(GeometryError::NoAttribute(Semantic::TexCoord0))
        );
        assert_eq!(
            CustomGeometry::new().read_vec::<3>(Semantic::Position),
            Err(GeometryError::NoPosition)
        );
    }

    #[test]
    fn what_cannot_be_drawn_is_an_error() {
        let g = quad();
        assert!(g.validate().is_ok());
        assert_eq!(
            CustomGeometry::new().validate(),
            Err(GeometryError::NoPosition)
        );
        let mut g = quad();
        g.set_stride(8);
        assert!(matches!(
            g.validate(),
            Err(GeometryError::OutsideStride(..))
        ));
        let mut g = quad();
        g.set_index_data(vec![9, 0, 0, 0]);
        g.add_attribute(Semantic::Index, 0, ComponentType::U32);
        assert!(matches!(
            g.validate(),
            Err(GeometryError::IndexOutOfRange {
                index: 9,
                vertices: 4
            })
        ));
    }

    #[test]
    fn the_bounding_box_and_sphere_hold_the_bounds_or_the_positions() {
        let mut g = quad();
        let (c, r) = g.bounding_sphere();
        assert_eq!((c.x, c.y, c.z), (5.0, 5.0, 0.0));
        assert!((r - 50f32.sqrt()).abs() < 1e-4);
        let (min, max) = g.bounding_box();
        assert_eq!(
            [min.x, min.y, min.z, max.x, max.y, max.z],
            [0.0, 0.0, 0.0, 10.0, 10.0, 0.0]
        );
        g.set_bounds(
            Vec3::new(-100.0, -100.0, -100.0),
            Vec3::new(100.0, 100.0, 100.0),
        );
        let (c, r) = g.bounding_sphere();
        assert_eq!((c.x, c.y, c.z), (0.0, 0.0, 0.0));
        assert!((r - 300f32.sqrt() * 10.0 * 1.0).abs() < 1e-2);
        let (min, max) = g.bounding_box();
        assert_eq!((min.x, max.z), (-100.0, 100.0));
    }

    #[test]
    fn a_revision_is_a_new_geometry_to_compare_and_clear_keeps_the_id() {
        let mut g = quad();
        let before = g.clone();
        assert_eq!(g, before);
        g.update();
        assert_ne!(g, before);
        assert_eq!(g.id(), before.id());
        g.clear();
        assert_eq!(g.id(), before.id());
        assert!(g.vertex_data().is_empty() && g.attributes().is_empty());
        assert_ne!(CustomGeometry::new().id(), g.id());
    }
}
