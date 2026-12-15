//! The device side of the author's programs: a CustomMaterial's pipelines
//! and the uniforms and samplers each draw binds, and the layouts and
//! pipelines of an Effect's passes.
//!
//! A program is compiled once per device and shared by every material,
//! pass and view that runs it; it is let go when no scene holds it. Its
//! uniform block starts with [`Header`], which the renderer fills, and
//! goes on with the author's properties where [`Program::write_values`]
//! puts them.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use bytemuck::{Pod, Zeroable};

use crate::custom::{
    Blend, CustomMaterial, EFFECT_FRAGMENT, EFFECT_VERTEX, HEADER_ROWS, MATERIAL_FRAGMENT,
    MATERIAL_FRAGMENT_EDGES, MATERIAL_VERTEX, MATERIAL_VERTEX_EDGES, MATERIAL_VERTEX_EXTRA,
    MATERIAL_VERTEX_EXTRA_EDGES, MorphTexels, Morphing, Program, ProgramKind, Screen,
};
use crate::maps::{self, Maps};
use crate::mesh::Topology;
use crate::scene::CullMode;
use crate::texture::{Sampling, Texture};

/// The binding of a program's uniform block; its textures follow it, each
/// with its sampler after it, and the depth is at 30 and 31.
const BLOCK: u32 = 32;
const DEPTH: u32 = 30;
/// SCREEN_TEXTURE and its sampler.
const SCREEN: u32 = 28;
/// What a shape's targets have of each vertex, and its sampler, for a
/// program that goes towards them itself.
const MORPHS: u32 = 26;

/// What the renderer tells every program, in the block's first rows.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq)]
pub(crate) struct Header {
    pub model: [[f32; 4]; 4],
    pub normal: [[f32; 4]; 4],
    pub view: [[f32; 4]; 4],
    pub projection: [[f32; 4]; 4],
    pub inverse_projection: [[f32; 4]; 4],
    pub view_projection: [[f32; 4]; 4],
    /// w is 1 for an orthographic camera.
    pub camera: [f32; 4],
    pub direction: [f32; 4],
    /// The clip planes and the frame's number.
    pub clip: [f32; 4],
    /// The input's size and the output's, in pixels.
    pub sizes: [f32; 4],
    /// How much each of a shape's targets weighs, for a program that goes
    /// towards them itself.
    pub morph_by: [[f32; 4]; 2],
    /// How many targets there are and how many vertices a row of their
    /// texels holds.
    pub morphs: [f32; 4],
}

impl Header {
    /// What `morphs` puts in the header's last rows.
    pub(crate) fn morphing(mut self, morphs: Option<&crate::custom::Morphs>) -> Self {
        if let Some(m) = morphs {
            for (i, w) in m.weights.iter().take(crate::custom::MORPH_MAX).enumerate() {
                self.morph_by[i / 4][i % 4] = *w;
            }
            self.morphs = [m.texels.count as f32, m.texels.width as f32, 0.0, 0.0];
        }
        self
    }
}

const _: () = assert!(std::mem::size_of::<Header>() == HEADER_ROWS * 16);

/// The block of `program` with `header` and `values`, ready to upload.
pub(crate) fn block(
    program: &Program,
    header: &Header,
    values: &[crate::custom::UniformValue],
) -> Vec<u8> {
    let mut bytes = vec![0; program.block_size()];
    bytes[..HEADER_ROWS * 16].copy_from_slice(bytemuck::bytes_of(header));
    program.write_values(values, &mut bytes);
    bytes
}

struct Compiled {
    program: Weak<Program>,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    module: wgpu::ShaderModule,
}

/// A blending material's factors.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Blending {
    pub(crate) source: Blend,
    pub(crate) destination: Blend,
    pub(crate) source_alpha: Blend,
    pub(crate) destination_alpha: Blend,
}

/// What a custom material's pipeline differs by.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct MaterialKey {
    pub program: u64,
    pub cull: CullMode,
    pub depth_write: bool,
    pub samples: u32,
    pub format: wgpu::TextureFormat,
    /// The author's factors, where both are given; the picture's own
    /// premultiplied blending otherwise.
    pub blend: Option<Blending>,
    pub topology: Topology,
    /// The mesh has a second vertex buffer.
    pub extra: bool,
    /// `DebugSettings.wireframeEnabled`: its triangles drawn as edges.
    pub wire: crate::wire::Wire,
}

