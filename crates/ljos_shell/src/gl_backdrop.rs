//! Backdrop materials on the GL painter (ARCHITECTURE.md section 7.1.1).
//!
//! Sources: ARCHITECTURE.md §7.1.1; crates/ljos_render/src/backdrop.rs and
//! its shaders (shaders/backdrop_blur.wgsl, shaders/backdrop_glass.wgsl),
//! which say what is drawn; [`ljos_render::b0::BackdropPaint`]; naga's,
//! glow's and egui_glow's public APIs; the OpenGL ES 3.0 specification
//! (`glBlitFramebuffer`, uniform blocks). No other implementation of a
//! backdrop blur or of glass was read.
//!
//! B0 hands each backdrop over as a paint callback holding a
//! [`BackdropPaint`]; [`backdrops`] turns each into the [`Glassed`]
//! callback the mesh painter runs in paint order. A draw copies the
//! pixels under the material's sample region from the framebuffer being
//! drawn, blurs them with the dual filter down and up through pictures of
//! half the size each, and composites the glass over the window.
//!
//! The WGSL is translated to GLSL by naga once per painter, at the first
//! backdrop drawn: the shaders stay one source for wgpu and GL.
//!
//! GL counts rows from the bottom, the shaders from the top. The pictures
//! of the blur keep the shaders' order (row 0 at the top, as in wgpu):
//! naga flips the blur's clip space, and the copy from the window flips
//! as it copies. The glass draws onto the window, so its vertex shader is
//! translated without that flip, and its fragment shader is given the
//! pixel's position counted from the top in place of `gl_FragCoord`
//! ([`from_top`]): the device pixels it works in, its grain and its light
//! are then those B0 computes for it and R draws.
//!
//! A backdrop keeps its blurred picture while what it reads is the same
//! ([`Key`]): a frame that changes something over or beside it draws the
//! glass again from that picture, and an idle window draws nothing. A
//! picture can be taken only where the frame draws all of what lies
//! beneath, so where one is due, [`Backdrops::to_capture`] adds the
//! region it reads to what the frame draws.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use egui::epaint::{ClippedShape, PaintCallbackInfo, Shape};
use glow::HasContext;
use ljos_render::b0::{BackdropPaint, BlendPaint};
use ljos_render::kurbo::{Affine, Rect};
use ljos_render::{BackdropOp, NodeId};
use ljos_runtime::MemoryPressure;
use naga::back::glsl;

/// The backdrops one GL painter draws, shared by the callbacks it runs.
#[derive(Clone, Default)]
pub(crate) struct Backdrops(Arc<Mutex<Cache>>);

#[derive(Default)]
struct Cache {
    programs: Linking,
    /// Each backdrop's blurred picture, by its node.
    nodes: HashMap<NodeId, Entry>,
    /// Entries of nodes no longer drawn, deleted the next time the
    /// context is current.
    dead: Vec<Entry>,
}

#[derive(Default)]
enum Linking {
    #[default]
    NotYet,
    Linked(Linked),
    /// Said once; nothing is drawn and nothing captured from then on.
    Failed,
}

struct Linked {
    down: glow::Program,
    up: glow::Program,
    glass: glow::Program,
    /// The glass's `ljos_target_height` ([`from_top`]).
    target_height: Option<glow::UniformLocation>,
    /// Bound for the draws: they make their vertices from their index.
    vao: glow::VertexArray,
    /// Linear, clamped at the edges.
    sampler: glow::Sampler,
    /// The blur pass's, the glass's and the quad's uniforms.
    ubos: [glow::Buffer; 3],
}

/// A backdrop's blurred picture and what it was taken of.
struct Entry {
    key: Key,
    /// The capture, then each halving, then, for a material that shows
    /// the sharp picture, the blurred one's own level, then, for a frost
    /// with a wider gaussian, that one's. After a draw, level
    /// [`Self::frosted`] holds the blurred picture of [`Key::captured`],
    /// [`Self::wide`] the wider one and level 0 the capture; empty when it
    /// could not be taken, which is not tried again while the key holds.
    levels: Vec<Level>,
    /// Which level holds the blurred picture: 0 when the blur draws back
    /// over the capture.
    frosted: usize,
    /// Which level holds the wider gaussian: [`Self::frosted`] when the
    /// frost has none.
    wide: usize,
}

pub(crate) struct Level {
    pub(crate) fb: glow::Framebuffer,
    pub(crate) texture: glow::Texture,
    pub(crate) size: [i32; 2],
}

/// What a blurred picture depends on. `opacity` and the rectangle the
/// item has do not change it.
struct Key {
    op: Arc<BackdropOp>,
    to_screen: Affine,
    ppp: f32,
    beneath: u64,
    /// The device pixels taken, cut to the target: a resized window
    /// changes it.
    captured: Rect,
    /// Whether it was taken from a blend group's layer.
    grouped: bool,
}

impl Key {
    fn of(paint: &BackdropPaint, captured: Rect, grouped: bool) -> Self {
        Self {
            op: Arc::clone(&paint.op),
            to_screen: paint.to_screen,
            ppp: paint.ppp,
            beneath: paint.beneath,
            captured,
            grouped,
        }
    }

