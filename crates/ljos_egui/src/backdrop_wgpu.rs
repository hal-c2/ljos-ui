//! Backdrop materials (glass) on egui-wgpu's device.
//!
//! Sources: docs/ARCHITECTURE.md §7.1.1; the shaders and their uniforms in
//! `ljos_render::backdrop` (crates/ljos_render/src/shaders/); the public
//! APIs of egui-wgpu 0.37 (`Renderer::update_buffers`, `Renderer::render`,
//! `CallbackTrait`) and wgpu 30, read for their signatures and for what
//! `render` expects of `update_buffers`. No other glass or blur painter was
//! read.
//!
//! A material reads what was drawn beneath it earlier in the same frame,
//! so the frame cannot be one egui pass into the window: egui-wgpu's window
//! painter keeps its surface to itself, can only render to it, and runs
//! every callback inside its one pass, where nothing can be copied.
//!
//! DECISION: a frame with backdrops is drawn in segments into a canvas of
//! the window's size that this module owns. Each segment is the primitives
//! up to the next backdrop: egui's buffers are filled for that segment
//! alone and it is drawn into the canvas; then the pixels the backdrop
//! reads are copied out of the canvas, blurred, and the glass is drawn over
//! the canvas; then the work is submitted, before the next segment's
//! buffers are written (egui writes them from offset zero through the
//! queue, and `render` walks them from the start, so two segments cannot
//! share a submission). After the last backdrop, [`draw_backdrops`] hands
//! back what egui-wgpu then draws into the window as usual: a full-window
//! copy of the canvas and the primitives after the last backdrop. A frame
//! without a backdrop is not touched: one scan for callbacks, and a counter
//! read when nothing is held. The other way, rendering into the window's
//! texture and copying from it, needs a surface that can be copied from,
//! which egui-wgpu does not configure.
//!
//! Colour: every pass blends in gamma space, premultiplied, as egui does.
//! The canvas has the window's format. Where that format is an `*Srgb`
//! one, the blur and the glass read and write views of the same textures
//! without the suffix, so the hardware neither decodes nor encodes, and
//! egui (which then writes linear values into the sRGB view) and the copy
//! to the window (which reads the sRGB view and writes the sRGB window)
//! cancel out. egui-wgpu prefers non-sRGB formats, so normally all views
//! are the one format.

use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use egui::epaint::{ClippedPrimitive, Primitive};
use egui_wgpu::{CallbackResources, CallbackTrait, RenderState, ScreenDescriptor, wgpu};
use ljos_render::b0::{BackdropPaint, BlendPaint};
use ljos_render::kurbo::{Affine, Rect};
use ljos_render::{
    BLEND_UNIFORMS_SIZE, BLEND_WGSL, BLUR_PASS_SIZE, BLUR_WGSL, BackdropOp, GLASS_WGSL,
    GlassUniforms, NodeId, QUAD_SIZE, blend_uniforms, blur_pass_uniforms, quad_uniforms,
};

/// How many painters hold a canvas or a backdrop's textures. While none
/// does, a frame without backdrops does not lock the renderer to free
/// them.
static HOLDING: AtomicUsize = AtomicUsize::new(0);

/// The copy of the canvas into the window: a triangle over the target and
/// one texel read per pixel, so nothing is filtered or blended.
const BLIT_WGSL: &str = r"
@group(0) @binding(0) var canvas: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let last = vec2<i32>(textureDimensions(canvas)) - vec2<i32>(1);
    return textureLoad(canvas, clamp(vec2<i32>(p.xy), vec2<i32>(0), last), 0);
}
";

/// If `primitive` is a backdrop material's callback, its paint.
fn backdrop_of(primitive: &ClippedPrimitive) -> Option<Arc<BackdropPaint>> {
    match &primitive.primitive {
        Primitive::Callback(cb) if cb.callback.is::<BackdropPaint>() => {
            Arc::clone(&cb.callback).downcast::<BackdropPaint>().ok()
        }
        _ => None,
    }
}

