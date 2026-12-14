//! A shader effect's program in egui's own pass, on egui-wgpu's device: what
//! the wgpu painter draws for a [`ShaderPaint`].
//!
//! B0 hands a shader effect over as a paint callback holding a
//! [`ShaderPaint`]. egui-wgpu's callbacks cannot reach the textures egui
//! uploaded, so once this frame's textures are up the host swaps each such
//! callback for a [`ShaderWgpuPaint`], which holds them ([`paint_shaders`]).
//! Its `prepare` makes the program's pipeline the first time the program is
//! drawn, and writes the uniform buffer, the grid and the bind groups when
//! they change; `paint` draws the grid into the viewport egui-wgpu sets to
//! the callback's rectangle, clipped as any shape is.
//!
//! Each stage runs from its WGSL ([`ljos_shader::Compiled::wgsl`]). The
//! blocks of both stages are ranges of one buffer at the groups and
//! bindings the WGSL gives them ([`ljos_shader::Program::ranges`]), and each
//! texture is sampled with the sampler its `ShaderEffect` property asks for.
//! On a native device a program wgpu refuses draws nothing, as one GL does
//! not link, and is said: its modules once, its pipeline once for each
//! blending and culling it is drawn with. On the web wgpu's errors come
//! after the frame, so a refusal is not seen here and is the browser's to
//! report.
//!
//! Unlike the GL painter it keeps no picture of an effect that has not
//! changed, and samples no mipmaps: egui-wgpu's textures have one level.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use egui::epaint::{ClippedPrimitive, Primitive};
use egui_wgpu::{CallbackResources, CallbackTrait, RenderState, ScreenDescriptor, wgpu};
use ljos_render::b0::ShaderPaint;
use ljos_render::kurbo::Rect;
use ljos_render::ljos_shader::Program;
use ljos_render::{Cull, Viewport};

/// `primitives` with each shader effect's callback made one egui-wgpu
/// draws, holding the textures egui has uploaded for it; `None` when the
/// frame has none. Called after the frame's textures are uploaded, so a
/// picture shown for the first time is there.
pub fn paint_shaders(
    state: &RenderState,
    primitives: &[ClippedPrimitive],
) -> Option<Vec<ClippedPrimitive>> {
    let mut renderer = state.renderer.write();
    if !primitives.iter().any(|p| shader_of(p).is_some()) {
        // What earlier frames drew goes with them.
        if let Some(r) = renderer.callback_resources.get_mut::<ShaderResources>() {
            r.retain(&HashSet::new());
        }
        return None;
    }
    if !renderer.callback_resources.contains::<ShaderResources>() {
        let r = ShaderResources::new(&state.device, state.target_format);
        renderer.callback_resources.insert(r);
    }
    let mut drawn = HashSet::new();
    let out = primitives
        .iter()
        .map(|p| {
            let (Some(paint), Primitive::Callback(cb)) = (shader_of(p), &p.primitive) else {
                return p.clone();
            };
            let textures = paint
                .textures
                .iter()
                .map(|id| {
                    id.and_then(|id| renderer.texture(&id))
                        .and_then(|t| t.texture.clone())
                })
                .collect();
            drawn.insert(Arc::as_ptr(&paint) as usize);
            ClippedPrimitive {
                clip_rect: p.clip_rect,
                primitive: Primitive::Callback(egui_wgpu::Callback::new_paint_callback(
                    cb.rect,
                    ShaderWgpuPaint {
                        paint,
                        textures,
                        rect: cb.rect,
                    },
                )),
            }
        })
        .collect();
    renderer
        .callback_resources
        .get_mut::<ShaderResources>()
        .expect("installed above")
        .retain(&drawn);
    Some(out)
}

fn shader_of(p: &ClippedPrimitive) -> Option<Arc<ShaderPaint>> {
    let Primitive::Callback(cb) = &p.primitive else {
        return None;
    };
    Arc::clone(&cb.callback).downcast::<ShaderPaint>().ok()
}

/// One shader effect's draw, as egui-wgpu runs it.
#[derive(Debug)]
pub struct ShaderWgpuPaint {
    pub paint: Arc<ShaderPaint>,
    /// One per [`ljos_render::ShaderOp::textures`]: the texture egui
    /// uploaded for it, or none, which samples transparent black.
    pub textures: Vec<Option<wgpu::Texture>>,
    /// The callback's rectangle, in points: where egui-wgpu sets the
    /// viewport.
    pub rect: egui::Rect,
}