/// What one custom draw binds on a target, kept while the material keeps
/// its program and textures, so that a still material uploads nothing.
pub(crate) struct Slot {
    program: u64,
    textures: Vec<Option<(u64, Sampling)>>,
    /// The generation of the screen texture it binds.
    screen: Option<u64>,
    depth: Option<u64>,
    /// The targets' texels it binds.
    morphs: Option<u64>,
    buffer: wgpu::Buffer,
    pub(crate) group: wgpu::BindGroup,
    written: Vec<u8>,
}

pub(crate) struct Programs {
    compiled: HashMap<u64, Compiled>,
    /// One pipeline, or for a wireframe one for each side
    /// ([`MATERIAL_VERTEX_EDGES`]).
    materials: HashMap<MaterialKey, Vec<wgpu::RenderPipeline>>,
    effects: HashMap<(u64, wgpu::TextureFormat), wgpu::RenderPipeline>,
    /// What a texture that is missing or disabled reads: opaque black.
    black: Option<wgpu::TextureView>,
    black_cube: Option<wgpu::TextureView>,
    sampler: wgpu::Sampler,
    depth_sampler: wgpu::Sampler,
    /// Linear between mip levels, for SCREEN_MIP_TEXTURE's.
    screen_sampler: wgpu::Sampler,
    /// Shapes' targets' texels, uploaded once while a scene holds them.
    morphs: HashMap<u64, (Weak<MorphTexels>, wgpu::TextureView)>,
    /// What a program that goes towards targets itself reads of a shape
    /// with none.
    no_morphs: Option<wgpu::TextureView>,
}