/// If `primitive` begins or ends a blend group, its paint.
fn blend_of(primitive: &ClippedPrimitive) -> Option<Arc<BlendPaint>> {
    match &primitive.primitive {
        Primitive::Callback(cb) if cb.callback.is::<BlendPaint>() => {
            Arc::clone(&cb.callback).downcast::<BlendPaint>().ok()
        }
        _ => None,
    }
}

/// Whether `primitive` is drawn here rather than by egui-wgpu.
fn ours(primitive: &ClippedPrimitive) -> bool {
    match &primitive.primitive {
        Primitive::Callback(cb) => {
            cb.callback.is::<BackdropPaint>() || cb.callback.is::<BlendPaint>()
        }
        Primitive::Mesh(_) => false,
    }
}

/// What a segment is drawn into: the canvas, or a blend group's layer.
struct Target {
    canvas: Canvas,
    /// The group it holds, `None` for the canvas.
    group: Option<Arc<BlendPaint>>,
    /// How many beginnings of the group it stands for: a host that draws
    /// a frame in parts hands over one beginning and one end per part,
    /// one after another.
    open: usize,
    /// Whether it has been cleared this frame.
    cleared: bool,
}

/// Draws the part of `primitives` up to and with the last backdrop
/// material or blend group into a canvas of `size_px`, and returns what
/// egui-wgpu draws into the window in its stead: the canvas, then the
/// rest. `None` when there is neither: the frame is drawn as it is.
///
/// A blend group (`BlendPaint`) is drawn into a layer of the window's
/// size cleared to transparent; at its end the part of what lies beneath
/// that it covers is copied out and the two are composited back, in the
/// group's mode, by [`ljos_render::BLEND_WGSL`].
///
/// `clear` is what egui-wgpu would clear the window to, and the canvas is
/// cleared to it. The caller has uploaded the frame's textures, and draws
/// the returned primitives with the same `pixels_per_point`.
pub fn draw_backdrops(
    state: &RenderState,
    size_px: [u32; 2],
    pixels_per_point: f32,
    clear: [f32; 4],
    primitives: &[ClippedPrimitive],
) -> Option<Vec<ClippedPrimitive>> {
    let last = primitives.iter().rposition(ours);
    let Some(last) = last else {
        if HOLDING.load(Ordering::Relaxed) > 0 {
            let mut renderer = state.renderer.write();
            if let Some(r) = renderer.callback_resources.get_mut::<BackdropResources>() {
                r.release();
            }
        }
        return None;
    };
    if size_px[0] == 0 || size_px[1] == 0 {
        // Nothing can be seen; the callbacks are left out so that egui does
        // not warn of callbacks it does not know.
        return Some(primitives.iter().filter(|p| !ours(p)).cloned().collect());
    }
    let device = &state.device;
    let queue = &state.queue;
    let screen = ScreenDescriptor {
        size_in_pixels: size_px,
        pixels_per_point,
    };
    let mut guard = state.renderer.write();
    let renderer: &mut egui_wgpu::Renderer = &mut guard;
    if !renderer.callback_resources.contains::<BackdropResources>() {
        renderer
            .callback_resources
            .insert(BackdropResources::new(device, state.target_format));
    }
    let canvas = {
        let r = renderer
            .callback_resources
            .get_mut::<BackdropResources>()
            .expect("installed above");
        r.canvas(device, size_px).clone()
    };
    let clear = wgpu::Color {
        r: f64::from(clear[0]),
        g: f64::from(clear[1]),
        b: f64::from(clear[2]),
        a: f64::from(clear[3]),
    };
    let mut targets = vec![Target {
        canvas,
        group: None,
        open: 1,
        cleared: false,
    }];
    let mut drawn = Vec::new();
    let mut deepest = 0;
    let mut start = 0;
    for (i, primitive) in primitives.iter().enumerate().take(last + 1) {
        let backdrop = backdrop_of(primitive);
        let blend = blend_of(primitive);
        if backdrop.is_none() && blend.is_none() {
            continue;
        }
        // Another beginning of the group just begun: the same layer.
        if let Some(b) = &blend
            && !b.end
            && let Some(top) = targets.last_mut()
            && top.group.as_ref().is_some_and(|g| Arc::ptr_eq(g, b))
            && i == start
        {
            top.open += 1;
            start = i + 1;
            continue;
        }
        let segment = &primitives[start..i];
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ljos backdrop segment"),
        });
        let prepared = if segment.is_empty() {
            Vec::new()
        } else {
            renderer.update_buffers(device, queue, &mut encoder, segment, &screen)
        };
        let top = targets.last_mut().expect("the canvas stays");
        // A target is cleared the first time it is drawn into, even when
        // that draws nothing.
        if !top.cleared || !segment.is_empty() {
            let load = match (top.cleared, &top.group) {
                (true, _) => wgpu::LoadOp::Load,
                (false, None) => wgpu::LoadOp::Clear(clear),
                (false, Some(_)) => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            };
            top.cleared = true;
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ljos backdrop segment"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &top.canvas.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut pass = pass.forget_lifetime();
            renderer.render(&mut pass, segment, &screen);
        }
        let r = renderer
            .callback_resources
            .get_mut::<BackdropResources>()
            .expect("installed above");
        if let Some(paint) = backdrop {
            let top = targets.last().expect("the canvas stays");
            r.draw(
                device,
                queue,
                &mut encoder,
                &top.canvas,
                targets.len() - 1,
                &paint,
                primitive.clip_rect,
                pixels_per_point,
            );
            drawn.push(paint.node);
        } else if let Some(paint) = blend {
            if paint.end {
                // An end is an `Arc` of its own, not its beginning's: it
                // closes the last group begun.
                if targets.len() > 1 {
                    let depth = targets.len() - 1;
                    let [under, layer] = &targets[depth - 1..] else {
                        unreachable!("two targets at least")
                    };
                    r.composite(
                        device,
                        queue,
                        &mut encoder,
                        &under.canvas,
                        &layer.canvas,
                        depth,
                        &paint,
                        primitive.clip_rect,
                        pixels_per_point,
                    );
                    let top = targets.last_mut().expect("checked");
                    top.open -= 1;
                    if top.open == 0 {
                        targets.pop();
                    }
                }
                // An end of no group begun (B0 makes none) composites
                // nothing: what was drawn stays as drawn.
            } else {
                let depth = targets.len();
                deepest = deepest.max(depth);
                let layer = r.layer(device, size_px, depth).clone();
                targets.push(Target {
                    canvas: layer,
                    group: Some(paint),
                    open: 1,
                    cleared: false,
                });
            }
        }
        queue.submit(prepared.into_iter().chain([encoder.finish()]));
        start = i + 1;
    }
    // A group begun and never ended (B0 makes none) is left in its layer.
    if let Some(r) = renderer.callback_resources.get_mut::<BackdropResources>() {
        r.nodes.retain(|node, _| drawn.contains(node));
        // Each layer is the window's size: those deeper than this frame's
        // groups go, rather than wait for a frame with no group at all.
        r.layers.truncate(deepest);
        if deepest == 0 {
            r.beneath = None;
        }
    }
    drop(guard);

    let screen_rect = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(
            size_px[0] as f32 / pixels_per_point,
            size_px[1] as f32 / pixels_per_point,
        ),
    );
    let mut out = Vec::with_capacity(primitives.len() - start + 1);
    out.push(ClippedPrimitive {
        clip_rect: screen_rect,
        primitive: Primitive::Callback(egui_wgpu::Callback::new_paint_callback(
            screen_rect,
            CanvasBlit,
        )),
    });
    out.extend_from_slice(&primitives[start..]);
    Some(out)
}

