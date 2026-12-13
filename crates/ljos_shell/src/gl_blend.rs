//! Blend modes on the GL painter: a blend group drawn into a layer of its
//! own and composited with what lies beneath it.
//!
//! Sources: W3C, Compositing and Blending Level 1 (§5.1, §5.8, §5.9,
//! §9.1.1), which `ljos_render::BlendMode` and its shader
//! (crates/ljos_render/src/shaders/blend.wgsl) follow;
//! [`ljos_render::b0::BlendPaint`]; naga's, glow's and egui_glow's public
//! APIs; the OpenGL ES 3.0 specification (`glBlitFramebuffer`,
//! `texelFetch`). No other implementation of blend modes was read.
//!
//! B0 hands a group over between two paint callbacks holding a
//! [`BlendPaint`]; [`blends`] turns each into the [`Blended`] callback the
//! mesh painter runs in paint order. The mesh painter draws into whatever
//! framebuffer is bound, so the beginning binds a layer of the window's
//! size, cleared to transparent where the group lies, and what follows is
//! drawn into it. The end copies the part of the framebuffer beneath that
//! the group covers into a picture of its own, binds that framebuffer
//! again and draws the composite over it, which replaces what is there.
//!
//! GL counts rows from the bottom, and so do the layer, the copy and
//! `gl_FragCoord`: nothing is flipped. The shader reads texels, so the
//! copy's origin, in GL's rows, is all it is told.
//!
//! A frame drawn in parts (`present::clip_to`) hands over one beginning
//! and one end per part, the beginnings one after another and the ends
//! one after another: they are one group, drawn into one layer, and
//! composited in each part.

use std::sync::{Arc, Mutex};

use egui::epaint::{ClippedShape, PaintCallbackInfo, Shape};
use glow::HasContext;
use ljos_render::b0::BlendPaint;

use crate::gl_backdrop::{Level, Text, bound, delete_levels, level, link, parse, write};

/// The blend groups one GL painter draws, shared by the callbacks it runs.
#[derive(Clone, Default)]
pub(crate) struct Blends(Arc<Mutex<Cache>>);

#[derive(Default)]
struct Cache {
    program: Linking,
    /// The layers, by how deep their group is (0 is a group in no other).
    layers: Vec<Level>,
    /// What lies beneath the group being composited.
    beneath: Option<Level>,
    /// The groups begun and not yet ended, innermost last.
    open: Vec<Open>,
}

#[derive(Default)]
enum Linking {
    #[default]
    NotYet,
    Linked(Linked),
    /// Said once; groups are drawn as normal from then on.
    Failed,
}

struct Linked {
    program: glow::Program,
    /// Bound for the draw: it makes its vertices from their index.
    vao: glow::VertexArray,
    ubo: glow::Buffer,
}

struct Open {
    paint: Arc<BlendPaint>,
    /// What was drawn into before the group began.
    under: Option<glow::Framebuffer>,
    /// Whether the group has a layer; without one it is drawn where it
    /// would have been, as normal.
    layered: bool,
    /// Beginnings not yet ended.
    count: usize,
}

impl Blends {
    /// Deletes the layers and the program, while `gl` is current.
    pub(crate) fn destroy(&self, gl: &glow::Context) {
        let mut cache = crate::lock(&self.0);
        let cache = std::mem::take(&mut *cache);
        // SAFETY: the caller made the context current.
        unsafe {
            delete_levels(gl, &cache.layers);
            delete_levels(gl, cache.beneath.as_slice());
            if let Linking::Linked(l) = cache.program {
                gl.delete_program(l.program);
                gl.delete_vertex_array(l.vao);
                gl.delete_buffer(l.ubo);
            }
        }
    }

    /// Gives back the layers, which the next group makes again, while
    /// `gl` is current and no group is open.
    pub(crate) fn trim(&self, gl: &glow::Context) {
        let mut cache = crate::lock(&self.0);
        if !cache.open.is_empty() {
            return;
        }
        // SAFETY: the caller made the context current.
        unsafe {
            delete_levels(gl, &cache.layers);
            delete_levels(gl, cache.beneath.as_slice());
        }
        cache.layers.clear();
        cache.beneath = None;
    }
}

/// A blend group's beginning or end, which the mesh painter runs itself,
/// in paint order.
pub(crate) struct Blended {
    blends: Blends,
    paint: Arc<BlendPaint>,
}

