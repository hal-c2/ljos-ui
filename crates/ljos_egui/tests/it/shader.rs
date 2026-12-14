//! A shader effect's program drawn on egui-wgpu's device, in egui's own
//! pass, over what egui drew under it: a WGSL file with its own group, a
//! Qt GLSL pair, a texture, culling, and a program wgpu refuses; and a
//! frame's primitives as `paint_shaders` turns them into draws.

use std::ops::Deref;
use std::sync::{Arc, MutexGuard};

use egui::epaint::{ClippedPrimitive, Primitive};
use egui_kittest::Harness;
use egui_kittest::wgpu::{WgpuTestRenderer, create_render_state, default_wgpu_setup};
use egui_wgpu::wgpu;
use ljos_egui::shader_wgpu::{ShaderResources, ShaderWgpuPaint, paint_shaders};
use ljos_render::b0::ShaderPaint;
use ljos_render::kurbo::{Affine, Rect};
use ljos_render::{Cull, ShaderOp, ShaderTexture};
use ljos_shader::{Compiled, Error, Program, Stage, write_member};

const RED: [u8; 4] = [200, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const SIZE: egui::Vec2 = egui::vec2(160.0, 120.0);

/// Where the effect is, in points: 80 × 60 at (40, 30).
fn effect_rect() -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(40.0, 30.0), egui::vec2(80.0, 60.0))
}

/// A WGSL file with a vertex stage of its own and a block in group 1.
const TINT: &str = "struct Params { tint: vec4f }
@group(1) @binding(0) var<uniform> params: Params;

@vertex fn vertex(@location(0) at: vec4f, @location(1) uv: vec2f) -> @builtin(position) vec4f {
    return ljos.matrix * at;
}

@fragment fn fragment() -> @location(0) vec4f {
    return params.tint * ljos.opacity;
}
";

/// Half-transparent green, premultiplied, in Qt's GLSL.
const HALF_GREEN: &str = "#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
};
void main() {
    fragColor = vec4(0.0, 0.5, 0.0, 0.5) * qt_Opacity;
}
";

/// egui's renderer for a test, held for the whole test (see
/// `scene3d.rs`: tests take turns on the GPU).
struct Gpu {
    state: egui_wgpu::RenderState,
    _turn: MutexGuard<'static, ()>,
}

impl Deref for Gpu {
    type Target = egui_wgpu::RenderState;
    fn deref(&self) -> &egui_wgpu::RenderState {
        &self.state
    }
}

fn render_state() -> Option<Gpu> {
    let turn = crate::common::gpu_turn();
    let state = std::panic::catch_unwind(|| {
        create_render_state(
            default_wgpu_setup(),
            egui_wgpu::RendererOptions::PREDICTABLE,
        )
    });
    match state {
        Ok(state) => {
            ShaderResources::install(&state);
            Some(Gpu { state, _turn: turn })
        }
        Err(_) => {
            eprintln!("SKIPPED: no wgpu adapter for egui's test renderer");
            None
        }
    }
}

fn wgsl_program(source: &str) -> Arc<Program> {
    let vertex = match ljos_shader::compile_wgsl(source, Stage::Vertex) {
        Ok(v) => Arc::new(v),
        Err(Error::NoVertex) => ljos_shader::default_vertex(),
        Err(e) => panic!("the vertex stage compiles: {e}"),
    };
    let fragment = Arc::new(ljos_shader::compile_wgsl(source, Stage::Fragment).unwrap());
    Arc::new(Program::new(vertex, fragment).unwrap())
}

fn glsl_program(fragment: &str) -> Arc<Program> {
    let fragment = Arc::new(ljos_shader::compile(fragment, Stage::Fragment).unwrap());
    Arc::new(Program::new(ljos_shader::default_vertex(), fragment).unwrap())
}

fn op(program: Arc<Program>, textures: Vec<ShaderTexture>, cull: Cull) -> ShaderOp {
    ShaderOp {
        uniforms: vec![0; program.size as usize],
        program,
        textures,
        grid: (1, 1),
        blending: true,
        cull,
    }
}

/// The paint B0 makes for an item at [`effect_rect`].
fn paint(op: ShaderOp) -> Arc<ShaderPaint> {
    let rect = effect_rect();
    Arc::new(ShaderPaint {
        op: Arc::new(op),
        rect: Rect::new(0.0, 0.0, f64::from(rect.width()), f64::from(rect.height())),
        to_screen: Affine::translate((f64::from(rect.min.x), f64::from(rect.min.y))),
        opacity: 1.0,
        ppp: 1.0,
        textures: Vec::new(),
    })
}