/// Pipelines for the window's format, the canvas and each backdrop's
/// textures, kept in egui-wgpu's callback resources.
struct BackdropResources {
    /// The window's format: the canvas's, and the copy's target.
    format: wgpu::TextureFormat,
    /// `format` without an sRGB suffix: what the blur and glass passes
    /// read and write.
    gamma: wgpu::TextureFormat,
    sampler: wgpu::Sampler,
    blur_layout: wgpu::BindGroupLayout,
    glass_layout: wgpu::BindGroupLayout,
    blit_layout: wgpu::BindGroupLayout,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    blit: wgpu::RenderPipeline,
    blend_layout: wgpu::BindGroupLayout,
    /// Replaces its target: the composite is the whole result.
    composite: wgpu::RenderPipeline,
    blend_uniforms: wgpu::Buffer,
    canvas: Option<Canvas>,
    /// The blend groups' layers, by how deep the group is (1 is a group
    /// in no other), each with what [`Self::composite`] binds for it.
    layers: Vec<(Canvas, Option<wgpu::BindGroup>)>,
    /// What lies beneath the group being composited, copied out of the
    /// target the composite draws into.
    beneath: Option<Canvas>,
    nodes: HashMap<NodeId, Node>,
    /// Counted in [`HOLDING`].
    holding: bool,
}

