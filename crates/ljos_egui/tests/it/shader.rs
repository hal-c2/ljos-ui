//! A shader effect's program drawn on egui-wgpu's device, in egui's own
//! pass, over what egui drew under it: a WGSL file with its own group, a
//! Qt GLSL pair, a texture, culling, and a program wgpu refuses.

use std::ops::Deref;
use std::sync::{Arc, MutexGuard};

use egui_kittest::Harness;
use egui_kittest::wgpu::{WgpuTestRenderer, create_render_state, default_wgpu_setup};
use egui_wgpu::wgpu;
use ljos_egui::shader_wgpu::{ShaderResources, ShaderWgpuPaint};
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
    Picture {
        width: image.width(),
        raw: image.as_raw().clone(),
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
    let texture = state.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("two pixels"),
        size: wgpu::Extent3d {
            width: 2,
            height: 1,
            depth_or_array_layers: 1,
        },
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
        wgpu::Extent3d {
            width: 2,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    let program = Arc::new(
        Program::new(
            ljos_shader::default_vertex(),
            ljos_shader::default_fragment(),
        )
        .unwrap(),
    );
    assert_eq!(program.texture_names(), ["source"]);
    let op = op(program, vec![ShaderTexture::new(None, false)], Cull::None);
    let image = draw(&state, paint(op), vec![Some(texture)]);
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
    let program =
        Arc::new(Program::new(ljos_shader::default_vertex(), Arc::new(broken)).unwrap());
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