/// Paints red over the whole screen and then the effect, and gives back
/// the picture.
fn draw(
    state: &egui_wgpu::RenderState,
    paint: Arc<ShaderPaint>,
    textures: Vec<Option<wgpu::Texture>>,
) -> Picture {
    let mut h = Harness::builder()
        .with_size(SIZE)
        .renderer(WgpuTestRenderer::from_render_state(state.clone()))
        .build_ui(move |ui| {
            let ctx = ui.ctx().clone();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("shader"),
            ));
            painter.rect_filled(
                ctx.content_rect(),
                0.0,
                egui::Color32::from_rgba_premultiplied(RED[0], RED[1], RED[2], RED[3]),
            );
            painter.add(
                ShaderWgpuPaint {
                    paint: Arc::clone(&paint),
                    textures: textures.clone(),
                    rect: effect_rect(),
                }
                .shape(),
            );
        });
    h.run();
    let image = h.render().expect("a picture");
    // kittest takes only a renderer whose font texture is not uploaded
    // yet; freeing it lets a test draw again on the same device, with
    // the shader buffers its earlier frames left.
    state
        .renderer
        .write()
        .free_texture(&egui::epaint::TextureId::Managed(0));
    Picture {
        width: image.width(),
        raw: image.as_raw().clone(),
    }
}

/// Two pixels, green then blue.
fn green_blue(state: &egui_wgpu::RenderState) -> wgpu::Texture {
    let size = wgpu::Extent3d {
        width: 2,
        height: 1,
        depth_or_array_layers: 1,
    };
    let texture = state.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("two pixels"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    state.queue.write_texture(
        texture.as_image_copy(),
        &[0, 255, 0, 255, 0, 0, 255, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8),
            rows_per_image: None,
        },
        size,
    );
    texture
}

/// The default program, which samples `source`.
fn source_program() -> Arc<Program> {
    Arc::new(
        Program::new(
            ljos_shader::default_vertex(),
            ljos_shader::default_fragment(),
        )
        .unwrap(),
    )
}

/// Draws a frame's primitives as the shell does: `paint_shaders` first,
/// then egui's renderer, over red.
fn render_frame(state: &egui_wgpu::RenderState, primitives: &[ClippedPrimitive]) -> Picture {
    let primitives = paint_shaders(state, primitives).unwrap_or_else(|| primitives.to_vec());
    let (device, queue) = (&state.device, &state.queue);
    let (width, height) = (SIZE.x as u32, SIZE.y as u32);
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: [width, height],
        pixels_per_point: 1.0,
    };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("frame"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: state.target_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let mut renderer = state.renderer.write();
    let user = renderer.update_buffers(device, queue, &mut encoder, &primitives, &screen);
    {
        let red = |c: u8| f64::from(c) / 255.0;
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: red(RED[0]),
                            g: red(RED[1]),
                            b: red(RED[2]),
                            a: red(RED[3]),
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            })
            .forget_lifetime();
        renderer.render(&mut pass, &primitives, &screen);
    }
    drop(renderer);
    // Rows of a copy are 256-byte aligned.
    let row = (4 * width).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("frame pixels"),
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        target.size(),
    );
    queue.submit(user.into_iter().chain(std::iter::once(encoder.finish())));
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("the frame maps"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the frame is drawn");
    let mapped = slice.get_mapped_range().expect("the mapped frame reads");
    let raw = mapped
        .chunks(row as usize)
        .flat_map(|r| &r[..4 * width as usize])
        .copied()
        .collect();
    Picture { width, raw }
}

/// The primitive B0's shape for `paint` tessellates to.
fn primitive(paint: &Arc<ShaderPaint>) -> ClippedPrimitive {
    ClippedPrimitive {
        clip_rect: egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE),
        primitive: Primitive::Callback(egui::PaintCallback {
            rect: effect_rect(),
            callback: Arc::clone(paint) as Arc<dyn std::any::Any + Send + Sync>,
        }),
    }
}

/// What [`draw`] drew, RGBA, premultiplied.
struct Picture {
    width: u32,
    raw: Vec<u8>,
}