    /// `beneath` stands only for what was drawn on the screen before the
    /// node. A group's layer holds the group's own drawing, which another
    /// group, or a framebuffer a later group reuses, holds differently
    /// under the same `beneath`: a picture taken from a layer, or wanted
    /// from one, is taken again.
    fn holds_for(&self, paint: &BackdropPaint, captured: Rect, grouped: bool) -> bool {
        !self.grouped
            && !grouped
            && (Arc::ptr_eq(&self.op, &paint.op) || *self.op == *paint.op)
            && self.to_screen == paint.to_screen
            && self.ppp == paint.ppp
            && self.beneath == paint.beneath
            && self.captured == captured
    }
}

/// Follows the blend groups of a frame's shapes, in paint order.
#[derive(Default)]
struct Groups(usize);

impl Groups {
    /// Steps past `shape`: whether a backdrop there draws into a group's
    /// layer rather than the screen.
    fn grouped(&mut self, shape: &ClippedShape) -> bool {
        if let Shape::Callback(cb) = &shape.shape
            && let Some(b) = cb.callback.downcast_ref::<BlendPaint>()
        {
            // Every beginning has its end, a group handed over in parts
            // too, so the count balances.
            self.0 = if b.end {
                self.0.saturating_sub(1)
            } else {
                self.0 + 1
            };
        }
        self.0 > 0
    }
}

/// The device pixels a backdrop reads on a target of `px`, or none when
/// it reads nothing of it.
fn captured(paint: &BackdropPaint, [w, h]: [u32; 2]) -> Option<Rect> {
    let cut = paint
        .sample_px()
        .intersect(Rect::new(0.0, 0.0, f64::from(w), f64::from(h)));
    (cut.width() >= 1.0 && cut.height() >= 1.0).then_some(cut)
}

/// The sizes of the capture and of each halving after it.
fn level_sizes(captured: [i32; 2], levels: u32) -> Vec<[i32; 2]> {
    let mut sizes = vec![captured];
    let [mut w, mut h] = captured;
    for _ in 0..levels {
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
        sizes.push([w, h]);
    }
    sizes
}

fn painted(shape: &ClippedShape) -> Option<&BackdropPaint> {
    let Shape::Callback(cb) = &shape.shape else {
        return None;
    };
    if !shape.clip_rect.intersect(cb.rect).is_positive() {
        return None;
    }
    cb.callback.downcast_ref::<BackdropPaint>()
}

impl Backdrops {
    /// Where the frame of `shapes` must draw all that lies beneath, in
    /// points: the region each backdrop reads whose blurred picture is
    /// due, with where it paints. Elsewhere a partial frame leaves last
    /// frame's pixels, the glass among them, which a capture must not
    /// read.
    pub(crate) fn to_capture(
        &self,
        shapes: &[ClippedShape],
        px: [u32; 2],
        pixels_per_point: f32,
    ) -> Vec<egui::Rect> {
        let cache = crate::lock(&self.0);
        if matches!(cache.programs, Linking::Failed) {
            return Vec::new();
        }
        let target = Rect::new(0.0, 0.0, f64::from(px[0]), f64::from(px[1]));
        let ppp = f64::from(pixels_per_point.max(f32::MIN_POSITIVE));
        let mut groups = Groups::default();
        shapes
            .iter()
            .filter_map(|shape| {
                let grouped = groups.grouped(shape);
                painted(shape).map(|paint| (paint, grouped))
            })
            .filter_map(|(paint, grouped)| {
                let captured = captured(paint, px)?;
                let kept = cache
                    .nodes
                    .get(&paint.node)
                    .is_some_and(|e| e.key.holds_for(paint, captured, grouped));
                if kept {
                    return None;
                }
                let r = captured.union(paint.paint_px().intersect(target));
                Some(egui::Rect::from_min_max(
                    egui::pos2((r.x0 / ppp) as f32, (r.y0 / ppp) as f32),
                    egui::pos2((r.x1 / ppp) as f32, (r.y1 / ppp) as f32),
                ))
            })
            .collect()
    }

    /// Notes the backdrops a whole frame shows: the pictures of the
    /// others go at the next [`Backdrops::sweep`].
    pub(crate) fn shown(&self, shapes: &[ClippedShape]) {
        let mut cache = crate::lock(&self.0);
        if cache.nodes.is_empty() {
            return;
        }
        let shown: HashSet<NodeId> = shapes
            .iter()
            .filter_map(|s| {
                let Shape::Callback(cb) = &s.shape else {
                    return None;
                };
                cb.callback.downcast_ref::<BackdropPaint>().map(|p| p.node)
            })
            .collect();
        let gone: Vec<NodeId> = cache
            .nodes
            .keys()
            .filter(|n| !shown.contains(n))
            .copied()
            .collect();
        for node in gone {
            if let Some(e) = cache.nodes.remove(&node) {
                cache.dead.push(e);
            }
        }
    }

    /// Deletes the pictures of backdrops no longer drawn, while `gl` is
    /// current.
    pub(crate) fn sweep(&self, gl: &glow::Context) {
        let mut cache = crate::lock(&self.0);
        for e in std::mem::take(&mut cache.dead) {
            // SAFETY: the caller made the context current.
            unsafe { delete_levels(gl, &e.levels) };
        }
    }

