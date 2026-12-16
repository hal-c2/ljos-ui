//! What the renderer draws beyond one copy of a plain mesh: the copies of
//! an instanced model, a second UV set and the joints of a skin.
//!
//! Every draw reads a range of the target's instance rows; a model drawn
//! once reads row 0, the identity, so one pipeline draws both. A mesh with
//! a second UV set or joints has a second vertex buffer and is drawn by
//! the shaders' `vs_extra`. A skinned model's joints are a slot of the
//! target's joint buffer, bound beside the model's uniforms.

use bytemuck::{Pod, Zeroable};

use crate::instancing::MAX_JOINTS;
use crate::math::Mat4;
use crate::mesh::Mesh;

/// One copy: the top three rows of the matrix put in front of the model's
/// world transform, its linear colour and its custom data. Only a
/// CustomMaterial reads the data; it rides in the same row, 16 bytes a
/// copy, so that one buffer and one binding serve every pipeline.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq, Debug)]
pub(crate) struct InstanceRow {
    rows: [[f32; 4]; 3],
    color: [f32; 4],
    data: [f32; 4],
}

impl InstanceRow {
    pub(crate) const IDENTITY: InstanceRow = InstanceRow {
        rows: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
        color: [1.0; 4],
        data: [0.0; 4],
    };

    /// The copy's place as a matrix.
    #[cfg(test)]
    pub(crate) fn matrix(&self) -> Mat4 {
        let r = &self.rows;
        Mat4([
            [r[0][0], r[1][0], r[2][0], 0.0],
            [r[0][1], r[1][1], r[2][1], 0.0],
            [r[0][2], r[1][2], r[2][2], 0.0],
            [r[0][3], r[1][3], r[2][3], 1.0],
        ])
    }

    pub(crate) fn new(m: &Mat4, color: [f32; 4], data: [f32; 4]) -> Self {
        let c = &m.0;
        let row = |r: usize| [c[0][r], c[1][r], c[2][r], c[3][r]];
        InstanceRow {
            rows: [row(0), row(1), row(2)],
            color,
            data,
        }
    }
}

/// The custom data is at location 11, after the second vertex buffer's,
/// so that the built-in shaders, which do not read it, keep their own.
pub(crate) const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    4 => Float32x4,
    5 => Float32x4,
    6 => Float32x4,
    7 => Float32x4,
    11 => Float32x4,
];

pub(crate) fn instance_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<InstanceRow>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &INSTANCE_ATTRIBUTES,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ExtraVertex {
    /// The second UV set, then the place in a lightmap: every location
    /// WebGL2 has is taken, so the two share one. A shader that reads a
    /// `vec2` there reads the UV set.
    uv1: [f32; 4],
    joints: [u16; 4],
    weights: [f32; 4],
    color: [f32; 4],
}

pub(crate) const EXTRA_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    8 => Float32x4,
    9 => Uint16x4,
    10 => Float32x4,
    12 => Float32x4,
];

pub(crate) fn extra_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<ExtraVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &EXTRA_ATTRIBUTES,
    }
}

/// What a vertex of a wireframe knows of its triangle
/// ([`crate::wire::End`]): which vertices of the mesh its other two
/// corners are, in its winding, and which one it is itself, which a custom
/// material's VERTEX_INDEX names. Each corner is placed from its own
/// attributes ([`corner_texels`]), so it follows its own joints and a
/// custom material's VERTEX program run for it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct EdgeCorners {
    pub next: u32,
    pub after: u32,
    pub source: u32,
}

/// After every location the other buffers take: 16 in all, WebGL2's most.
pub(crate) const EDGE_ATTRIBUTES: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
    13 => Uint32,
    14 => Uint32,
    15 => Uint32,
];

pub(crate) fn edge_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<EdgeCorners>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &EDGE_ATTRIBUTES,
    }
}