impl ShaderWgpuPaint {
    /// The shape that draws `self` over its rectangle.
    pub fn shape(self) -> egui::Shape {
        let rect = self.rect;
        egui::Shape::Callback(egui_wgpu::Callback::new_paint_callback(rect, self))
    }

    fn key(&self) -> usize {
        Arc::as_ptr(&self.paint) as usize
    }
}

impl CallbackTrait for ShaderWgpuPaint {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        // Not installed: the host draws no shader effects.
        if let Some(r) = resources.get_mut::<ShaderResources>() {
            r.prepare(device, queue, screen, self);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(r) = resources.get::<ShaderResources>() else {
            return;
        };
        let Some(d) = r.draws.get(&self.key()) else {
            return;
        };
        let Some(grid) = &d.grid else {
            return;
        };
        pass.set_pipeline(&d.pipeline);
        for (group, bind_group) in d.bind_groups.iter().enumerate() {
            if let Some(b) = bind_group {
                pass.set_bind_group(group as u32, b, &[]);
            }
        }
        pass.set_vertex_buffer(0, grid.vertices.slice(..));
        pass.set_index_buffer(grid.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..grid.count, 0, 0..1);
    }
}

/// Pipelines by program, samplers and each effect's buffers, kept in
/// egui-wgpu's callback resources. For a renderer of one sample and no
/// depth buffer, as the shell makes.
pub struct ShaderResources {
    format: wgpu::TextureFormat,
    /// What an unset texture samples: transparent black.
    empty: wgpu::TextureView,
    samplers: HashMap<Sampling, wgpu::Sampler>,
    /// By the program's address; each holds its program, so the address
    /// is not reused while it is here.
    programs: HashMap<usize, Built>,
    /// By the address of the [`ShaderPaint`] drawn.
    draws: HashMap<usize, Drawn>,
    /// The draws of the frame before that this one did not draw: an effect
    /// whose paint changed takes its buffers over.
    spare: Vec<Drawn>,
}

impl std::fmt::Debug for ShaderResources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShaderResources")
            .field("format", &self.format)
            .field("programs", &self.programs.len())
            .field("draws", &self.draws.len())
            .finish_non_exhaustive()
    }
}

/// How a texture is sampled: smooth, and whether it repeats across and
/// down.
type Sampling = (bool, [bool; 2]);

/// A program as wgpu has it, or `None` where wgpu refused it.
struct Built {
    program: Arc<Program>,
    layout: Option<Layout>,
    pipelines: HashMap<(bool, Cull), Option<wgpu::RenderPipeline>>,
}

struct Layout {
    /// By group number; `None` for a group nothing is in.
    groups: Vec<Option<Group>>,
    pipeline: wgpu::PipelineLayout,
    vertex: wgpu::ShaderModule,
    fragment: wgpu::ShaderModule,
}

struct Group {
    layout: wgpu::BindGroupLayout,
    entries: Vec<(u32, Resource)>,
}

/// What is at a binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Resource {
    /// A range of the program's one buffer.
    Buffer {
        offset: u32,
        size: u32,
    },
    /// The texture, and the sampler, of the `ShaderOp`'s texture of this
    /// index.
    Texture(usize),
    Sampler(usize),
}

/// One effect's buffers and bind groups as last drawn.
struct Drawn {
    program: usize,
    pipeline: wgpu::RenderPipeline,
    uniforms: Option<(wgpu::Buffer, Vec<u8>)>,
    grid: Option<Grid>,
    textures: Vec<Option<wgpu::Texture>>,
    /// How each texture was sampled: an effect that takes over another's
    /// buffers may sample the same pictures another way.
    sampling: Vec<Sampling>,
    bind_groups: Vec<Option<wgpu::BindGroup>>,
}

struct Grid {
    rect: Rect,
    cells: (u32, u32),
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

impl ShaderResources {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        // wgpu clears a new texture to zeros: transparent black.
        let empty = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("ljos shader empty texture"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            format,
            empty,
            samplers: HashMap::new(),
            programs: HashMap::new(),
            draws: HashMap::new(),
            spare: Vec::new(),
        }
    }

    /// Puts the resources on `state`'s painter. Again on the same painter
    /// it changes nothing.
    pub fn install(state: &RenderState) {
        let mut renderer = state.renderer.write();
        if !renderer.callback_resources.contains::<ShaderResources>() {
            let r = ShaderResources::new(&state.device, state.target_format);
            renderer.callback_resources.insert(r);
        }
    }