    /// Gives memory back, while `gl` is current: the halvings, which only
    /// a new capture needs, and under critical pressure every picture,
    /// taken again when next drawn.
    pub(crate) fn trim(&self, gl: &glow::Context, level: MemoryPressure) {
        self.sweep(gl);
        let mut cache = crate::lock(&self.0);
        match level {
            MemoryPressure::Moderate => {
                for e in cache.nodes.values_mut() {
                    // The capture and the blurred pictures stay, which may
                    // be one level.
                    if e.levels.is_empty() {
                        continue;
                    }
                    let mut kept = Vec::new();
                    let index =
                        |i: usize, kept: &mut Vec<usize>| match kept.iter().position(|&k| k == i) {
                            Some(at) => at,
                            None => {
                                kept.push(i);
                                kept.len() - 1
                            }
                        };
                    index(0, &mut kept);
                    let frosted = index(e.frosted, &mut kept);
                    let wide = index(e.wide, &mut kept);
                    let mut all: Vec<Option<Level>> = e.levels.drain(..).map(Some).collect();
                    e.levels = kept
                        .iter()
                        .map(|&i| all[i].take().expect("kept once"))
                        .collect();
                    let dropped: Vec<Level> = all.into_iter().flatten().collect();
                    // SAFETY: as above.
                    unsafe { delete_levels(gl, &dropped) };
                    (e.frosted, e.wide) = (frosted, wide);
                }
            }
            MemoryPressure::Critical => {
                for e in std::mem::take(&mut cache.nodes).into_values() {
                    // SAFETY: as above.
                    unsafe { delete_levels(gl, &e.levels) };
                }
            }
        }
    }

    /// Deletes everything, while the painter's context is current.
    pub(crate) fn destroy(&self, gl: &glow::Context) {
        self.sweep(gl);
        let mut cache = crate::lock(&self.0);
        let cache = std::mem::take(&mut *cache);
        // SAFETY: the caller made the context current.
        unsafe {
            for e in cache.nodes.into_values() {
                delete_levels(gl, &e.levels);
            }
            if let Linking::Linked(l) = cache.programs {
                for p in [l.down, l.up, l.glass] {
                    gl.delete_program(p);
                }
                gl.delete_vertex_array(l.vao);
                gl.delete_sampler(l.sampler);
                for b in l.ubos {
                    gl.delete_buffer(b);
                }
            }
        }
    }
}

/// A backdrop callback the mesh painter runs itself, in paint order.
pub(crate) struct Glassed {
    backdrops: Backdrops,
    paint: Arc<BackdropPaint>,
    /// Whether it draws into a blend group's layer.
    grouped: bool,
}

impl Glassed {
    /// Draws the backdrop. The mesh painter set the scissor of its clip;
    /// the rest of its state it sets again after.
    pub(crate) fn call(&self, info: &PaintCallbackInfo, painter: &egui_glow::Painter) {
        let mut cache = crate::lock(&self.backdrops.0);
        // SAFETY: the mesh painter runs callbacks with its context current.
        unsafe { draw(&mut cache, &self.paint, self.grouped, info, painter.gl()) };
    }
}

/// Turns every backdrop callback of `shapes` into one the GL painter runs.
pub(crate) fn backdrops(backdrops: &Backdrops, shapes: &mut [ClippedShape]) {
    let mut groups = Groups::default();
    for shape in shapes {
        let grouped = groups.grouped(shape);
        let Shape::Callback(cb) = &mut shape.shape else {
            continue;
        };
        let Ok(paint) = Arc::clone(&cb.callback).downcast::<BackdropPaint>() else {
            continue;
        };
        cb.callback = Arc::new(Glassed {
            backdrops: backdrops.clone(),
            paint,
            grouped,
        });
    }
}

/// Whether GL can run the backdrop's passes: the shaders are GLSL ES 3.00
/// or GLSL 3.30, and the capture is a framebuffer blit.
pub(crate) fn supported(gl: &glow::Context) -> bool {
    let v = gl.version();
    if v.is_embedded {
        v.major >= 3
    } else {
        (v.major, v.minor) >= (3, 3)
    }
}