/// The second vertex buffer of a mesh that has a second UV set, joints,
/// colours or a place in a lightmap; `None` for one that has none of them,
/// which needs none.
pub(crate) fn upload_extra(device: &wgpu::Device, mesh: &Mesh) -> Option<wgpu::Buffer> {
    if mesh.uv1.is_empty()
        && mesh.joints.is_empty()
        && mesh.colors.is_empty()
        && mesh.lightmap_uvs.is_empty()
    {
        return None;
    }
    let vertices: Vec<ExtraVertex> = (0..mesh.positions.len())
        .map(|i| ExtraVertex {
            uv1: {
                let [u, v] = mesh
                    .uv1
                    .get(i)
                    .or(mesh.uvs.get(i))
                    .copied()
                    .unwrap_or_default();
                let [s, t] = mesh.lightmap_uvs.get(i).copied().unwrap_or_default();
                [u, v, s, t]
            },
            joints: mesh.joints.get(i).copied().unwrap_or_default(),
            weights: mesh.weights.get(i).copied().unwrap_or_default(),
            color: mesh.colors.get(i).copied().unwrap_or([1.0; 4]),
        })
        .collect();
    Some(crate::counted::create_buffer_init(
        device,
        &wgpu::util::BufferInitDescriptor {
            label: Some("ljos_3d second vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        },
    ))
}

/// Bytes one skin's joints take: a slot of the joint buffer.
pub(crate) const JOINT_SLOT: u64 = (MAX_JOINTS * std::mem::size_of::<Mat4>()) as u64;

/// Texels a mesh vertex takes in a wireframe's corner texture, in this
/// order: position, normal, the two UV sets, tangent, joints, weights,
/// colour. lit.wgsl's `corner_texel` reads them so.
pub(crate) const CORNER_TEXELS: u32 = 7;

/// Every vertex of `mesh` as [`CORNER_TEXELS`] texels of four 32-bit
/// words, floats by their bits, for a texture `width` texels wide (a
/// multiple of [`CORNER_TEXELS`]) and as many rows as they fill, the last
/// padded. A mesh with no second buffer reads as its vertex stage has it:
/// UV1 its UV0, no joints, white.
pub(crate) fn corner_texels(mesh: &Mesh, tangents: &[[f32; 4]], width: u32) -> Vec<[u32; 4]> {
    let per_row = (width / CORNER_TEXELS).max(1) as usize;
    let n = mesh.positions.len();
    let rows = n.div_ceil(per_row).max(1);
    let mut texels = vec![[0u32; 4]; rows * per_row * CORNER_TEXELS as usize];
    let bits = |v: [f32; 4]| v.map(f32::to_bits);
    let three = |v: Option<&[f32; 3]>| {
        let v = v.copied().unwrap_or_default();
        [v[0], v[1], v[2], 0.0]
    };
    for i in 0..n {
        let uv = mesh.uvs.get(i).copied().unwrap_or_default();
        let uv1 = mesh.uv1.get(i).copied().unwrap_or(uv);
        let at = i * CORNER_TEXELS as usize;
        texels[at] = bits(three(mesh.positions.get(i)));
        texels[at + 1] = bits(three(mesh.normals.get(i)));
        texels[at + 2] = bits([uv[0], uv[1], uv1[0], uv1[1]]);
        texels[at + 3] = bits(tangents.get(i).copied().unwrap_or_default());
        texels[at + 4] = mesh
            .joints
            .get(i)
            .copied()
            .unwrap_or_default()
            .map(u32::from);
        texels[at + 5] = bits(mesh.weights.get(i).copied().unwrap_or_default());
        texels[at + 6] = bits(mesh.colors.get(i).copied().unwrap_or([1.0; 4]));
    }
    texels
}

/// The size of the texture [`corner_texels`] fill for `vertices` mesh
/// vertices, rows of whole vertices no wider than `limit`; `None` when
/// they need more rows than `limit` too.
pub(crate) fn corner_size(vertices: usize, limit: u32) -> Option<[u32; 2]> {
    let per_row = (limit / CORNER_TEXELS).max(1);
    let n = u32::try_from(vertices.max(1)).ok()?;
    let width = n.min(per_row) * CORNER_TEXELS;
    let rows = n.div_ceil(per_row);
    (width <= limit && rows <= limit).then_some([width, rows])
}

/// The corner texture of a wireframe that has none: all zeros, so every
/// corner it reads is at the origin and a triangle shows its front.
pub(crate) fn no_corners(device: &wgpu::Device) -> wgpu::TextureView {
    corner_texture(device, [1, 1]).create_view(&wgpu::TextureViewDescriptor::default())
}

pub(crate) fn corner_texture(device: &wgpu::Device, [width, height]: [u32; 2]) -> wgpu::Texture {
    crate::counted::create_texture(
        device,
        &wgpu::TextureDescriptor {
            label: Some("ljos_3d wireframe corners"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
    )
}

/// A model's uniforms and its joints, each at a dynamic offset, and for
/// a wireframe drawn from its edges the corner texture of its triangles
/// ([`corner_texels`]). Only the wireframe's layout has the corners: GL
/// gives every texture of a pipeline layout a unit of one table of 16
/// whether a stage reads it or not ([`crate::gpu::GL_TEXTURE_UNITS`]), and
/// a lightmapped model needs all 16 without them.
pub(crate) fn model_entries(corners: bool) -> Vec<wgpu::BindGroupLayoutEntry> {
    let entry = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: None,
        },
        count: None,
    };
    let mut entries = vec![entry(0), entry(1)];
    if corners {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        });
    }
    entries
}

pub(crate) fn model_layout(device: &wgpu::Device, corners: bool) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(if corners {
            "ljos_3d model with corners"
        } else {
            "ljos_3d model"
        }),
        entries: &model_entries(corners),
    })
}