impl Blended {
    /// Begins or ends the group. The mesh painter set the scissor of its
    /// clip; the rest of its state it sets again after.
    pub(crate) fn call(&self, info: &PaintCallbackInfo, painter: &egui_glow::Painter) {
        let mut cache = crate::lock(&self.blends.0);
        let gl: &glow::Context = painter.gl();
        // SAFETY: the mesh painter runs callbacks with its context current.
        unsafe {
            if self.paint.end {
                end(&mut cache, &self.paint, info, gl);
            } else {
                begin(&mut cache, &self.paint, info, gl);
            }
        }
    }
}

/// Turns every blend callback of `shapes` into one the GL painter runs.
pub(crate) fn blends(blends: &Blends, shapes: &mut [ClippedShape]) {
    for shape in shapes {
        let Shape::Callback(cb) = &mut shape.shape else {
            continue;
        };
        let Ok(paint) = Arc::clone(&cb.callback).downcast::<BlendPaint>() else {
            continue;
        };
        cb.callback = Arc::new(Blended {
            blends: blends.clone(),
            paint,
        });
    }
}

/// `rect` (points) in GL's device pixels, inside the target: x, y from the
/// bottom, width, height.
fn gl_px(rect: egui::Rect, ppp: f32, [w, h]: [u32; 2]) -> [i32; 4] {
    let px = |v: f32, max: u32| ((v * ppp).round().max(0.0) as i32).min(max as i32);
    let x0 = px(rect.min.x, w);
    let y0 = px(rect.min.y, h);
    let x1 = px(rect.max.x, w).max(x0);
    let y1 = px(rect.max.y, h).max(y0);
    [x0, h as i32 - y1, x1 - x0, y1 - y0]
}

unsafe fn begin(
    cache: &mut Cache,
    paint: &Arc<BlendPaint>,
    info: &PaintCallbackInfo,
    gl: &glow::Context,
) {
    if let Some(top) = cache.open.last_mut()
        && Arc::ptr_eq(&top.paint, paint)
    {
        top.count += 1;
        return;
    }
    // SAFETY: the caller's context is current.
    unsafe {
        let under = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
        let depth = cache.open.len();
        let ready = matches!(cache.program, Linking::Linked(_))
            || (matches!(cache.program, Linking::NotYet) && {
                cache.program = match link_blend(gl) {
                    Ok(l) => Linking::Linked(l),
                    Err(e) => {
                        eprintln!("blend modes: the GL painter draws them as normal: {e}");
                        Linking::Failed
                    }
                };
                matches!(cache.program, Linking::Linked(_))
            });
        let size = [info.screen_size_px[0] as i32, info.screen_size_px[1] as i32];
        let [_, _, w, h] = gl_px(paint.rect, info.pixels_per_point, info.screen_size_px);
        // The copy beneath is made ready before anything is drawn into the
        // layer: once the group's shapes are there, a copy that cannot be
        // made would lose them, where a group never layered is drawn as
        // normal.
        let layered = ready
            && fit(gl, &mut cache.layers, depth, size)
            && fit_one(gl, &mut cache.beneath, [w.max(1), h.max(1)]);
        if layered {
            let layer = &cache.layers[depth];
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(layer.fb));
            // Whole, not only where the group lies: a backdrop inside the
            // group reads around itself, and the layer still holds what an
            // earlier group drew there.
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        } else {
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, under);
        }
        cache.open.push(Open {
            paint: Arc::clone(paint),
            under,
            layered,
            count: 1,
        });
    }
}