    /// Programs wgpu has, refused ones too.
    pub fn programs(&self) -> usize {
        self.programs.len()
    }

    /// Keeps the draws of `drawn` (paint addresses) and the programs they
    /// run; the frame before's others become spares.
    fn retain(&mut self, drawn: &HashSet<usize>) {
        self.spare.clear();
        let gone: Vec<usize> = self
            .draws
            .keys()
            .filter(|k| !drawn.contains(k))
            .copied()
            .collect();
        for k in gone {
            if let Some(d) = self.draws.remove(&k) {
                self.spare.push(d);
            }
        }
        let live: HashSet<usize> = self
            .draws
            .values()
            .chain(&self.spare)
            .map(|d| d.program)
            .collect();
        // A program still held elsewhere (by an effect not shown this
        // frame, say) keeps its pipelines too.
        self.programs
            .retain(|k, b| live.contains(k) || Arc::strong_count(&b.program) > 1);
    }

    fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        p: &ShaderWgpuPaint,
    ) {
        let info = egui::PaintCallbackInfo {
            viewport: p.rect,
            clip_rect: p.rect,
            pixels_per_point: screen.pixels_per_point,
            screen_size_px: screen.size_in_pixels,
        };
        // The viewport egui-wgpu sets for `paint`, which `qt_Matrix` maps
        // the item into.
        let v = info.viewport_in_pixels();
        if v.width_px <= 0 || v.height_px <= 0 {
            return;
        }
        let viewport = Viewport {
            left: v.left_px as f32,
            top: v.top_px as f32,
            width: v.width_px as f32,
            height: v.height_px as f32,
        };
        let op = &p.paint.op;
        let program = Arc::as_ptr(&op.program) as usize;
        let built = self.programs.entry(program).or_insert_with(|| Built {
            program: Arc::clone(&op.program),
            layout: build(device, &op.program),
            pipelines: HashMap::new(),
        });
        let Some(layout) = &built.layout else {
            return;
        };
        let pipeline = built
            .pipelines
            .entry((op.blending, op.cull))
            .or_insert_with(|| {
                render_pipeline(
                    device,
                    self.format,
                    layout,
                    &op.program,
                    op.blending,
                    op.cull,
                )
            });
        let Some(pipeline) = pipeline.clone() else {
            return;
        };

        let key = p.key();
        let mut d = match self.draws.remove(&key) {
            Some(d) => d,
            None => match self.spare.iter().position(|d| d.program == program) {
                Some(i) => self.spare.swap_remove(i),
                None => Drawn {
                    program,
                    pipeline: pipeline.clone(),
                    uniforms: None,
                    grid: None,
                    textures: Vec::new(),
                    sampling: Vec::new(),
                    bind_groups: Vec::new(),
                },
            },
        };
        d.pipeline = pipeline;
        let sampling: Vec<Sampling> = (0..op.textures.len())
            .map(|i| match (op.textures.get(i), p.textures.get(i)) {
                (Some(t), Some(Some(_))) => (t.smooth, t.wrap),
                // The empty texture is sampled as GL's painter does.
                _ => (true, [false; 2]),
            })
            .collect();
        let mut rebind =
            d.bind_groups.is_empty() || d.textures != p.textures || d.sampling != sampling;

        let bytes = p.paint.uniforms(viewport);
        if bytes.is_empty() {
            d.uniforms = None;
        } else {
            match &mut d.uniforms {
                Some((buffer, old)) if old.len() == bytes.len() => {
                    if *old != bytes {
                        queue.write_buffer(buffer, 0, &bytes);
                        *old = bytes;
                    }
                }
                slot => {
                    let buffer = buffer_with(
                        device,
                        queue,
                        wgpu::BufferUsages::UNIFORM,
                        &bytes,
                        "ljos shader uniforms",
                    );
                    *slot = Some((buffer, bytes));
                    rebind = true;
                }
            }
        }

        if d.grid
            .as_ref()
            .is_none_or(|g| g.rect != p.paint.rect || g.cells != op.grid)
        {
            let (vertices, indices) = op.grid_for(p.paint.rect);
            let vertex_bytes: Vec<u8> = vertices.iter().flat_map(|f| f.to_le_bytes()).collect();
            let index_bytes: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
            d.grid = Some(Grid {
                rect: p.paint.rect,
                cells: op.grid,
                vertices: buffer_with(
                    device,
                    queue,
                    wgpu::BufferUsages::VERTEX,
                    &vertex_bytes,
                    "ljos shader grid",
                ),
                indices: buffer_with(
                    device,
                    queue,
                    wgpu::BufferUsages::INDEX,
                    &index_bytes,
                    "ljos shader grid indices",
                ),
                count: indices.len() as u32,
            });
        }

        if rebind {
            let views: Vec<wgpu::TextureView> = (0..op.textures.len())
                .map(|i| match p.textures.get(i) {
                    Some(Some(t)) => t.create_view(&wgpu::TextureViewDescriptor::default()),
                    _ => self.empty.clone(),
                })
                .collect();
            let samplers: Vec<wgpu::Sampler> = sampling
                .iter()
                .map(|&how| {
                    self.samplers
                        .entry(how)
                        .or_insert_with(|| sampler(device, how))
                        .clone()
                })
                .collect();
            let buffer = d.uniforms.as_ref().map(|(b, _)| b);
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            d.bind_groups = layout
                .groups
                .iter()
                .map(|g| {
                    let g = g.as_ref()?;
                    let mut entries = Vec::with_capacity(g.entries.len());
                    for &(binding, resource) in &g.entries {
                        let resource = match resource {
                            Resource::Buffer { offset, size } => {
                                wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                    buffer: buffer?,
                                    offset: u64::from(offset),
                                    size: NonZeroU64::new(u64::from(size)),
                                })
                            }
                            Resource::Texture(i) => {
                                wgpu::BindingResource::TextureView(views.get(i)?)
                            }
                            Resource::Sampler(i) => {
                                wgpu::BindingResource::Sampler(samplers.get(i)?)
                            }
                        };
                        entries.push(wgpu::BindGroupEntry { binding, resource });
                    }
                    Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("ljos shader bind group"),
                        layout: &g.layout,
                        entries: &entries,
                    }))
                })
                .collect();
            d.textures = p.textures.clone();
            d.sampling = sampling;
            let refused = now(scope.pop()).flatten();
            let complete = layout
                .groups
                .iter()
                .zip(&d.bind_groups)
                .all(|(l, b)| l.is_none() || b.is_some());
            if let Some(e) = &refused {
                eprintln!("ShaderEffect: wgpu refuses the effect's textures or buffer: {e}");
            }
            if refused.is_some() || !complete {
                // Drawn with a group missing, the pass would fail.
                return;
            }
        }
        self.draws.insert(key, d);
    }
}