impl Programs {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        Programs {
            compiled: HashMap::new(),
            materials: HashMap::new(),
            effects: HashMap::new(),
            black: None,
            black_cube: None,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ljos_3d program"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            depth_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ljos_3d program depth"),
                ..Default::default()
            }),
            screen_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ljos_3d program screen"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            morphs: HashMap::new(),
            no_morphs: None,
        }
    }

    /// The view of `texels`, uploaded the first time, or of an empty layer
    /// for a shape with no targets.
    fn morph_view(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texels: Option<&Arc<MorphTexels>>,
    ) -> wgpu::TextureView {
        let Some(texels) = texels else {
            return self
                .no_morphs
                .get_or_insert_with(|| upload_texels(device, queue, 1, 1, 1, &[0.0; 4]))
                .clone();
        };
        self.morphs
            .entry(texels.id())
            .or_insert_with(|| {
                let layers = (2 * texels.count).max(1);
                let view = upload_texels(
                    device,
                    queue,
                    texels.width,
                    texels.height,
                    layers,
                    &texels.texels,
                );
                (Arc::downgrade(texels), view)
            })
            .1
            .clone()
    }

    /// The linear, clamping sampler an effect reads its input and buffers
    /// with.
    pub(crate) fn sampler(&self) -> &wgpu::Sampler {
        &self.sampler
    }

    pub(crate) fn black(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> wgpu::TextureView {
        self.black
            .get_or_insert_with(|| {
                let level = (1, 1, vec![0, 0, 0, 255]);
                maps::upload(device, queue, "ljos_3d no texture", false, &[level])
            })
            .clone()
    }

    /// What a sampler with nothing to read reads: opaque black, a cube of
    /// it where `cube` says.
    pub(crate) fn black_of(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cube: bool,
    ) -> wgpu::TextureView {
        if !cube {
            return self.black(device, queue);
        }
        self.black_cube
            .get_or_insert_with(|| crate::cube::black(device, queue))
            .clone()
    }

    /// Lets go of the programs no scene holds any more, and their
    /// pipelines.
    pub(crate) fn sweep(&mut self) {
        // Every render, and not only when a shape still reads its targets:
        // the last one to go leaves no draw that would clear the rest.
        self.morphs.retain(|_, (held, _)| held.strong_count() > 0);
        let before = self.compiled.len();
        self.compiled.retain(|_, c| c.program.strong_count() > 0);
        if self.compiled.len() != before {
            let compiled = &self.compiled;
            self.materials
                .retain(|k, _| compiled.contains_key(&k.program));
            self.effects.retain(|k, _| compiled.contains_key(&k.0));
        }
    }

    fn compile(
        &mut self,
        device: &wgpu::Device,
        program: &Arc<Program>,
        shared: &[&wgpu::BindGroupLayout],
    ) {
        self.compiled.entry(program.id()).or_insert_with(|| {
            let mut entries = vec![wgpu::BindGroupLayoutEntry {
                binding: BLOCK,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }];
            for i in 0..texture_count(program) as u32 {
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: BLOCK + 1 + 2 * i,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: if program.cube_binding(i as usize) {
                            wgpu::TextureViewDimension::Cube
                        } else {
                            wgpu::TextureViewDimension::D2
                        },
                        multisampled: false,
                    },
                    count: None,
                });
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: BLOCK + 2 + 2 * i,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                });
            }
            if program.reads_depth() {
                // Depth is never filtered: it is read as the float it is.
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: DEPTH,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                });
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: DEPTH + 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                });
            }
            if program.morphing() == Morphing::Itself {
                // Read whole, a texel a vertex.
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: MORPHS,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                });
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: MORPHS + 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                });
            }
            if program.screen() != Screen::None {
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: SCREEN,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                });
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: SCREEN + 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                });
            }
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ljos_3d program"),
                entries: &entries,
            });
            // A material's block is its third group, beside the frame,
            // the model and the probe the lit shader binds; an effect's
            // and a sky's is its only one.
            let groups: Vec<Option<&wgpu::BindGroupLayout>> = match program.kind() {
                ProgramKind::Effect | ProgramKind::Sky => vec![Some(&layout)],
                _ => vec![
                    Some(shared[0]),
                    Some(shared[1]),
                    Some(&layout),
                    Some(shared[2]),
                ],
            };
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ljos_3d program"),
                bind_group_layouts: &groups,
                immediate_size: 0,
            });
            let module = crate::counted::create_shader_module(
                device,
                wgpu::ShaderModuleDescriptor {
                    label: Some("ljos_3d program"),
                    // What a snippet samples inside its own branches is Qt's to allow and
                    // WebGPU's to refuse; off, it reads as it does everywhere else.
                    source: wgpu::ShaderSource::Wgsl(
                        format!(
                            "diagnostic(off, derivative_uniformity);\n{}",
                            program.wgsl()
                        )
                        .into(),
                    ),
                },
            );
            Compiled {
                program: Arc::downgrade(program),
                layout,
                pipeline_layout,
                module,
            }
        });
    }

    /// Makes the pipeline of a custom material, unless it is there.
    /// `shared` are the frame's, the model's and the probe's layouts.
    pub(crate) fn material_pipeline(
        &mut self,
        device: &wgpu::Device,
        program: &Arc<Program>,
        key: MaterialKey,
        shared: [&wgpu::BindGroupLayout; 3],
        vertex: wgpu::VertexBufferLayout<'_>,
        depth_format: wgpu::TextureFormat,
    ) {
        if self.materials.contains_key(&key) {
            return;
        }
        self.compile(device, program, &shared);
        let c = &self.compiled[&key.program];
        let blend = match key.blend {
            None => wgpu::BlendState::REPLACE,
            Some(b) => {
                let component = |src, dst| wgpu::BlendComponent {
                    src_factor: factor(src),
                    dst_factor: factor(dst),
                    operation: wgpu::BlendOperation::Add,
                };
                let or = |alpha, colour| {
                    if alpha == Blend::NoBlend {
                        colour
                    } else {
                        alpha
                    }
                };
                wgpu::BlendState {
                    color: component(b.source, b.destination),
                    alpha: component(
                        or(b.source_alpha, b.source),
                        or(b.destination_alpha, b.destination),
                    ),
                }
            }
        };
        let edges = key.wire != crate::wire::Wire::Off;
        let sides = if edges { 0..2 } else { 0..1 };
        let pipelines = sides.map(|side| {
            crate::counted::create_render_pipeline(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("ljos_3d custom material"),
                    layout: Some(&c.pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &c.module,
                        entry_point: Some(match (key.extra, edges) {
                            (false, false) => MATERIAL_VERTEX,
                            (true, false) => MATERIAL_VERTEX_EXTRA,
                            (false, true) => MATERIAL_VERTEX_EDGES[side],
                            (true, true) => MATERIAL_VERTEX_EXTRA_EDGES[side],
                        }),
                        compilation_options: Default::default(),
                        buffers: &[
                            Some(vertex.clone()),
                            Some(crate::gpu_extra::instance_layout()),
                            key.extra.then(crate::gpu_extra::extra_layout),
                            edges.then(crate::gpu_extra::edge_layout),
                        ],
                    },
                    primitive: crate::wire::primitive(
                        key.topology,
                        key.wire,
                        key.cull,
                        wgpu::FrontFace::Ccw,
                    ),
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: depth_format,
                        depth_write_enabled: Some(key.depth_write),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: key.samples,
                        ..Default::default()
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &c.module,
                        entry_point: Some(if edges {
                            MATERIAL_FRAGMENT_EDGES[side]
                        } else {
                            MATERIAL_FRAGMENT
                        }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: key.format,
                            blend: Some(blend),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                },
            )
        });
        self.materials.insert(key, pipelines.collect());
    }

    /// The pipelines a custom draw is drawn with, in turn: one, or for a
    /// wireframe its front's and its back's.
    pub(crate) fn material(&self, key: &MaterialKey) -> &[wgpu::RenderPipeline] {
        &self.materials[key]
    }

    /// Makes the pipeline of an effect's pass writing `format`, unless it
    /// is there.
    pub(crate) fn effect_pipeline(
        &mut self,
        device: &wgpu::Device,
        program: &Arc<Program>,
        format: wgpu::TextureFormat,
    ) -> &wgpu::RenderPipeline {
        self.compile(device, program, &[]);
        let c = &self.compiled[&program.id()];
        self.effects
            .entry((program.id(), format))
            .or_insert_with(|| {
                crate::counted::create_render_pipeline(
                    device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("ljos_3d effect"),
                        layout: Some(&c.pipeline_layout),
                        vertex: wgpu::VertexState {
                            module: &c.module,
                            entry_point: Some(EFFECT_VERTEX),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: wgpu::PrimitiveState {
                            topology: wgpu::PrimitiveTopology::TriangleStrip,
                            ..Default::default()
                        },
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &c.module,
                            entry_point: Some(EFFECT_FRAGMENT),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: None,
                    },
                )
            })
    }

    /// The layout of `program`'s group, once the program is compiled.
    pub(crate) fn layout(&self, program: &Program) -> &wgpu::BindGroupLayout {
        &self.compiled[&program.id()].layout
    }

    /// A group of `program` binding `buffer` as its block, `textures` in
    /// their order, and each of `reads` the program reads.
    pub(crate) fn group(
        &self,
        device: &wgpu::Device,
        program: &Program,
        buffer: &wgpu::Buffer,
        textures: &[(wgpu::TextureView, wgpu::Sampler)],
        reads: Reads<'_>,
    ) -> wgpu::BindGroup {
        let Reads {
            depth,
            screen,
            morphs,
        } = reads;
        let mut entries = vec![wgpu::BindGroupEntry {
            binding: BLOCK,
            resource: buffer.as_entire_binding(),
        }];
        if program.morphing() == Morphing::Itself {
            let view = morphs.expect("a program that goes towards targets itself is given them");
            entries.push(wgpu::BindGroupEntry {
                binding: MORPHS,
                resource: wgpu::BindingResource::TextureView(view),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: MORPHS + 1,
                resource: wgpu::BindingResource::Sampler(&self.depth_sampler),
            });
        }
        for (i, (view, sampler)) in textures.iter().enumerate() {
            let i = i as u32;
            entries.push(wgpu::BindGroupEntry {
                binding: BLOCK + 1 + 2 * i,
                resource: wgpu::BindingResource::TextureView(view),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: BLOCK + 2 + 2 * i,
                resource: wgpu::BindingResource::Sampler(sampler),
            });
        }
        if program.reads_depth() {
            let view = depth.expect("a program that reads the depth is given it");
            entries.push(wgpu::BindGroupEntry {
                binding: DEPTH,
                resource: wgpu::BindingResource::TextureView(view),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: DEPTH + 1,
                resource: wgpu::BindingResource::Sampler(&self.depth_sampler),
            });
        }
        if program.screen() != Screen::None {
            let view = screen.expect("a program that reads the screen is given it");
            entries.push(wgpu::BindGroupEntry {
                binding: SCREEN,
                resource: wgpu::BindingResource::TextureView(view),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: SCREEN + 1,
                resource: wgpu::BindingResource::Sampler(&self.screen_sampler),
            });
        }
        crate::counted::create_bind_group(
            device,
            &wgpu::BindGroupDescriptor {
                label: Some("ljos_3d program"),
                layout: &self.compiled[&program.id()].layout,
                entries: &entries,
            },
        )
    }

    /// Makes `slots[i]` bind `material` with `header`, uploading what
    /// changed since it last did. `screen` is the target's screen texture
    /// and its generation, for a material that reads it; `depth` the same
    /// of the scene's depth.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bind_material(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        maps: &mut Maps,
        slots: &mut Vec<Slot>,
        i: usize,
        material: &CustomMaterial,
        header: &Header,
        screen: Option<(&wgpu::TextureView, u64)>,
        depth: Option<(&wgpu::TextureView, u64)>,
    ) {
        let program = &material.program;
        let mut textures = Vec::with_capacity(material.textures.len());
        let mut keys = Vec::with_capacity(material.textures.len());
        for (t, &cube) in material.textures.iter().zip(program.cubes()) {
            let mut read = |t: &Texture| {
                if cube {
                    maps.cube(device, queue, t)
                } else {
                    maps.single(device, queue, t)
                }
            };
            match t.as_ref().and_then(|t| Some((t, read(t)?))) {
                Some((t, bound)) => {
                    keys.push(Some((t.image.id(), t.sampling)));
                    textures.push(bound);
                }
                None => {
                    keys.push(None);
                    textures.push((self.black_of(device, queue, cube), self.sampler.clone()));
                }
            }
        }
        let bytes = block(program, header, &material.values);
        let itself = program.morphing() == Morphing::Itself;
        let texels = material.morphs.as_ref().map(|m| &m.texels);
        let morph_key = itself.then(|| texels.map_or(0, |t| t.id()));
        let fresh = slots.get(i).is_none_or(|s| {
            s.program != program.id()
                || s.textures != keys
                || s.screen != screen.map(|s| s.1)
                || s.depth != depth.map(|d| d.1)
                || s.morphs != morph_key
        });
        if fresh {
            let buffer = crate::counted::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("ljos_3d custom material"),
                    size: bytes.len() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            let morphs = itself.then(|| self.morph_view(device, queue, texels));
            let group = self.group(
                device,
                program,
                &buffer,
                &textures,
                Reads {
                    depth: depth.map(|d| d.0),
                    screen: screen.map(|s| s.0),
                    morphs: morphs.as_ref(),
                },
            );
            let slot = Slot {
                program: program.id(),
                textures: keys,
                screen: screen.map(|s| s.1),
                depth: depth.map(|d| d.1),
                morphs: morph_key,
                buffer,
                group,
                written: Vec::new(),
            };
            if i < slots.len() {
                slots[i] = slot;
            } else {
                slots.push(slot);
            }
        }
        let slot = &mut slots[i];
        if slot.written != bytes {
            crate::counted::write_buffer(queue, &slot.buffer, 0, &bytes);
            slot.written = bytes;
        }
    }
}