unsafe fn end(
    cache: &mut Cache,
    paint: &Arc<BlendPaint>,
    info: &PaintCallbackInfo,
    gl: &glow::Context,
) {
    let depth = cache.open.len().wrapping_sub(1);
    // An end is an `Arc` of its own, not its beginning's: it closes the
    // last group begun.
    let Some(top) = cache.open.last_mut() else {
        // An end of no group begun (B0 makes none): nothing to composite.
        return;
    };
    top.count -= 1;
    let (under, layered, done) = (top.under, top.layered, top.count == 0);
    if done {
        cache.open.pop();
    }
    // SAFETY: the caller's context is current.
    unsafe {
        if layered && let Linking::Linked(linked) = &cache.program {
            let px = info.screen_size_px;
            let [x, y, w, h] = gl_px(
                info.clip_rect.intersect(paint.rect),
                info.pixels_per_point,
                px,
            );
            let layer = cache.layers[depth].texture;
            if w > 0 && h > 0 && fit_one(gl, &mut cache.beneath, [w, h]) {
                let beneath = cache.beneath.as_ref().expect("fitted");
                let read_from = gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING);
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, under);
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(beneath.fb));
                // A blit is cut by the scissor.
                gl.disable(glow::SCISSOR_TEST);
                gl.blit_framebuffer(
                    x,
                    y,
                    x + w,
                    y + h,
                    0,
                    0,
                    w,
                    h,
                    glow::COLOR_BUFFER_BIT,
                    glow::NEAREST,
                );
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, read_from);
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, under);
                gl.viewport(0, 0, px[0] as i32, px[1] as i32);
                gl.enable(glow::SCISSOR_TEST);
                gl.scissor(x, y, w, h);
                gl.disable(glow::BLEND);
                gl.disable(glow::CULL_FACE);
                gl.use_program(Some(linked.program));
                let u = ljos_render::blend_uniforms(paint.mode, [x as u32, y as u32]);
                gl.bind_buffer(glow::UNIFORM_BUFFER, Some(linked.ubo));
                gl.buffer_data_u8_slice(glow::UNIFORM_BUFFER, &u, glow::STREAM_DRAW);
                gl.bind_buffer_base(glow::UNIFORM_BUFFER, 0, Some(linked.ubo));
                for (unit, texture) in [layer, beneath.texture].into_iter().enumerate() {
                    gl.active_texture(glow::TEXTURE0 + unit as u32);
                    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                    gl.bind_sampler(unit as u32, None);
                }
                gl.bind_vertex_array(Some(linked.vao));
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                // Leaves unbound what the mesh painter does not set again.
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, None);
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, None);
                gl.bind_buffer_base(glow::UNIFORM_BUFFER, 0, None);
                gl.bind_buffer(glow::UNIFORM_BUFFER, None);
                gl.bind_vertex_array(None);
                gl.use_program(None);
            }
        }
        // What follows draws into the group while another of its ends is
        // to come, and otherwise into what was bound when it began.
        let next = if !done && layered {
            Some(cache.layers[depth].fb)
        } else {
            under
        };
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, next);
    }
}

/// Makes `layers[depth]` (and those before it) a picture of `size`. False
/// when GL cannot draw into one.
unsafe fn fit(gl: &glow::Context, layers: &mut Vec<Level>, depth: usize, size: [i32; 2]) -> bool {
    // SAFETY: the caller's context is current.
    unsafe {
        while layers.len() <= depth {
            let Some(made) = level(gl, size) else {
                return false;
            };
            layers.push(made);
        }
        if layers[depth].size != size {
            let Some(made) = level(gl, size) else {
                return false;
            };
            let old = std::mem::replace(&mut layers[depth], made);
            delete_levels(gl, std::slice::from_ref(&old));
        }
        true
    }
}

/// Makes `slot` a picture at least `size`, keeping one already as large.
unsafe fn fit_one(gl: &glow::Context, slot: &mut Option<Level>, [w, h]: [i32; 2]) -> bool {
    if slot
        .as_ref()
        .is_some_and(|l| l.size[0] >= w && l.size[1] >= h)
    {
        return true;
    }
    // SAFETY: the caller's context is current.
    unsafe {
        let size = slot
            .as_ref()
            .map_or([w, h], |l| [l.size[0].max(w), l.size[1].max(h)]);
        if let Some(old) = slot.take() {
            delete_levels(gl, std::slice::from_ref(&old));
        }
        *slot = level(gl, size);
        slot.is_some()
    }
}

/// The composite's program: drawn onto the target, so not flipped. The
/// uniforms take buffer binding 0; the layer is read from texture unit 0
/// and the copy beneath from unit 1.
fn blend_text(es: bool) -> Result<Text, String> {
    let (module, info) = parse(ljos_render::BLEND_WGSL)?;
    let (vertex, vr) = write(
        &module,
        &info,
        naga::ShaderStage::Vertex,
        "vs_main",
        es,
        false,
    )?;
    let (fragment, fr) = write(
        &module,
        &info,
        naga::ShaderStage::Fragment,
        "fs_main",
        es,
        false,
    )?;
    let (blocks, samplers) = bound(&module, &[&vr, &fr], &[0], &[1, 2])?;
    Ok(Text {
        vertex,
        fragment,
        blocks,
        samplers,
    })
}