/// What is at each group's bindings: the blocks of both stages, each
/// texture and its sampler. A binding two different things claim (a
/// vertex stage sampling another texture than the fragment stage at the
/// same place) is said.
fn bindings(program: &Program) -> Result<Vec<Vec<(u32, Resource)>>, String> {
    let mut groups: Vec<Vec<(u32, Resource)>> = Vec::new();
    let mut put = |group: u32, binding: u32, new: Resource| -> Result<(), String> {
        let g = group as usize;
        if groups.len() <= g {
            groups.resize_with(g + 1, Vec::new);
        }
        let Some((_, old)) = groups[g].iter_mut().find(|(b, _)| *b == binding) else {
            groups[g].push((binding, new));
            return Ok(());
        };
        match (*old, new) {
            // Both stages' blocks: the larger range.
            (Resource::Buffer { offset: a, size: s }, Resource::Buffer { offset: b, size: t })
                if a == b =>
            {
                *old = Resource::Buffer {
                    offset: a,
                    size: s.max(t),
                };
                Ok(())
            }
            // One sampler for two textures samples both as the first asks.
            (Resource::Sampler(_), Resource::Sampler(_)) => Ok(()),
            (a, b) if a == b => Ok(()),
            _ => Err(format!(
                "@group({group}) @binding({binding}) is bound to two different things"
            )),
        }
    };
    for b in program.blocks() {
        put(
            b.group,
            b.binding,
            Resource::Buffer {
                offset: b.offset,
                size: b.size,
            },
        )?;
    }
    let names = program.texture_names();
    for s in program.samplers() {
        let Some(i) = names.iter().position(|n| *n == s.name) else {
            continue;
        };
        put(s.texture.0, s.texture.1, Resource::Texture(i))?;
        // (0, 0) is where a texture read without a sampler has none: the
        // item's block is there.
        if s.sampler != (0, 0) {
            put(s.sampler.0, s.sampler.1, Resource::Sampler(i))?;
        }
    }
    Ok(groups)
}