/// A buffer that holds rows of `T`, grown as more are needed, written only
/// where they changed since the last frame.
pub(crate) struct Rows<T> {
    pub(crate) buffer: wgpu::Buffer,
    capacity: u64,
    written: Vec<T>,
    label: &'static str,
    usage: wgpu::BufferUsages,
}

impl<T: Pod> Rows<T> {
    pub(crate) fn new(
        device: &wgpu::Device,
        label: &'static str,
        usage: wgpu::BufferUsages,
        capacity: u64,
    ) -> Self {
        Rows {
            buffer: Self::buffer(device, label, usage, capacity),
            capacity,
            written: Vec::new(),
            label,
            usage,
        }
    }

    fn buffer(
        device: &wgpu::Device,
        label: &str,
        usage: wgpu::BufferUsages,
        capacity: u64,
    ) -> wgpu::Buffer {
        crate::counted::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some(label),
                size: capacity * std::mem::size_of::<T>() as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        )
    }

    /// Writes `rows`. Whether the buffer was made again, which a bind
    /// group holding it must be too.
    pub(crate) fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, rows: &[T]) -> bool {
        let grown = rows.len() as u64 > self.capacity;
        if grown {
            self.capacity = (rows.len() as u64).next_power_of_two();
            self.buffer = Self::buffer(device, self.label, self.usage, self.capacity);
            self.written.clear();
        }
        // Compared as bytes, which is what the GPU is given: one memcmp for
        // a frame that changed none, which most of a still scene's are.
        let (new, old): (&[u8], &[u8]) = (
            bytemuck::cast_slice(rows),
            bytemuck::cast_slice(&self.written),
        );
        if new == old {
            return grown;
        }
        // From the first row that differs to the last: one of a thousand
        // models drawn as one that moves changes its own row alone.
        let size = std::mem::size_of::<T>();
        let common = rows.len().min(self.written.len());
        let differs = |&i: &usize| new[i * size..][..size] != old[i * size..][..size];
        let first = (0..common).find(differs).unwrap_or(common);
        let end = if rows.len() > common {
            rows.len()
        } else {
            (first..common).rev().find(differs).map_or(first, |i| i + 1)
        };
        if first < end {
            let offset = first as u64 * std::mem::size_of::<T>() as u64;
            crate::counted::write_buffer(
                queue,
                &self.buffer,
                offset,
                bytemuck::cast_slice(&rows[first..end]),
            );
        }
        // What was written is what is kept, without copying the rows that
        // stayed.
        self.written.truncate(rows.len());
        let kept = end.min(self.written.len());
        if first < kept {
            self.written[first..kept].copy_from_slice(&rows[first..kept]);
        }
        let len = self.written.len();
        self.written.extend_from_slice(&rows[len..]);
        grown
    }
}

/// The joint buffer's slots as one value each: what a skinned draw binds
/// at `slot * JOINT_SLOT`. Slot 0 is bound by every unskinned draw, and
/// never read.
pub(crate) type JointSlot = [[[f32; 4]; 4]; MAX_JOINTS];

/// A skin's palette as a slot.
pub(crate) fn joint_slot(palette: &[Mat4]) -> JointSlot {
    let mut slot = [[[0.0; 4]; 4]; MAX_JOINTS];
    for (s, m) in slot.iter_mut().zip(palette) {
        *s = m.0;
    }
    slot
}

/// The sphere around spheres: their box's.
pub(crate) fn union(
    spheres: impl Iterator<Item = (crate::math::Vec3, f32)>,
) -> Option<(crate::math::Vec3, f32)> {
    use crate::math::Vec3;
    let mut lo = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut hi = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    let mut any = false;
    for (c, r) in spheres {
        any = true;
        lo = Vec3::new(lo.x.min(c.x - r), lo.y.min(c.y - r), lo.z.min(c.z - r));
        hi = Vec3::new(hi.x.max(c.x + r), hi.y.max(c.y + r), hi.z.max(c.z + r));
    }
    any.then(|| {
        let centre = (lo + hi) * 0.5;
        (centre, (hi - centre).length())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_wrap_into_rows_and_a_mesh_past_the_texture_limit_has_none() {
        // 8192 texels a row hold 1170 vertices' seven each.
        assert_eq!(corner_size(3, 8192), Some([21, 1]));
        assert_eq!(corner_size(1170, 8192), Some([8190, 1]));
        assert_eq!(corner_size(1171, 8192), Some([8190, 2]));
        assert_eq!(corner_size(1170 * 8192, 8192), Some([8190, 8192]));
        // One more row than the texture may have: its wireframe binds the
        // zero texture, and its edges show their front.
        assert_eq!(corner_size(1170 * 8192 + 1, 8192), None);
        assert_eq!(corner_size(0, 8192), Some([7, 1]), "never empty");
    }
}