unsafe fn draw(
    cache: &mut Cache,
    paint: &BackdropPaint,
    grouped: bool,
    info: &PaintCallbackInfo,
    gl: &Arc<glow::Context>,
) {
    let gl: &glow::Context = gl;
    let Cache {
        programs,
        nodes,
        dead,
    } = cache;
    // SAFETY: the caller's context is current.
    unsafe {
        for e in dead.drain(..) {
            delete_levels(gl, &e.levels);
        }
    }
    if matches!(programs, Linking::NotYet) {
        // SAFETY: as above.
        *programs = match unsafe { link_all(gl) } {
            Ok(l) => Linking::Linked(l),
            Err(e) => {
                eprintln!("BackdropEffect: the GL painter draws no backdrops: {e}");
                Linking::Failed
            }
        };
    }
    let Linking::Linked(linked) = programs else {
        return;
    };
    let px = info.screen_size_px;
    let Some(captured) = captured(paint, px) else {
        return;
    };
    // SAFETY: as above. What is bound is set back before the return.
    unsafe {
        let drawn_into = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
        let read_from = gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING);
        let fresh = nodes
            .get(&paint.node)
            .is_some_and(|e| e.key.holds_for(paint, captured, grouped));
        if !fresh {
            let mut levels = nodes
                .remove(&paint.node)
                .map(|e| e.levels)
                .unwrap_or_default();
            let plan = paint.blur_plan();
            let tail = paint.tail_plan();
            let tail_levels = tail.map_or(0, |t| t.levels);
            let size = [captured.width() as i32, captured.height() as i32];
            let mut sizes = level_sizes(size, plan.levels.max(tail_levels));
            // Only a material that shows the sharp picture pays for a
            // second full-size picture.
            let frosted = if plan.levels > 0 && paint.op.material.clarity > 0.0 {
                sizes.push(size);
                sizes.len() - 1
            } else {
                0
            };
            let wide = if tail.is_some() {
                sizes.push(size);
                sizes.len() - 1
            } else {
                frosted
            };
            let ok = fit_levels(gl, &mut levels, &sizes) && {
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, drawn_into);
                capture(gl, &levels[0], captured, px[1] as i32);
                // The wider gaussian first: the other may draw over the
                // capture.
                if let Some(t) = tail {
                    blur(
                        gl,
                        linked,
                        &levels[..=t.levels as usize],
                        &levels[wide],
                        t.offset,
                    );
                }
                blur(
                    gl,
                    linked,
                    &levels[..=plan.levels as usize],
                    &levels[frosted],
                    plan.offset,
                );
                true
            };
            if !ok {
                delete_levels(gl, &levels);
                levels.clear();
            }
            nodes.insert(
                paint.node,
                Entry {
                    key: Key::of(paint, captured, grouped),
                    levels,
                    frosted,
                    wide,
                },
            );
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, drawn_into);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, read_from);
            gl.enable(glow::SCISSOR_TEST);
        }
        let Some(e) = nodes.get(&paint.node).filter(|e| !e.levels.is_empty()) else {
            unbind(gl);
            return;
        };
        let pictures = [
            e.levels[e.frosted].texture,
            e.levels[0].texture,
            e.levels[e.wide].texture,
        ];
        glass(gl, linked, paint, pictures, captured, px);
        unbind(gl);
    }
}

/// Copies `captured` (device pixels, rows from the top) of the read
/// framebuffer into `level`, row 0 at its top: the window's rows count
/// from its foot, so the copy is flipped.
unsafe fn capture(gl: &glow::Context, level: &Level, captured: Rect, target_h: i32) {
    let (x0, y0, x1, y1) = (
        captured.x0 as i32,
        captured.y0 as i32,
        captured.x1 as i32,
        captured.y1 as i32,
    );
    let [w, h] = level.size;
    // SAFETY: the caller's context is current, the read framebuffer bound.
    unsafe {
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(level.fb));
        // A blit is cut by the scissor, which is the clip of the callback.
        gl.disable(glow::SCISSOR_TEST);
        gl.blit_framebuffer(
            x0,
            target_h - y1,
            x1,
            target_h - y0,
            0,
            h,
            w,
            0,
            glow::COLOR_BUFFER_BIT,
            glow::NEAREST,
        );
    }
}

/// The dual filter over `levels`, the capture and its halvings: down into
/// each halving, then up again, the last doubling into `into` (the
/// capture itself, or a level of its own that leaves it sharp).
unsafe fn blur(gl: &glow::Context, linked: &Linked, levels: &[Level], into: &Level, offset: f32) {
    let n = levels.len().saturating_sub(1);
    if n == 0 {
        return;
    }
    // SAFETY: the caller's context is current.
    unsafe {
        gl.disable(glow::BLEND);
        gl.disable(glow::SCISSOR_TEST);
        gl.disable(glow::CULL_FACE);
        gl.bind_vertex_array(Some(linked.vao));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_sampler(0, Some(linked.sampler));
        let pass = |program: glow::Program, from: &Level, to: &Level| {
            let [w, h] = to.size;
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(to.fb));
            gl.viewport(0, 0, w, h);
            gl.use_program(Some(program));
            let u = ljos_render::blur_pass_uniforms(w as u32, h as u32, offset);
            write_ubo(gl, linked.ubos[0], 0, &floats(&u));
            gl.bind_texture(glow::TEXTURE_2D, Some(from.texture));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        };
        for i in 1..=n {
            pass(linked.down, &levels[i - 1], &levels[i]);
        }
        for i in (2..=n).rev() {
            pass(linked.up, &levels[i], &levels[i - 1]);
        }
        pass(linked.up, &levels[1], into);
    }
}

/// The composite, over the whole of the target so its device pixels are
/// those of the uniforms, cut by the callback's scissor. `pictures` are
/// the blurred picture, the sharp one and the wider gaussian, on texture
/// units 0, 1 and 2.
unsafe fn glass(
    gl: &glow::Context,
    linked: &Linked,
    paint: &BackdropPaint,
    pictures: [glow::Texture; 3],
    captured: Rect,
    [w, h]: [u32; 2],
) {
    // SAFETY: the caller's context is current, the target bound.
    unsafe {
        gl.viewport(0, 0, w as i32, h as i32);
        gl.disable(glow::CULL_FACE);
        gl.enable(glow::BLEND);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(linked.glass));
        gl.uniform_1_f32(linked.target_height.as_ref(), h as f32);
        write_ubo(gl, linked.ubos[1], 0, &paint.uniforms(captured));
        let quad = ljos_render::quad_uniforms(paint.paint_px(), (w, h));
        write_ubo(gl, linked.ubos[2], 1, &floats(&quad));
        for (unit, texture) in pictures.into_iter().enumerate() {
            gl.active_texture(glow::TEXTURE0 + unit as u32);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.bind_sampler(unit as u32, Some(linked.sampler));
        }
        gl.active_texture(glow::TEXTURE0);
        gl.bind_vertex_array(Some(linked.vao));
        gl.draw_arrays(glow::TRIANGLES, 0, 6);
    }
}