/// The program's modules and layouts, or `None`, said once, where wgpu
/// refuses them.
fn build(device: &wgpu::Device, program: &Program) -> Option<Layout> {
    let groups = match bindings(program) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("ShaderEffect: the program cannot be drawn with wgpu: {e}");
            return None;
        }
    };
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = |text: &str| {
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ljos shader effect"),
            source: wgpu::ShaderSource::Wgsl(text.into()),
        })
    };
    let vertex = module(&program.vertex.wgsl);
    // A WGSL file is one module with both stages.
    let fragment = if program.fragment.wgsl == program.vertex.wgsl {
        vertex.clone()
    } else {
        module(&program.fragment.wgsl)
    };
    let groups: Vec<Option<Group>> = groups
        .into_iter()
        .map(|entries| {
            if entries.is_empty() {
                return None;
            }
            let layout_entries: Vec<wgpu::BindGroupLayoutEntry> = entries
                .iter()
                .map(|&(binding, resource)| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: match resource {
                        Resource::Buffer { size, .. } => wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: NonZeroU64::new(u64::from(size)),
                        },
                        Resource::Texture(_) => wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        Resource::Sampler(_) => {
                            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)
                        }
                    },
                    count: None,
                })
                .collect();
            Some(Group {
                layout: device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("ljos shader group"),
                    entries: &layout_entries,
                }),
                entries,
            })
        })
        .collect();
    let layouts: Vec<Option<&wgpu::BindGroupLayout>> = groups
        .iter()
        .map(|g| g.as_ref().map(|g| &g.layout))
        .collect();
    let pipeline = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ljos shader effect"),
        bind_group_layouts: &layouts,
        immediate_size: 0,
    });
    if let Some(e) = now(scope.pop()).flatten() {
        eprintln!("ShaderEffect: wgpu refuses the program's modules: {e}");
        return None;
    }
    Some(Layout {
        groups,
        pipeline,
        vertex,
        fragment,
    })
}

/// Position (x, y, z, w) and texture coordinate, as Qt's `qt_Vertex` and
/// `qt_MultiTexCoord0` are bound.
const VERTEX: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2];

fn render_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &Layout,
    program: &Program,
    blending: bool,
    cull: Cull,
) -> Option<wgpu::RenderPipeline> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ljos shader effect"),
        layout: Some(&layout.pipeline),
        vertex: wgpu::VertexState {
            module: &layout.vertex,
            entry_point: Some(&program.vertex.entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: 6 * 4,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &VERTEX,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            // As GL's painter: counter-clockwise is the front, and the
            // grid's triangles are clockwise on the screen.
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: match cull {
                Cull::None => None,
                Cull::Back => Some(wgpu::Face::Back),
                Cull::Front => Some(wgpu::Face::Front),
            },
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        // egui-wgpu's pass, which this draws in, has one sample.
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &layout.fragment,
            entry_point: Some(&program.fragment.entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: blending.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    if let Some(e) = now(scope.pop()).flatten() {
        eprintln!(
            "ShaderEffect: wgpu refuses the program's pipeline \
             (blending {blending}, culling {cull:?}): {e}"
        );
        return None;
    }
    Some(pipeline)
}

fn sampler(device: &wgpu::Device, (smooth, wrap): Sampling) -> wgpu::Sampler {
    let filter = if smooth {
        wgpu::FilterMode::Linear
    } else {
        wgpu::FilterMode::Nearest
    };
    let address = |repeat: bool| {
        if repeat {
            wgpu::AddressMode::Repeat
        } else {
            wgpu::AddressMode::ClampToEdge
        }
    };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("ljos shader sampler"),
        address_mode_u: address(wrap[0]),
        address_mode_v: address(wrap[1]),
        mag_filter: filter,
        min_filter: filter,
        ..wgpu::SamplerDescriptor::default()
    })
}

fn buffer_with(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    usage: wgpu::BufferUsages,
    bytes: &[u8],
    label: &str,
) -> wgpu::Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.len() as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&buffer, 0, bytes);
    buffer
}

/// The value of `f` if it is ready at once, as a native device's error
/// scope is; `None` otherwise (the web's), where errors go unsaid.
fn now<F: Future>(f: F) -> Option<F::Output> {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => Some(v),
        Poll::Pending => None,
    }
}