impl std::fmt::Debug for BackdropResources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackdropResources")
            .field("format", &self.format)
            .field("canvas", &self.canvas.as_ref().map(|c| c.size))
            .field("nodes", &self.nodes.len())
            .finish_non_exhaustive()
    }
}

impl Drop for BackdropResources {
    fn drop(&mut self) {
        self.set_holding(false);
    }
}

/// The frame as drawn so far, of the window's size.
#[derive(Clone)]
struct Canvas {
    size: [u32; 2],
    texture: wgpu::Texture,
    /// In the window's format: egui's passes, and the copy's source.
    view: wgpu::TextureView,
    /// In the gamma format: the glass pass.
    gamma_view: wgpu::TextureView,
    blit: wgpu::BindGroup,
}

/// One backdrop's textures: the capture, which the last doubling turns
/// into the blurred picture, and the smaller levels between. A material
/// that shows some of the sharp picture keeps the capture as it is and
/// has the last doubling draw into a level of its own, after the others.
/// A frost with a wider gaussian (`Material::blur_tail`) blurs the capture
/// a second time, first, through the same halvings into a last level.
struct Node {
    /// The capture's size, device pixels.
    size: [u32; 2],
    /// Whether the capture is kept sharp beside the blurred picture.
    sharp: bool,
    levels: Vec<Level>,
    passes: Vec<BlurPass>,
    /// The wider gaussian's passes, run before [`Self::passes`].
    tail_passes: Vec<BlurPass>,
    glass_uniforms: wgpu::Buffer,
    quad_uniforms: wgpu::Buffer,
    glass_bind: wgpu::BindGroup,
    /// What the picture in level 0 was made from.
    blurred: Option<Blurred>,
    /// What the uniforms were last written for.
    written: Option<Written>,
}

struct Level {
    texture: wgpu::Texture,
    /// In the gamma format.
    view: wgpu::TextureView,
    size: [u32; 2],
}

