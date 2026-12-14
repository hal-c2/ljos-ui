//! Blend groups on egui-wgpu's device (B0): every mode's pixels against
//! W3C's formula (`BlendMode::composite`), drawn the way the wgpu painter
//! draws a frame: `draw_backdrops`, then what it hands back, into a
//! texture that is read back.
//!
//! Sources: W3C, Compositing and Blending Level 1 (§5.1, §5.8, §5.9,
//! §9.1.1); crates/ljos_render/src/blend.rs; crates/ljos_egui/src/
//! backdrop_wgpu.rs.

use std::sync::{Arc, MutexGuard};

use egui::epaint::{ClippedPrimitive, PaintCallback, Primitive};
use egui::{Color32, Mesh, Rect, pos2};
use egui_kittest::wgpu::{create_render_state, default_wgpu_setup};
use egui_wgpu::{ScreenDescriptor, wgpu};
use ljos_egui::backdrop_wgpu::draw_backdrops;
use ljos_render::b0::BlendPaint;
use ljos_render::{BlendMode, Rgba};

/// Width and height in pixels; a row is 256 bytes, the copy's alignment.
const SIZE: u32 = 64;

/// What an 8-bit target may differ by from the formula in f32.
const TOLERANCE: i32 = 3;

struct Gpu {
    // Declared before the turn, so the device is gone before the next test
    // makes its own.
    state: egui_wgpu::RenderState,
    _turn: MutexGuard<'static, ()>,
}

/// The calling test's turn on egui's renderer for tests; `None`, said,
/// where the machine has no adapter at all.
fn gpu() -> Option<Gpu> {
    let turn = crate::common::gpu_turn();
    let state = std::panic::catch_unwind(|| {
        create_render_state(
            default_wgpu_setup(),
            egui_wgpu::RendererOptions::PREDICTABLE,
        )
    });
    match state {
        Ok(state) => Some(Gpu { state, _turn: turn }),
        Err(_) => {
            eprintln!("SKIPPED: no wgpu adapter for egui's test renderer");
            None
        }
    }
}

fn color32(c: Rgba) -> Color32 {
    let [r, g, b, a] = c.to_straight_u8();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

fn rect_mesh(rect: Rect, color: Rgba) -> ClippedPrimitive {
    let mut mesh = Mesh::default();
    mesh.add_colored_rect(rect, color32(color));
    ClippedPrimitive {
        clip_rect: screen(),
        primitive: Primitive::Mesh(mesh),
    }
}

fn marker(mode: BlendMode, end: bool, rect: Rect) -> ClippedPrimitive {
    ClippedPrimitive {
        clip_rect: screen(),
        primitive: Primitive::Callback(PaintCallback {
            rect,
            callback: Arc::new(BlendPaint { mode, end, rect }),
        }),
    }
}

fn screen() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), pos2(SIZE as f32, SIZE as f32))
}

/// Draws `primitives` as the wgpu painter does and reads the frame back,
/// as straight RGBA8 rows.
fn draw(state: &egui_wgpu::RenderState, primitives: &[ClippedPrimitive]) -> Vec<[u8; 4]> {
    let (device, queue) = (&state.device, &state.queue);
    let format = state.target_format;
    // The formula is in gamma space, as egui blends; an sRGB target would
    // encode what is written.
    assert!(!format.is_srgb(), "egui's test renderer prefers {format:?}");
    // The white texel egui's meshes sample.
    {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        let mut renderer = state.renderer.write();
        for (id, deltas) in &out.textures_delta.set {
            for delta in deltas {
                renderer.update_texture(device, queue, *id, delta);
            }
        }
        for id in &out.textures_delta.free {
            renderer.free_texture(id);
        }
        // epaint 0.37 asserts in debug builds that a dropped delta was
        // handled; it has been, but only by reference.
        out.textures_delta.clear();
    }
    let shown = draw_backdrops(state, [SIZE, SIZE], 1.0, [0.0; 4], primitives)
        .expect("a frame with a blend group is drawn in segments");
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("blend test target"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let screen_desc = ScreenDescriptor {
        size_in_pixels: [SIZE, SIZE],
        pixels_per_point: 1.0,
    };
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut renderer = state.renderer.write();
        let prepared = renderer.update_buffers(device, queue, &mut encoder, &shown, &screen_desc);
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("blend test window"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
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
        let mut pass = pass.forget_lifetime();
        renderer.render(&mut pass, &shown, &screen_desc);
        drop(pass);
        queue.submit(prepared);
    }
    let row = SIZE * 4;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("blend test read back"),
        size: u64::from(row * SIZE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(SIZE),
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(30)),
        })
        .expect("the device finishes");
    rx.recv().expect("mapped").expect("mapped");
    let mapped = slice.get_mapped_range().expect("mapped");
    let bgra = matches!(
        format,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    );
    let pixels = mapped
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let [r, g, b, a] = if bgra {
                [p[2], p[1], p[0], p[3]]
            } else {
                [p[0], p[1], p[2], p[3]]
            };
            // Premultiplied in the target, as egui draws.
            let straight = |c: u8| {
                if a == 0 {
                    0
                } else {
                    ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                }
            };
            [straight(r), straight(g), straight(b), a]
        })
        .collect();
    drop(mapped);
    buffer.unmap();
    pixels
}