/// Leaves unbound what the mesh painter does not set again.
unsafe fn unbind(gl: &glow::Context) {
    // SAFETY: the caller's context is current.
    unsafe {
        for unit in [2, 1] {
            gl.active_texture(glow::TEXTURE0 + unit);
            gl.bind_sampler(unit, None);
            gl.bind_texture(glow::TEXTURE_2D, None);
        }
        gl.active_texture(glow::TEXTURE0);
        gl.bind_sampler(0, None);
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.bind_buffer_base(glow::UNIFORM_BUFFER, 0, None);
        gl.bind_buffer_base(glow::UNIFORM_BUFFER, 1, None);
        gl.bind_buffer(glow::UNIFORM_BUFFER, None);
        // Without a vertex array of its own the mesh painter's attributes
        // would go into this one.
        gl.bind_vertex_array(None);
    }
}

unsafe fn write_ubo(gl: &glow::Context, ubo: glow::Buffer, slot: u32, bytes: &[u8]) {
    // SAFETY: the caller's context is current.
    unsafe {
        gl.bind_buffer(glow::UNIFORM_BUFFER, Some(ubo));
        gl.buffer_data_u8_slice(glow::UNIFORM_BUFFER, bytes, glow::STREAM_DRAW);
        gl.bind_buffer_base(glow::UNIFORM_BUFFER, slot, Some(ubo));
    }
}

fn floats(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

/// Makes `levels` the pictures of `sizes`, keeping those already that
/// size. False when GL cannot draw into one.
unsafe fn fit_levels(gl: &glow::Context, levels: &mut Vec<Level>, sizes: &[[i32; 2]]) -> bool {
    // SAFETY: the caller's context is current.
    unsafe {
        if levels.len() > sizes.len() {
            delete_levels(gl, &levels[sizes.len()..]);
            levels.truncate(sizes.len());
        }
        for (i, &size) in sizes.iter().enumerate() {
            if levels.get(i).is_some_and(|l| l.size == size) {
                continue;
            }
            let Some(made) = level(gl, size) else {
                return false;
            };
            if i < levels.len() {
                let old = std::mem::replace(&mut levels[i], made);
                delete_levels(gl, std::slice::from_ref(&old));
            } else {
                levels.push(made);
            }
        }
        true
    }
}

/// A framebuffer drawing into a picture of `size`, or none when GL cannot
/// make or draw into one. It leaves the framebuffer bound for drawing.
pub(crate) unsafe fn level(gl: &glow::Context, [w, h]: [i32; 2]) -> Option<Level> {
    // SAFETY: the caller's context is current.
    unsafe {
        let texture = gl.create_texture().ok()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            w,
            h,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        // The sampler object decides how it is read; these make the
        // texture complete without mipmaps whatever is bound.
        for (what, how) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, what, how as i32);
        }
        gl.bind_texture(glow::TEXTURE_2D, None);
        let Ok(fb) = gl.create_framebuffer() else {
            gl.delete_texture(texture);
            return None;
        };
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(fb));
        gl.framebuffer_texture_2d(
            glow::DRAW_FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        if gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(fb);
            gl.delete_texture(texture);
            return None;
        }
        Some(Level {
            fb,
            texture,
            size: [w, h],
        })
    }
}

pub(crate) unsafe fn delete_levels(gl: &glow::Context, levels: &[Level]) {
    // SAFETY: the caller's context is current.
    unsafe {
        for l in levels {
            gl.delete_framebuffer(l.fb);
            gl.delete_texture(l.texture);
        }
    }
}

// ---------------------------------------------------------------------------
// The programs.

/// The GLSL of one program and how its resources are bound.
#[derive(Debug)]
pub(crate) struct Text {
    pub(crate) vertex: String,
    pub(crate) fragment: String,
    /// Each uniform block's name and the buffer binding it takes.
    pub(crate) blocks: Vec<(String, u32)>,
    /// The combined samplers and the texture unit each reads.
    pub(crate) samplers: Vec<(String, u32)>,
}

/// The GLSL version GL runs: ES 3.00 on GLES, 3.30 on desktop GL, as the
/// `ShaderEffect` programs do.
fn version(es: bool) -> glsl::Version {
    if es {
        glsl::Version::Embedded {
            version: 300,
            is_webgl: false,
        }
    } else {
        glsl::Version::Desktop(330)
    }
}

/// The WGSL `source` parsed and validated, as ljos_render's shader test
/// does.
pub(crate) fn parse(source: &str) -> Result<(naga::Module, naga::valid::ModuleInfo), String> {
    let module = naga::front::wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .map_err(|e| e.emit_to_string(source))?;
    Ok((module, info))
}