impl Picture {
    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let at = 4 * (y * self.width + x) as usize;
        self.raw[at..at + 4].try_into().unwrap()
    }
}

fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 1)
}

#[test]
fn a_wgsl_file_draws_with_its_own_vertex_stage_and_block() {
    let Some(state) = render_state() else { return };
    let program = wgsl_program(TINT);
    let mut op = op(Arc::clone(&program), Vec::new(), Cull::None);
    write_member(
        &mut op.uniforms,
        program.member("tint").expect("the file's own member"),
        &[0.0, 0.0, 1.0, 1.0],
    );
    let image = draw(&state, paint(op), Vec::new());
    let pixel = |x: u32, y: u32| image.pixel(x, y);
    assert_eq!(pixel(80, 60), BLUE, "the middle of the effect");
    assert_eq!(pixel(41, 31), BLUE, "inside its top left corner");
    assert_eq!(pixel(118, 88), BLUE, "inside its bottom right corner");
    assert_eq!(pixel(38, 60), RED, "left of it");
    assert_eq!(pixel(80, 28), RED, "above it");
    assert_eq!(pixel(122, 60), RED, "right of it");
    assert_eq!(pixel(80, 92), RED, "below it");
}

#[test]
fn a_qt_glsl_program_blends_premultiplied_over_what_is_below() {
    let Some(state) = render_state() else { return };
    let image = draw(
        &state,
        paint(op(glsl_program(HALF_GREEN), Vec::new(), Cull::None)),
        Vec::new(),
    );
    let pixel = image.pixel(80, 60);
    // 0.5 green over red: half the red stays.
    assert!(near(pixel, [100, 128, 0, 255]), "{pixel:?}");
    assert_eq!(image.pixel(20, 20), RED);
}

#[test]
fn a_texture_is_sampled_as_its_property_asks() {
    let Some(state) = render_state() else { return };
    // Two pixels, green then blue, sampled without smoothing: the left
    // half of the effect is green and the right half blue.
    let program = source_program();
    assert_eq!(program.texture_names(), ["source"]);
    let op = op(program, vec![ShaderTexture::new(None, false)], Cull::None);
    let image = draw(&state, paint(op), vec![Some(green_blue(&state))]);
    assert_eq!(image.pixel(60, 60), [0, 255, 0, 255]);
    assert_eq!(image.pixel(100, 60), BLUE);
}

#[test]
fn an_effect_that_takes_over_spare_buffers_samples_as_it_asks() {
    let Some(state) = render_state() else { return };
    let program = source_program();
    let texture = green_blue(&state);
    // Smoothed and clamped, the effect's left edge is the green pixel.
    let clamped = paint(op(
        Arc::clone(&program),
        vec![ShaderTexture::new(None, true)],
        Cull::None,
    ));
    let image = draw(&state, Arc::clone(&clamped), vec![Some(texture.clone())]);
    assert_eq!(image.pixel(40, 60), [0, 255, 0, 255], "clamped");
    // A frame without it leaves its buffers spare, for the next effect
    // of the same program.
    assert!(paint_shaders(&state, &[]).is_none());
    // The same picture repeated: the left edge is smoothed with the blue
    // pixel past it.
    let mut repeated = ShaderTexture::new(None, true);
    repeated.wrap = [true; 2];
    let image = draw(
        &state,
        paint(op(program, vec![repeated], Cull::None)),
        vec![Some(texture)],
    );
    let edge = image.pixel(40, 60);
    assert!(edge[1] < 200 && edge[2] > 100, "repeated: {edge:?}");
}

#[test]
fn paint_shaders_draws_an_effect_with_the_pictures_egui_uploaded() {
    let Some(state) = render_state() else { return };
    let id = egui::TextureId::Managed(1 << 20);
    let picture = egui::ColorImage::new(
        [2, 1],
        vec![egui::Color32::GREEN, egui::Color32::from_rgb(0, 0, 255)],
    );
    state.renderer.write().update_texture(
        &state.device,
        &state.queue,
        id,
        &egui::epaint::ImageDelta::full(picture, egui::TextureOptions::NEAREST),
    );
    let mut shown = paint(op(
        source_program(),
        vec![ShaderTexture::new(None, false)],
        Cull::None,
    ));
    Arc::get_mut(&mut shown).unwrap().textures = vec![Some(id)];
    let image = render_frame(&state, &[primitive(&shown)]);
    assert_eq!(image.pixel(60, 60), [0, 255, 0, 255], "the left pixel");
    assert_eq!(image.pixel(100, 60), BLUE, "the right pixel");
    assert_eq!(image.pixel(20, 20), RED, "outside it");

    // Gone from a frame, its program is kept while something holds it, and
    // let go a frame after nothing does.
    drop(shown);
    assert_eq!(render_frame(&state, &[]).pixel(80, 60), RED);
    assert!(paint_shaders(&state, &[]).is_none());
    let renderer = state.renderer.read();
    let r = renderer
        .callback_resources
        .get::<ShaderResources>()
        .unwrap();
    assert_eq!(r.programs(), 0);
}