fn pixel(pixels: &[[u8; 4]], x: u32, y: u32) -> [u8; 4] {
    pixels[(y * SIZE + x) as usize]
}

fn close(got: [u8; 4], want: [u8; 4]) -> bool {
    got.iter()
        .zip(want)
        .all(|(&g, w)| (i32::from(g) - i32::from(w)).abs() <= TOLERANCE)
}

#[test]
fn every_mode_mixes_as_the_formula_says() {
    let Some(gpu) = gpu() else { return };
    let pairs = [
        (Rgba::rgb(0x40, 0x80, 0xc0), Rgba::rgb(0xe0, 0x60, 0x20)),
        (
            Rgba::rgb(0x20, 0xd0, 0x50),
            Rgba::from_straight_u8(0x90, 0x30, 0xf0, 0x99),
        ),
    ];
    let group = Rect::from_min_max(pos2(16.0, 16.0), pos2(48.0, 48.0));
    let mut wrong = Vec::new();
    for mode in BlendMode::ALL {
        for (backdrop, source) in pairs {
            let pixels = draw(
                &gpu.state,
                &[
                    rect_mesh(screen(), backdrop),
                    marker(mode, false, group),
                    rect_mesh(group, source),
                    marker(mode, true, group),
                ],
            );
            let want = mode.composite(backdrop, source).to_straight_u8();
            let got = pixel(&pixels, 32, 32);
            if !close(got, want) {
                wrong.push(format!("{}: {got:?}, want {want:?}", mode.css_name()));
            }
            // Outside the group nothing changes.
            let outside = pixel(&pixels, 4, 4);
            if !close(outside, backdrop.to_straight_u8()) {
                wrong.push(format!("{} outside: {outside:?}", mode.css_name()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_group_is_mixed_as_a_whole() {
    let Some(gpu) = gpu() else { return };
    let backdrop = Rgba::rgb(0x40, 0x80, 0xc0);
    let orange = Rgba::rgb(0xe0, 0x60, 0x20);
    let white = Rgba::rgb(0xff, 0xff, 0xff);
    let group = Rect::from_min_max(pos2(8.0, 8.0), pos2(56.0, 56.0));
    // White over orange inside the group: multiplied with the backdrop as
    // one picture, white leaves the backdrop as it was.
    let pixels = draw(
        &gpu.state,
        &[
            rect_mesh(screen(), backdrop),
            marker(BlendMode::Multiply, false, group),
            rect_mesh(group, orange),
            rect_mesh(Rect::from_min_max(pos2(32.0, 8.0), pos2(56.0, 56.0)), white),
            marker(BlendMode::Multiply, true, group),
        ],
    );
    let left = BlendMode::Multiply
        .composite(backdrop, orange)
        .to_straight_u8();
    assert!(
        close(pixel(&pixels, 16, 32), left),
        "{:?}",
        pixel(&pixels, 16, 32)
    );
    assert!(
        close(pixel(&pixels, 48, 32), backdrop.to_straight_u8()),
        "{:?}",
        pixel(&pixels, 48, 32)
    );
}

#[test]
fn groups_nest() {
    let Some(gpu) = gpu() else { return };
    let backdrop = Rgba::rgb(0x40, 0x80, 0xc0);
    let middle = Rgba::rgb(0x80, 0x40, 0x20);
    let inner = Rgba::rgb(0xe0, 0x60, 0x20);
    let outer_rect = Rect::from_min_max(pos2(8.0, 8.0), pos2(56.0, 56.0));
    let inner_rect = Rect::from_min_max(pos2(24.0, 24.0), pos2(40.0, 40.0));
    let pixels = draw(
        &gpu.state,
        &[
            rect_mesh(screen(), backdrop),
            marker(BlendMode::Screen, false, outer_rect),
            rect_mesh(outer_rect, middle),
            marker(BlendMode::Difference, false, inner_rect),
            rect_mesh(inner_rect, inner),
            marker(BlendMode::Difference, true, inner_rect),
            marker(BlendMode::Screen, true, outer_rect),
        ],
    );
    let group = BlendMode::Difference.composite(middle, inner);
    let want = BlendMode::Screen
        .composite(backdrop, group)
        .to_straight_u8();
    assert!(
        close(pixel(&pixels, 32, 32), want),
        "{:?} want {want:?}",
        pixel(&pixels, 32, 32)
    );
    let ring = BlendMode::Screen
        .composite(backdrop, middle)
        .to_straight_u8();
    assert!(
        close(pixel(&pixels, 12, 12), ring),
        "{:?} want {ring:?}",
        pixel(&pixels, 12, 12)
    );
}