/// One entry point in GLSL. `flip` is naga's own move from wgpu's clip
/// space to GL's, which turns the picture upside down in GL's rows: what
/// keeps a picture drawn into a texture in wgpu's order.
pub(crate) fn write(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    stage: naga::ShaderStage,
    entry: &str,
    es: bool,
    flip: bool,
) -> Result<(String, glsl::ReflectionInfo), String> {
    let options = glsl::Options {
        version: version(es),
        writer_flags: if flip {
            glsl::WriterFlags::ADJUST_COORDINATE_SPACE
        } else {
            glsl::WriterFlags::empty()
        },
        ..Default::default()
    };
    let pipeline = glsl::PipelineOptions {
        shader_stage: stage,
        entry_point: entry.into(),
        multiview: None,
    };
    let mut out = String::new();
    let reflection = glsl::Writer::new(
        &mut out,
        module,
        info,
        &options,
        &pipeline,
        naga::proc::BoundsCheckPolicies::default(),
    )
    .and_then(|mut w| w.write())
    .map_err(|e| format!("{entry}: {e}"))?;
    Ok((out, reflection))
}

/// A program's uniform blocks with the buffer binding each takes, and its
/// samplers with their texture units: what [`Text`] keeps as `blocks` and
/// `samplers`.
pub(crate) type Bound = (Vec<(String, u32)>, Vec<(String, u32)>);

/// What the shaders read: `uniforms` are the WGSL bindings of the uniform
/// blocks, in the order of the buffer bindings they take, and `textures`
/// those of the textures, in the order of the units they are read from.
pub(crate) fn bound(
    module: &naga::Module,
    reflections: &[&glsl::ReflectionInfo],
    uniforms: &[u32],
    textures: &[u32],
) -> Result<Bound, String> {
    let mut blocks = Vec::new();
    let mut samplers = Vec::new();
    for r in reflections {
        for (&handle, name) in &r.uniforms {
            let binding = module.global_variables[handle]
                .binding
                .as_ref()
                .map(|b| b.binding);
            let slot = uniforms
                .iter()
                .position(|&u| Some(u) == binding)
                .ok_or_else(|| format!("{name}: a uniform block of no known binding"))?;
            blocks.push((name.clone(), slot as u32));
        }
        for (name, mapping) in &r.texture_mapping {
            let binding = module.global_variables[mapping.texture]
                .binding
                .as_ref()
                .map(|b| b.binding);
            let unit = textures
                .iter()
                .position(|&t| Some(t) == binding)
                .ok_or_else(|| format!("{name}: a texture of no known binding"))?;
            if !samplers.iter().any(|(n, _)| n == name) {
                samplers.push((name.clone(), unit as u32));
            }
        }
    }
    Ok((blocks, samplers))
}

/// The blur's two programs: `vs_main` with `fs_down`, and with `fs_up`.
/// Both draw into the blur's pictures, so both are flipped.
fn blur_text(es: bool) -> Result<[Text; 2], String> {
    let (module, info) = parse(ljos_render::BLUR_WGSL)?;
    let (vertex, vr) = write(
        &module,
        &info,
        naga::ShaderStage::Vertex,
        "vs_main",
        es,
        true,
    )?;
    let program = |entry: &str| -> Result<Text, String> {
        let (fragment, fr) = write(&module, &info, naga::ShaderStage::Fragment, entry, es, true)?;
        let (blocks, samplers) = bound(&module, &[&vr, &fr], &[0], &[1])?;
        Ok(Text {
            vertex: vertex.clone(),
            fragment,
            blocks,
            samplers,
        })
    };
    Ok([program("fs_down")?, program("fs_up")?])
}

/// The glass: drawn onto the target, so not flipped, and told where its
/// pixel is from the top ([`from_top`]). `glass` takes buffer binding 0
/// and `quad` 1.
fn glass_text(es: bool) -> Result<Text, String> {
    let (module, info) = parse(ljos_render::GLASS_WGSL)?;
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
    let (blocks, samplers) = bound(&module, &[&vr, &fr], &[0, 3], &[1, 4, 5])?;
    Ok(Text {
        vertex,
        fragment: from_top(&fragment),
        blocks,
        samplers,
    })
}

/// The uniform the glass is told the target's height by.
const TARGET_HEIGHT: &str = "ljos_target_height";

/// `fragment` with `gl_FragCoord` counted from the target's top, as WGSL's
/// `@builtin(position)` is: pixel centres, so `height - y` is exact.
fn from_top(fragment: &str) -> String {
    let flipped =
        format!("vec4(gl_FragCoord.x, {TARGET_HEIGHT} - gl_FragCoord.y, gl_FragCoord.zw)");
    let body = fragment.replace("gl_FragCoord", &flipped);
    // `highp` is allowed by GLSL 3.30 and needed before ES's default
    // precision is declared.
    let declared = format!("uniform highp float {TARGET_HEIGHT};\n");
    let mut at = 0;
    for line in body.split_inclusive('\n') {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with("precision ") {
            at += line.len();
        } else {
            break;
        }
    }
    let mut out = String::with_capacity(body.len() + declared.len());
    out.push_str(&body[..at]);
    out.push_str(&declared);
    out.push_str(&body[at..]);
    out
}