/// A Qt vertex stage that samples a texture of its own, and leaves the
/// corners where they are.
const SAMPLING_VERTEX: &str = "#version 440
layout(location = 0) in vec4 qt_Vertex;
layout(location = 1) in vec2 qt_MultiTexCoord0;
layout(location = 0) out vec2 qt_TexCoord0;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
};
layout(binding = 1) uniform sampler2D lift;
void main() {
    qt_TexCoord0 = qt_MultiTexCoord0;
    float h = textureLod(lift, qt_MultiTexCoord0, 0.0).a;
    gl_Position = qt_Matrix * (qt_Vertex + vec4(0.0, 0.0, 0.0, h * 0.0));
}
";

#[test]
fn two_qt_stages_sampling_different_textures_draw() {
    let Some(state) = render_state() else { return };
    let vertex = Arc::new(ljos_shader::compile(SAMPLING_VERTEX, Stage::Vertex).unwrap());
    let program = Arc::new(Program::new(vertex, ljos_shader::default_fragment()).unwrap());
    let names = program.texture_names();
    assert_eq!(names.len(), 2, "{names:?}");
    let textures = names
        .iter()
        .map(|_| ShaderTexture::new(None, false))
        .collect();
    let texture = green_blue(&state);
    let op = op(program, textures, Cull::None);
    let image = draw(
        &state,
        paint(op),
        vec![Some(texture.clone()), Some(texture)],
    );
    assert_eq!(image.pixel(60, 60), [0, 255, 0, 255]);
    assert_eq!(image.pixel(100, 60), BLUE);
}

#[test]
fn an_unset_texture_samples_transparent_black() {
    let Some(state) = render_state() else { return };
    let program = Arc::new(
        Program::new(
            ljos_shader::default_vertex(),
            ljos_shader::default_fragment(),
        )
        .unwrap(),
    );
    let op = op(program, vec![ShaderTexture::new(None, true)], Cull::None);
    let image = draw(&state, paint(op), vec![None]);
    assert_eq!(image.pixel(80, 60), RED);
}

#[test]
fn back_face_culling_hides_the_unrotated_rectangle() {
    let Some(state) = render_state() else { return };
    let program = wgsl_program(TINT);
    let mut culled = op(Arc::clone(&program), Vec::new(), Cull::Back);
    let tint = program.member("tint").unwrap();
    write_member(&mut culled.uniforms, tint, &[0.0, 0.0, 1.0, 1.0]);
    let image = draw(&state, paint(culled), Vec::new());
    assert_eq!(image.pixel(80, 60), RED, "a back face");

    let mut front = op(Arc::clone(&program), Vec::new(), Cull::Front);
    write_member(&mut front.uniforms, tint, &[0.0, 0.0, 1.0, 1.0]);
    let image = draw(&state, paint(front), Vec::new());
    assert_eq!(image.pixel(80, 60), BLUE, "front faces culled");
}

#[test]
fn a_program_wgpu_refuses_draws_nothing() {
    let Some(state) = render_state() else { return };
    let mut broken: Compiled = (*ljos_shader::default_fragment()).clone();
    broken.wgsl = "fn fragment( {".to_owned();
    let program = Arc::new(Program::new(ljos_shader::default_vertex(), Arc::new(broken)).unwrap());
    let op = op(program, vec![ShaderTexture::new(None, true)], Cull::None);
    let image = draw(&state, paint(op), vec![None]);
    assert_eq!(image.pixel(80, 60), RED);
    let renderer = state.renderer.read();
    let r = renderer
        .callback_resources
        .get::<ShaderResources>()
        .unwrap();
    assert_eq!(r.programs(), 1, "refused once, and kept as refused");
}