struct BlurPass {
    down: bool,
    target: usize,
    uniforms: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

/// The inputs of a blurred picture: while they are the same, so is the
/// picture (`BackdropPaint::beneath` stands for what was drawn there).
struct Blurred {
    op: Arc<BackdropOp>,
    /// Which canvas it was captured from: the screen's (0) or a blend
    /// group's layer.
    depth: usize,
    to_screen: Affine,
    ppp: f32,
    beneath: u64,
    captured: Rect,
}

impl Blurred {
    fn same(&self, paint: &BackdropPaint, captured: Rect, depth: usize) -> bool {
        // `beneath` stands only for what was drawn on the screen before the
        // node. A group's layer holds the group's own drawing, which another
        // group as deep holds differently under the same `beneath`, so a
        // capture from a layer is never reused.
        depth == 0
            && (Arc::ptr_eq(&self.op, &paint.op) || *self.op == *paint.op)
            && self.depth == depth
            && self.to_screen == paint.to_screen
            && self.ppp == paint.ppp
            && self.beneath == paint.beneath
            && self.captured == captured
    }
}

struct Written {
    paint: Arc<BackdropPaint>,
    captured: Rect,
    canvas: [u32; 2],
}

impl BackdropResources {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let gamma = format.remove_srgb_suffix();
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ljos backdrop"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = |binding, size: usize| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(size as u64),
            },
            count: None,
        };
        let texture = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let blur_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ljos backdrop blur"),
            entries: &[
                uniform(0, BLUR_PASS_SIZE),
                texture(1, true),
                sampler_entry(2),
            ],
        });
        let glass_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ljos backdrop glass"),
            entries: &[
                uniform(0, GlassUniforms::SIZE),
                texture(1, true),
                sampler_entry(2),
                uniform(3, QUAD_SIZE),
                texture(4, true),
                texture(5, true),
            ],
        });
        let blit_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ljos backdrop canvas"),
            entries: &[texture(0, false)],
        });
        let module = |label, source: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let blur_module = module("ljos backdrop blur", BLUR_WGSL);
        let glass_module = module("ljos backdrop glass", GLASS_WGSL);
        let blit_module = module("ljos backdrop canvas", BLIT_WGSL);
        let blend_module = module("ljos blend", BLEND_WGSL);
        let blend_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ljos blend"),
            entries: &[
                uniform(0, BLEND_UNIFORMS_SIZE),
                texture(1, false),
                texture(2, false),
            ],
        });
        let pipeline = |label,
                        layout: &wgpu::BindGroupLayout,
                        module: &wgpu::ShaderModule,
                        fragment: &'static str,
                        format: wgpu::TextureFormat,
                        blend: Option<wgpu::BlendState>| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // The blur passes replace their target; the glass is premultiplied
        // source-over, as the shader says; the copy replaces the window.
        let down = pipeline(
            "ljos backdrop down",
            &blur_layout,
            &blur_module,
            "fs_down",
            gamma,
            None,
        );
        let up = pipeline(
            "ljos backdrop up",
            &blur_layout,
            &blur_module,
            "fs_up",
            gamma,
            None,
        );
        let glass = pipeline(
            "ljos backdrop glass",
            &glass_layout,
            &glass_module,
            "fs_main",
            gamma,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let blit = pipeline(
            "ljos backdrop canvas",
            &blit_layout,
            &blit_module,
            "fs_main",
            format,
            None,
        );
        let composite = pipeline(
            "ljos blend",
            &blend_layout,
            &blend_module,
            "fs_main",
            gamma,
            None,
        );
        let blend_uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ljos blend"),
            size: BLEND_UNIFORMS_SIZE as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            format,
            gamma,
            sampler,
            blur_layout,
            glass_layout,
            blit_layout,
            down,
            up,
            glass,
            blit,
            blend_layout,
            composite,
            blend_uniforms,
            canvas: None,
            layers: Vec::new(),
            beneath: None,
            nodes: HashMap::new(),
            holding: false,
        }
    }

    fn set_holding(&mut self, holding: bool) {
        if holding != self.holding {
            if holding {
                HOLDING.fetch_add(1, Ordering::Relaxed);
            } else {
                HOLDING.fetch_sub(1, Ordering::Relaxed);
            }
            self.holding = holding;
        }
    }

    /// Lets go of the canvas and every backdrop's textures; the pipelines
    /// stay for the next backdrop.
    fn release(&mut self) {
        self.canvas = None;
        self.layers.clear();
        self.beneath = None;
        self.nodes.clear();
        self.set_holding(false);
    }

    /// The canvas, of `size`.
    fn canvas(&mut self, device: &wgpu::Device, size: [u32; 2]) -> &Canvas {
        if self.canvas.as_ref().is_none_or(|c| c.size != size) {
            self.canvas = Some(self.new_canvas(device, size, "ljos backdrop canvas"));
        }
        self.set_holding(true);
        self.canvas.as_ref().expect("made above")
    }

    /// The layer of a blend group `depth` deep, of `size`.
    fn layer(&mut self, device: &wgpu::Device, size: [u32; 2], depth: usize) -> &Canvas {
        let at = depth - 1;
        while self.layers.len() <= at {
            let layer = self.new_canvas(device, size, "ljos blend layer");
            self.layers.push((layer, None));
        }
        if self.layers[at].0.size != size {
            self.layers[at] = (self.new_canvas(device, size, "ljos blend layer"), None);
        }
        &self.layers[at].0
    }

    /// A texture of `size` in the window's format that egui draws into and
    /// that is copied from and to.
    fn new_canvas(&self, device: &wgpu::Device, size: [u32; 2], label: &str) -> Canvas {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[self.gamma],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let gamma_view = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.gamma),
            ..Default::default()
        });
        let blit = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.blit_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        Canvas {
            size,
            texture,
            view,
            gamma_view,
            blit,
        }
    }

    /// Composites `layer`, the group of `paint` `depth` deep, over `under`
    /// in the group's mode, within the group's bounds and `clip` (points).
    #[allow(clippy::too_many_arguments)]
    fn composite(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        under: &Canvas,
        layer: &Canvas,
        depth: usize,
        paint: &BlendPaint,
        clip: egui::Rect,
        pixels_per_point: f32,
    ) {
        let [x, y, w, h] = scissor(clip.intersect(paint.rect), pixels_per_point, under.size);
        if w == 0 || h == 0 {
            return;
        }
        if self.beneath.as_ref().is_none_or(|b| b.size != under.size) {
            self.beneath = Some(self.new_canvas(device, under.size, "ljos blend beneath"));
            for (_, bind) in &mut self.layers {
                *bind = None;
            }
        }
        let beneath = self.beneath.as_ref().expect("made above");
        let at = depth - 1;
        let bind = self.layers[at].1.get_or_insert_with(|| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ljos blend"),
                layout: &self.blend_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.blend_uniforms.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&layer.gamma_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&beneath.gamma_view),
                    },
                ],
            })
        });
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &under.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &beneath.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            extent([w, h]),
        );
        // One composite per submission, so the one buffer serves all.
        queue.write_buffer(&self.blend_uniforms, 0, &blend_uniforms(paint.mode, [x, y]));
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ljos blend"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &under.gamma_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_scissor_rect(x, y, w, h);
        rp.set_pipeline(&self.composite);
        rp.set_bind_group(0, &*bind, &[]);
        rp.draw(0..3, 0..1);
    }

    /// Captures, blurs (unless the last picture still holds) and draws the
    /// glass of `paint` over `canvas`, clipped to `clip` (points).
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        canvas: &Canvas,
        depth: usize,
        paint: &Arc<BackdropPaint>,
        clip: egui::Rect,
        pixels_per_point: f32,
    ) {
        let [w, h] = canvas.size;
        let target = Rect::new(0.0, 0.0, f64::from(w), f64::from(h));
        let captured = paint.sample_px().intersect(target);
        let size = [captured.width() as u32, captured.height() as u32];
        let scissor = scissor(clip, pixels_per_point, canvas.size);
        if size[0] == 0 || size[1] == 0 || scissor[2] == 0 || scissor[3] == 0 {
            // Off the window, or clipped away: it reads and shows nothing.
            return;
        }
        let plan = paint.blur_plan();
        let tail = paint.tail_plan();
        let tail_levels = tail.map_or(0, |t| t.levels);
        // Only a material that shows the sharp picture pays for a second
        // full-size texture.
        let sharp = plan.levels > 0 && paint.op.material.clarity > 0.0;
        let rebuild = self.nodes.get(&paint.node).is_none_or(|n| {
            n.size != size
                || n.passes.len() != 2 * plan.levels as usize
                || n.tail_passes.len() != 2 * tail_levels as usize
                || n.sharp != sharp
        });
        if rebuild {
            let node = self.node(device, size, plan.levels, tail_levels, sharp);
            self.nodes.insert(paint.node, node);
        }
        let Self {
            nodes,
            down,
            up,
            glass,
            ..
        } = self;
        let node = nodes.get_mut(&paint.node).expect("made above");

        if !node
            .blurred
            .as_ref()
            .is_some_and(|b| b.same(paint, captured, depth))
        {
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &canvas.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: captured.x0 as u32,
                        y: captured.y0 as u32,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &node.levels[0].texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                extent(size),
            );
            // The wider gaussian first: the other may draw over the capture.
            let tail_offset = tail.map_or(0.0, |t| t.offset);
            let passes = (node.tail_passes.iter().map(|p| (p, tail_offset)))
                .chain(node.passes.iter().map(|p| (p, plan.offset)));
            for (pass, offset) in passes {
                let target = &node.levels[pass.target];
                let uniforms = blur_pass_uniforms(target.size[0], target.size[1], offset);
                queue.write_buffer(&pass.uniforms, 0, &f32_bytes(&uniforms));
                let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ljos backdrop blur"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target.view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                rp.set_pipeline(if pass.down { &*down } else { &*up });
                rp.set_bind_group(0, &pass.bind, &[]);
                rp.draw(0..3, 0..1);
            }
            node.blurred = Some(Blurred {
                op: Arc::clone(&paint.op),
                depth,
                to_screen: paint.to_screen,
                ppp: paint.ppp,
                beneath: paint.beneath,
                captured,
            });
        }

        let current = node.written.as_ref().is_some_and(|wr| {
            (Arc::ptr_eq(&wr.paint, paint) || *wr.paint == **paint)
                && wr.captured == captured
                && wr.canvas == canvas.size
        });
        if !current {
            let bytes = paint.uniforms(captured);
            debug_assert_eq!(bytes.len(), GlassUniforms::SIZE);
            let n = bytes.len().min(GlassUniforms::SIZE);
            queue.write_buffer(&node.glass_uniforms, 0, &bytes[..n]);
            let quad = quad_uniforms(paint.paint_px(), (w, h));
            queue.write_buffer(&node.quad_uniforms, 0, &f32_bytes(&quad));
            node.written = Some(Written {
                paint: Arc::clone(paint),
                captured,
                canvas: canvas.size,
            });
        }

        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ljos backdrop glass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &canvas.gamma_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_scissor_rect(scissor[0], scissor[1], scissor[2], scissor[3]);
        rp.set_pipeline(glass);
        rp.set_bind_group(0, &node.glass_bind, &[]);
        rp.draw(0..6, 0..1);
    }

    /// A backdrop's textures for a capture of `size` blurred over
    /// `levels` halvings, keeping the capture `sharp`, and over
    /// `tail_levels` into a picture of its own when that is above 0.
    fn node(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        levels: u32,
        tail_levels: u32,
        sharp: bool,
    ) -> Node {
        let mut sizes = vec![size];
        for _ in 0..levels.max(tail_levels) {
            let [w, h] = sizes[sizes.len() - 1];
            sizes.push([w.div_ceil(2).max(1), h.div_ceil(2).max(1)]);
        }
        // The blurred picture's own level, when the capture stays sharp.
        let frosted = if sharp {
            sizes.push(size);
            sizes.len() - 1
        } else {
            0
        };
        let wide = if tail_levels > 0 {
            sizes.push(size);
            sizes.len() - 1
        } else {
            frosted
        };
        let levels_tex: Vec<Level> = sizes
            .iter()
            .enumerate()
            .map(|(i, &size)| {
                // Level 0 is copied into from the canvas, so it has the
                // canvas's format; the others need only the gamma one.
                let (format, usage) = if i == 0 {
                    (
                        self.format,
                        wgpu::TextureUsages::COPY_DST
                            | wgpu::TextureUsages::TEXTURE_BINDING
                            | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    )
                } else {
                    (
                        self.gamma,
                        wgpu::TextureUsages::TEXTURE_BINDING
                            | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    )
                };
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("ljos backdrop level"),
                    size: extent(size),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[self.gamma],
                });
                let view = texture.create_view(&wgpu::TextureViewDescriptor {
                    format: Some(self.gamma),
                    ..Default::default()
                });
                Level {
                    texture,
                    view,
                    size,
                }
            })
            .collect();
        let uniform_buffer = |label, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        // Down into each halving, then up again, the last doubling into
        // `into`.
        let pass = |(down, source, target): (bool, usize, usize)| {
            let uniforms = uniform_buffer("ljos backdrop blur", BLUR_PASS_SIZE);
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ljos backdrop blur"),
                layout: &self.blur_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniforms.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&levels_tex[source].view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            BlurPass {
                down,
                target,
                uniforms,
                bind,
            }
        };
        let chain = |levels: u32, into: usize| -> Vec<BlurPass> {
            let n = levels as usize;
            (0..n)
                .map(|i| (true, i, i + 1))
                .chain((1..=n).rev().map(|i| (false, i, i - 1)))
                .map(|(down, source, target)| {
                    (down, source, if target == 0 { into } else { target })
                })
                .map(pass)
                .collect()
        };
        let passes = chain(levels, frosted);
        let tail_passes = chain(tail_levels, wide);
        let glass_uniforms = uniform_buffer("ljos backdrop glass", GlassUniforms::SIZE);
        let quad_uniforms = uniform_buffer("ljos backdrop quad", QUAD_SIZE);
        let glass_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ljos backdrop glass"),
            layout: &self.glass_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: glass_uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&levels_tex[frosted].view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: quad_uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&levels_tex[0].view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&levels_tex[wide].view),
                },
            ],
        });
        Node {
            size,
            sharp,
            levels: levels_tex,
            passes,
            tail_passes,
            glass_uniforms,
            quad_uniforms,
            glass_bind,
            blurred: None,
            written: None,
        }
    }
}