/// What a program's group binds beside its block and textures, each where
/// the program reads it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Reads<'a> {
    /// The scene's depth.
    pub(crate) depth: Option<&'a wgpu::TextureView>,
    /// The scene behind it.
    pub(crate) screen: Option<&'a wgpu::TextureView>,
    /// The shape's targets.
    pub(crate) morphs: Option<&'a wgpu::TextureView>,
}

/// Four floats a texel, `layers` layers of `width` by `height`.
fn upload_texels(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    layers: u32,
    texels: &[f32],
) -> wgpu::TextureView {
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: layers,
    };
    let texture = crate::counted::create_texture(
        device,
        &wgpu::TextureDescriptor {
            label: Some("ljos_3d morph targets"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
    );
    crate::counted::write_texture(
        queue,
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(texels),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(16 * width),
            rows_per_image: Some(height),
        },
        size,
    );
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// An effect binds its INPUT before the author's textures.
fn texture_count(program: &Program) -> usize {
    program.textures().len() + usize::from(program.kind() == ProgramKind::Effect)
}

fn factor(b: Blend) -> wgpu::BlendFactor {
    use wgpu::BlendFactor as F;
    match b {
        Blend::NoBlend | Blend::Zero => F::Zero,
        Blend::One => F::One,
        Blend::SrcColor => F::Src,
        Blend::OneMinusSrcColor => F::OneMinusSrc,
        Blend::DstColor => F::Dst,
        Blend::OneMinusDstColor => F::OneMinusDst,
        Blend::SrcAlpha => F::SrcAlpha,
        Blend::OneMinusSrcAlpha => F::OneMinusSrcAlpha,
        Blend::DstAlpha => F::DstAlpha,
        Blend::OneMinusDstAlpha => F::OneMinusDstAlpha,
        // WebGPU has one constant, and no blend constant is ever set, so
        // it is transparent black either way.
        Blend::ConstantColor | Blend::ConstantAlpha => F::Constant,
        Blend::OneMinusConstantColor | Blend::OneMinusConstantAlpha => F::OneMinusConstant,
        Blend::SrcAlphaSaturate => F::SrcAlphaSaturated,
    }
}