unsafe fn link_all(gl: &glow::Context) -> Result<Linked, String> {
    let es = gl.version().is_embedded;
    if !supported(gl) {
        return Err("it needs GL 3.3 or GLES 3.0".into());
    }
    let [down, up] = blur_text(es)?;
    let glass = glass_text(es)?;
    // SAFETY: the caller's context is current.
    unsafe {
        let down = link(gl, &down)?;
        let up = link(gl, &up).inspect_err(|_| gl.delete_program(down))?;
        let glass_p = link(gl, &glass).inspect_err(|_| {
            gl.delete_program(down);
            gl.delete_program(up);
        })?;
        let target_height = gl.get_uniform_location(glass_p, TARGET_HEIGHT);
        // A failed link is never tried again (`Linking::Failed`), so what
        // was made before a failure is deleted here or held for the
        // context's life: glow's handles free nothing when dropped.
        let forget = |vao: Option<glow::VertexArray>,
                      sampler: Option<glow::Sampler>,
                      ubos: &[glow::Buffer]| {
            for &b in ubos {
                gl.delete_buffer(b);
            }
            if let Some(s) = sampler {
                gl.delete_sampler(s);
            }
            if let Some(v) = vao {
                gl.delete_vertex_array(v);
            }
            for p in [down, up, glass_p] {
                gl.delete_program(p);
            }
        };
        let vao = gl
            .create_vertex_array()
            .inspect_err(|_| forget(None, None, &[]))?;
        let sampler = gl
            .create_sampler()
            .inspect_err(|_| forget(Some(vao), None, &[]))?;
        for (what, how) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.sampler_parameter_i32(sampler, what, how as i32);
        }
        let b0 = gl
            .create_buffer()
            .inspect_err(|_| forget(Some(vao), Some(sampler), &[]))?;
        let b1 = gl
            .create_buffer()
            .inspect_err(|_| forget(Some(vao), Some(sampler), &[b0]))?;
        let b2 = gl
            .create_buffer()
            .inspect_err(|_| forget(Some(vao), Some(sampler), &[b0, b1]))?;
        let ubos = [b0, b1, b2];
        Ok(Linked {
            down,
            up,
            glass: glass_p,
            target_height,
            vao,
            sampler,
            ubos,
        })
    }
}