/// The canvas, copied over the whole window in egui's pass: the first
/// primitive [`draw_backdrops`] hands back.
struct CanvasBlit;

impl CallbackTrait for CanvasBlit {
    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(r) = resources.get::<BackdropResources>() else {
            return;
        };
        let Some(canvas) = &r.canvas else {
            return;
        };
        let [w, h] = info.screen_size_px;
        pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
        pass.set_pipeline(&r.blit);
        pass.set_bind_group(0, &canvas.blit, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

fn f32_bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|f| f.to_le_bytes()).collect()
}

/// `clip` (points) as egui-wgpu cuts a primitive: x, y, width, height in
/// device pixels, rounded, inside the target.
fn scissor(clip: egui::Rect, pixels_per_point: f32, [w, h]: [u32; 2]) -> [u32; 4] {
    let px = |v: f32, max: u32| ((v * pixels_per_point).round().max(0.0) as u32).min(max);
    let x0 = px(clip.min.x, w);
    let y0 = px(clip.min.y, h);
    let x1 = px(clip.max.x, w).max(x0);
    let y1 = px(clip.max.y, h).max(y0);
    [x0, y0, x1 - x0, y1 - y0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scissor_rounds_and_stays_inside() {
        let clip = egui::Rect::from_min_max(egui::pos2(-3.0, 1.26), egui::pos2(500.0, 10.0));
        assert_eq!(scissor(clip, 2.0, [800, 600]), [0, 3, 800, 17]);
        let gone = egui::Rect::from_min_max(egui::pos2(900.0, 0.0), egui::pos2(950.0, 5.0));
        assert_eq!(scissor(gone, 1.0, [800, 600])[2], 0);
    }

    #[test]
    fn the_copy_shader_validates() {
        // naga is wgpu's own; the shader is checked the way the device
        // would check it, with no device.
        let module = wgpu::naga::front::wgsl::parse_str(BLIT_WGSL).expect("parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("validates");
    }
}