unsafe fn link_blend(gl: &glow::Context) -> Result<Linked, String> {
    if !crate::gl_backdrop::supported(gl) {
        return Err("it needs GL 3.3 or GLES 3.0".into());
    }
    let text = blend_text(gl.version().is_embedded)?;
    // SAFETY: the caller's context is current.
    unsafe {
        let program = link(gl, &text)?;
        let vao = gl
            .create_vertex_array()
            .inspect_err(|_| gl.delete_program(program))?;
        let ubo = gl.create_buffer().inspect_err(|_| {
            gl.delete_vertex_array(vao);
            gl.delete_program(program);
        })?;
        Ok(Linked { program, vao, ubo })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_composite_translates_for_both_versions() {
        for es in [true, false] {
            let text = blend_text(es).expect("translates");
            assert_eq!(text.blocks.len(), 1, "{:?}", text.blocks);
            let units: Vec<u32> = text.samplers.iter().map(|(_, u)| *u).collect();
            assert!(
                units.contains(&0) && units.contains(&1),
                "{:?}",
                text.samplers
            );
            for (name, _) in text.blocks.iter().chain(&text.samplers) {
                assert!(text.fragment.contains(name.as_str()), "{name}");
            }
        }
    }

    #[test]
    fn gl_pixels_count_rows_from_the_bottom() {
        let r = egui::Rect::from_min_max(egui::pos2(10.0, 20.0), egui::pos2(30.0, 25.0));
        assert_eq!(gl_px(r, 2.0, [100, 100]), [20, 50, 40, 10]);
        let off = egui::Rect::from_min_max(egui::pos2(-5.0, -5.0), egui::pos2(-1.0, -1.0));
        assert_eq!(gl_px(off, 1.0, [100, 100])[2], 0);
    }

    mod headless {
        use std::sync::Arc;

        use egui::epaint::PaintCallbackInfo;
        use egui::{Rect, pos2};
        use glow::HasContext;
        use glutin::api::egl::context::PossiblyCurrentContext;
        use glutin::api::egl::device::Device;
        use glutin::api::egl::display::Display;
        use glutin::config::{ConfigSurfaceTypes, ConfigTemplateBuilder};
        use glutin::context::{ContextApi, ContextAttributesBuilder};
        use glutin::display::GlDisplay;
        use ljos_render::b0::BlendPaint;
        use ljos_render::{BlendMode, Rgba};

        use super::super::{Cache, begin, end};
        use crate::gl_backdrop::level;

        const SIZE: u32 = 64;
        /// What an 8-bit target may differ by from the formula in f32.
        const TOLERANCE: i32 = 3;

        /// A context with no surface on an EGL device, current on this
        /// thread, as the painter's is before its first window.
        struct Headless {
            // Field order is drop order: the context goes before its
            // display.
            glow: glow::Context,
            _context: PossiblyCurrentContext,
            _display: Display,
        }

        fn headless(device: &Device) -> Result<Headless, String> {
            // SAFETY: no DRM display is handed over; the device is EGL's.
            let display =
                unsafe { Display::with_device(device, None) }.map_err(|e| e.to_string())?;
            let template = ConfigTemplateBuilder::new()
                .with_surface_type(ConfigSurfaceTypes::empty())
                .build();
            // SAFETY: the template names no window.
            let config = unsafe { display.find_configs(template) }
                .map_err(|e| e.to_string())?
                .next()
                .ok_or("no config")?;
            let attributes = |api| {
                ContextAttributesBuilder::new()
                    .with_context_api(api)
                    .build(None)
            };
            // SAFETY: the config is the display's.
            let context = unsafe {
                display
                    .create_context(&config, &attributes(ContextApi::OpenGl(None)))
                    .or_else(|_| {
                        display.create_context(&config, &attributes(ContextApi::Gles(None)))
                    })
            }
            .map_err(|e| e.to_string())?
            .make_current_surfaceless()
            .map_err(|e| e.to_string())?;
            // SAFETY: the context is current and its functions the display's.
            let glow = unsafe {
                glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s))
            };
            Ok(Headless {
                glow,
                _context: context,
                _display: display,
            })
        }

        fn info() -> PaintCallbackInfo {
            let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(SIZE as f32, SIZE as f32));
            PaintCallbackInfo {
                viewport: screen,
                clip_rect: screen,
                pixels_per_point: 1.0,
                screen_size_px: [SIZE, SIZE],
            }
        }

        /// `rect` (points, rows from the top) filled with `c` in whatever
        /// is bound to draw into: a clear, which writes the premultiplied
        /// colour as the mesh painter's blending would over nothing.
        unsafe fn fill(gl: &glow::Context, rect: Rect, c: Rgba) {
            let [x, y, w, h] = super::super::gl_px(rect, 1.0, [SIZE, SIZE]);
            // SAFETY: the caller's context is current.
            unsafe {
                gl.enable(glow::SCISSOR_TEST);
                gl.scissor(x, y, w, h);
                gl.clear_color(c.r, c.g, c.b, c.a);
                gl.clear(glow::COLOR_BUFFER_BIT);
                gl.disable(glow::SCISSOR_TEST);
            }
        }

        /// The straight RGBA8 pixel at `x`, `y` (rows from the top) of
        /// what is bound to read.
        unsafe fn pixel(gl: &glow::Context, x: u32, y: u32) -> [u8; 4] {
            let mut p = [0u8; 4];
            // SAFETY: the caller's context is current.
            unsafe {
                gl.read_pixels(
                    x as i32,
                    (SIZE - 1 - y) as i32,
                    1,
                    1,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut p)),
                );
            }
            let a = u32::from(p[3]);
            let straight = |c: u8| {
                if a == 0 {
                    0
                } else {
                    ((u32::from(c) * 255 + a / 2) / a).min(255) as u8
                }
            };
            [straight(p[0]), straight(p[1]), straight(p[2]), p[3]]
        }

        fn close(got: [u8; 4], want: [u8; 4]) -> bool {
            got.iter()
                .zip(want)
                .all(|(&g, w)| (i32::from(g) - i32::from(w)).abs() <= TOLERANCE)
        }

        /// Every mode on the GL painter's path, begin to end, on every EGL
        /// device the machine has (a GPU, llvmpipe), with no window: the
        /// pixels inside the group are the formula's, those outside it
        /// what lay beneath. The group sits off the middle, so a copy
        /// beneath read from the wrong rows would show.
        #[test]
        fn every_mode_mixes_as_the_formula_says() {
            let devices: Vec<_> = match Device::query_devices() {
                Ok(d) => d.collect(),
                Err(e) => {
                    eprintln!("SKIPPED: EGL lists no devices: {e}");
                    return;
                }
            };
            let backdrop_top = Rgba::rgb(0x40, 0x80, 0xc0);
            let backdrop_bottom = Rgba::rgb(0x20, 0xd0, 0x50);
            let source = Rgba::from_straight_u8(0xe0, 0x60, 0x20, 0xcc);
            let group = Rect::from_min_max(pos2(8.0, 8.0), pos2(40.0, 24.0));
            let mut ran = 0;
            for d in &devices {
                let h = match headless(d) {
                    Ok(h) => h,
                    Err(e) => {
                        eprintln!("an EGL device ({:?}) has no context: {e}", d.name());
                        continue;
                    }
                };
                let gl = &h.glow;
                if !crate::gl_backdrop::supported(gl) {
                    continue;
                }
                let mut wrong = Vec::new();
                // SAFETY: the context is current on this thread for the test.
                unsafe {
                    let target = level(gl, [SIZE as i32, SIZE as i32]).expect("a target");
                    let mut cache = Cache::default();
                    for mode in BlendMode::ALL {
                        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.fb));
                        gl.viewport(0, 0, SIZE as i32, SIZE as i32);
                        // Two colours beneath, split across the group, so a
                        // copy from the wrong rows is seen.
                        fill(
                            gl,
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(64.0, 16.0)),
                            backdrop_top,
                        );
                        fill(
                            gl,
                            Rect::from_min_max(pos2(0.0, 16.0), pos2(64.0, 64.0)),
                            backdrop_bottom,
                        );
                        let open = Arc::new(BlendPaint {
                            mode,
                            end: false,
                            rect: group,
                        });
                        let close_paint = Arc::new(BlendPaint {
                            mode,
                            end: true,
                            rect: group,
                        });
                        begin(&mut cache, &open, &info(), gl);
                        fill(gl, group, source);
                        end(&mut cache, &close_paint, &info(), gl);
                        assert!(cache.open.is_empty(), "the group is closed");
                        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.fb));
                        for (x, y, beneath) in [(16, 12, backdrop_top), (16, 20, backdrop_bottom)] {
                            let want = mode.composite(beneath, source).to_straight_u8();
                            let got = pixel(gl, x, y);
                            if !close(got, want) {
                                wrong.push(format!(
                                    "{} at {x},{y}: {got:?}, want {want:?}",
                                    mode.css_name()
                                ));
                            }
                        }
                        let outside = pixel(gl, 50, 40);
                        if !close(outside, backdrop_bottom.to_straight_u8()) {
                            wrong.push(format!("{} outside: {outside:?}", mode.css_name()));
                        }
                    }
                    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                    super::super::Blends(Arc::new(std::sync::Mutex::new(cache))).destroy(gl);
                    gl.delete_framebuffer(target.fb);
                    gl.delete_texture(target.texture);
                }
                assert!(wrong.is_empty(), "{wrong:#?}");
                ran += 1;
            }
            if ran == 0 {
                eprintln!("SKIPPED: no EGL device with GL 3.3 or GLES 3");
            }
        }
    }
}