pub(crate) unsafe fn link(gl: &glow::Context, text: &Text) -> Result<glow::Program, String> {
    // SAFETY: the caller's context is current.
    unsafe {
        let p = gl.create_program()?;
        let mut shaders = Vec::new();
        for (kind, source) in [
            (glow::VERTEX_SHADER, &text.vertex),
            (glow::FRAGMENT_SHADER, &text.fragment),
        ] {
            // glow's handles have no Drop: every way out frees what this
            // made, as `link_all` does one level up.
            let s = match gl.create_shader(kind) {
                Ok(s) => s,
                Err(e) => {
                    for s in shaders {
                        gl.delete_shader(s);
                    }
                    gl.delete_program(p);
                    return Err(e);
                }
            };
            gl.shader_source(s, source);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                let log = gl.get_shader_info_log(s);
                gl.delete_shader(s);
                for s in shaders {
                    gl.delete_shader(s);
                }
                gl.delete_program(p);
                return Err(log);
            }
            gl.attach_shader(p, s);
            shaders.push(s);
        }
        gl.link_program(p);
        for s in shaders {
            gl.detach_shader(p, s);
            gl.delete_shader(s);
        }
        if !gl.get_program_link_status(p) {
            let log = gl.get_program_info_log(p);
            gl.delete_program(p);
            return Err(log);
        }
        // ES 3.00 and GLSL 3.30 have no `binding` layout: blocks and
        // samplers are bound here. The names are the ones naga wrote into
        // this program's text (`every_bound_block_is_in_its_programs_text`),
        // so one the driver does not know is a block it dropped as unread,
        // whose binding nothing reads.
        for (name, slot) in &text.blocks {
            if let Some(i) = gl.get_uniform_block_index(p, name) {
                gl.uniform_block_binding(p, i, *slot);
            }
        }
        gl.use_program(Some(p));
        for (name, unit) in &text.samplers {
            if let Some(at) = gl.get_uniform_location(p, name) {
                gl.uniform_1_i32(Some(&at), *unit as i32);
            }
        }
        gl.use_program(None);
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ljos_render::{BackdropShape, Material};

    fn paint(beneath: u64) -> BackdropPaint {
        let op = BackdropOp::single(
            BackdropShape::rounded(Rect::new(10.0, 10.0, 110.0, 60.0), 12.0),
            Material::default(),
        );
        BackdropPaint {
            op: Arc::new(op),
            rect: Rect::new(10.0, 10.0, 110.0, 60.0),
            to_screen: Affine::IDENTITY,
            opacity: 1.0,
            ppp: 2.0,
            beneath,
            node: NodeId::default(),
        }
    }

    #[test]
    fn a_picture_holds_while_what_lies_beneath_is_the_same() {
        let p = paint(1);
        let c = captured(&p, [800, 600]).expect("on the target");
        let key = Key::of(&p, c, false);
        assert!(key.holds_for(&paint(1), c, false));
        assert!(
            !key.holds_for(&paint(2), c, false),
            "what lies beneath changed"
        );
        let mut moved = paint(1);
        moved.to_screen = Affine::translate((1.0, 0.0));
        assert!(!key.holds_for(&moved, c, false));
        let mut finer = paint(1);
        finer.ppp = 3.0;
        assert!(!key.holds_for(&finer, c, false));
        let mut faded = paint(1);
        faded.opacity = 0.5;
        assert!(
            key.holds_for(&faded, c, false),
            "opacity is the glass's, not the blur's"
        );
        let smaller = Rect::new(c.x0, c.y0, c.x1 - 1.0, c.y1);
        assert!(
            !key.holds_for(&p, smaller, false),
            "the window was resized under it"
        );
    }

    #[test]
    fn a_picture_from_a_group_s_layer_is_taken_again() {
        let p = paint(1);
        let c = captured(&p, [800, 600]).expect("on the target");
        // From the screen into a group, as the same node and `beneath`.
        assert!(!Key::of(&p, c, false).holds_for(&p, c, true));
        // Another group as deep, or the same one drawn again.
        assert!(!Key::of(&p, c, true).holds_for(&p, c, true));
        // Out of a group onto the screen.
        assert!(!Key::of(&p, c, true).holds_for(&p, c, false));
    }

    #[test]
    fn a_backdrop_between_a_group_s_markers_draws_into_its_layer() {
        let marker = |end| {
            ClippedShape::new(
                egui::Rect::EVERYTHING,
                Shape::Callback(egui::PaintCallback {
                    rect: egui::Rect::EVERYTHING,
                    callback: Arc::new(BlendPaint {
                        mode: ljos_render::BlendMode::Multiply,
                        end,
                        rect: egui::Rect::EVERYTHING,
                    }),
                }),
            )
        };
        let other = ClippedShape::new(egui::Rect::EVERYTHING, Shape::Noop);
        let shapes = [
            other.clone(),
            marker(false),
            other.clone(),
            marker(false),
            other.clone(),
            marker(true),
            other.clone(),
            marker(true),
            other,
        ];
        let mut groups = Groups::default();
        let grouped: Vec<bool> = shapes.iter().map(|s| groups.grouped(s)).collect();
        assert_eq!(
            grouped,
            [false, true, true, true, true, true, true, false, false]
        );
    }

    #[test]
    fn what_is_taken_is_cut_to_the_target() {
        let p = paint(1);
        let c = captured(&p, [100, 60]).expect("partly on the target");
        assert_eq!((c.x0.max(0.0), c.y0.max(0.0)), (c.x0, c.y0));
        assert!(c.x1 <= 100.0 && c.y1 <= 60.0);
        let mut away = paint(1);
        away.to_screen = Affine::translate((5000.0, 0.0));
        assert_eq!(captured(&away, [100, 60]), None);
    }

    #[test]
    fn each_level_halves_the_one_before_down_to_a_pixel() {
        assert_eq!(level_sizes([10, 3], 0), vec![[10, 3]]);
        assert_eq!(
            level_sizes([10, 3], 3),
            vec![[10, 3], [5, 1], [2, 1], [1, 1]]
        );
    }

    #[test]
    fn every_bound_block_is_in_its_programs_text() {
        for es in [false, true] {
            let [down, up] = blur_text(es).expect("the blur's GLSL");
            for text in [down, up, glass_text(es).expect("the glass's GLSL")] {
                assert!(!text.blocks.is_empty(), "es {es}: no uniform blocks");
                for (name, _) in &text.blocks {
                    assert!(
                        text.vertex.contains(name.as_str())
                            || text.fragment.contains(name.as_str()),
                        "es {es}: block {name} is in neither shader's text"
                    );
                }
            }
        }
    }

    #[test]
    fn the_glass_counts_rows_from_the_top() {
        let es = "#version 300 es\n\nprecision highp float;\nprecision highp int;\n\nstruct V { vec4 position; };\nvoid main() {\n    V v = V(gl_FragCoord);\n}\n";
        let out = from_top(es);
        let declared = out
            .find("uniform highp float ljos_target_height;")
            .expect("declared");
        assert!(declared > out.find("precision highp int;").expect("kept"));
        assert!(declared < out.find("struct V").expect("kept"));
        assert!(out.contains(
            "V(vec4(gl_FragCoord.x, ljos_target_height - gl_FragCoord.y, gl_FragCoord.zw))"
        ));
    }

    #[test]
    fn the_shaders_translate_for_gles_and_desktop_gl() {
        for es in [true, false] {
            let [down, up] = blur_text(es).unwrap_or_else(|e| panic!("blur, es {es}: {e}"));
            for t in [&down, &up] {
                assert_eq!(t.blocks.len(), 1, "{:?}", t.blocks);
                assert_eq!(t.blocks[0].1, 0);
                assert_eq!(t.samplers.len(), 1, "{:?}", t.samplers);
                assert!(t.fragment.contains(&t.blocks[0].0));
                assert!(t.fragment.contains(&t.samplers[0].0));
                assert_eq!(t.samplers[0].1, 0);
            }
            let g = glass_text(es).unwrap_or_else(|e| panic!("glass, es {es}: {e}"));
            let mut slots: Vec<u32> = g.blocks.iter().map(|b| b.1).collect();
            slots.sort_unstable();
            assert_eq!(slots, vec![0, 1], "{:?}", g.blocks);
            // The blurred picture on unit 0, the sharp one on unit 1, the
            // wider gaussian on 2.
            let mut units: Vec<u32> = g.samplers.iter().map(|s| s.1).collect();
            units.sort_unstable();
            assert_eq!(units, vec![0, 1, 2], "{:?}", g.samplers);
            assert!(g.fragment.contains(TARGET_HEIGHT));
            let head = if es {
                "#version 300 es"
            } else {
                "#version 330"
            };
            assert!(g.vertex.starts_with(head) && g.fragment.starts_with(head));
            // Drawn onto the window as B0 placed it: not flipped.
            assert!(!g.vertex.contains("gl_Position.yz = vec2(-gl_Position.y"));
            assert!(down.vertex.contains("gl_Position.yz = vec2(-gl_Position.y"));
        }
    }
}
