//! R: the deterministic reference renderer on vello_cpu.
//!
//! Determinism comes from a fixed SIMD level (`Level::baseline`, chosen at
//! compile time, never by runtime CPU detection), one thread
//! (the `multithreading` feature is not enabled and `num_threads` is 0) and
//! unhinted glyph outlines (shaping happens earlier, in `ljos_text`). Opacity
//! is applied per op (multiplied down), as Qt does, not by grouping a subtree
//! into a layer.
//!
//! A window drawn on the processor uses R too ([`VelloCpuReference::for_screen`]):
//! there it takes the machine's own SIMD level and threads, and draws only
//! the parts of the window that changed ([`VelloCpuReference::render_area`]).
//! The determinism above holds for the reference settings only.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, Rect, RoundedRect, RoundedRectRadii, Shape, Stroke, Vec2};
use vello_cpu::peniko::{
    BlendMode, ColorStop, ColorStops, Compose, Extend, Fill, Gradient, ImageAlphaType,
    ImageQuality, ImageSampler, LinearGradientPosition, Mix,
};
use vello_cpu::{
    Image, ImageSource, Level, PaintType, PixelMetadata, Pixmap, RasterizerSettings, RenderContext,
    RenderMode, RenderSettings, Resources,
};

use crate::backend::{
    EncodeStats, FrameView, MemoryPressure, RenderBackend, RenderError, RgbaImage,
};
use crate::compose::{ClipId, FrameSnapshot, bbox_of};
use crate::damage::PixelRect;
use crate::display_list::{Decorations, DrawOp, GlyphRun, Paint, PathStyle, fill_area};
use crate::glyph::{
    ColorGlyph, ColorGlyphCache, OutlineCache, baseline_snap, is_upright, snap_bar,
};
use crate::image::{ImageBlit, ImageHandle, WeakImage, image_blit, nine_patch_blits};
use crate::rgba::Rgba;

/// `r` rounded out to whole pixels and cut to `within`; `None` when nothing
/// is left.
fn pixel_box(r: Rect, within: Rect) -> Option<Rect> {
    let r = Rect::new(r.x0.floor(), r.y0.floor(), r.x1.ceil(), r.y1.ceil()).intersect(within);
    (r.width() >= 1.0 && r.height() >= 1.0).then_some(r)
}

/// How R draws the unshaped [`DrawOp::Text`], which only egui can lay out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextMode {
    /// Draw nothing.
    #[default]
    Skip,
    /// Draw the layout box at 25 % of the text colour, so tests can see placement.
    Boxes,
}

/// Options for [`VelloCpuReference`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RasterConfig {
    /// Colour the frame is cleared to. Transparent by default.
    pub background: Rgba,
    /// What to draw for an unshaped [`DrawOp::Text`].
    pub text: TextMode,
}

impl Default for RasterConfig {
    fn default() -> Self {
        Self {
            background: Rgba::TRANSPARENT,
            text: TextMode::Skip,
        }
    }
}

/// R backend. Renders a [`FrameSnapshot`] to straight-alpha RGBA8.
pub struct VelloCpuReference {
    config: RasterConfig,
    ctx: Option<RenderContext>,
    /// What draws an area too small to share out, on the calling thread
    /// alone, when `ctx` has workers.
    alone: Option<RenderContext>,
    resources: Resources,
    outlines: OutlineCache,
    /// Colour glyphs (emoji) as pictures, by size.
    colors: ColorGlyphCache,
    /// vello_cpu's own copy of every image drawn (the whole image, or a part
    /// that must be sampled on its own, in each tint it is drawn with),
    /// until the image itself is dropped.
    pixmaps: HashMap<PixmapKey, PixmapEntry>,
    /// SIMD level and threads.
    settings: RenderSettings,
    /// What [`Self::render_area`] draws into, kept for the next part.
    area: Option<Pixmap>,
    /// The 3D views' pictures, read back from the 3D module's device.
    views3d: crate::scene3d::Pictures,
    /// The backdrop pictures the outermost [`Self::backdrops`] has made
    /// so far this frame. See [`Made`].
    made: Option<Made>,
}

/// Backdrop pictures drawn whole by the outermost pass, by item and op
/// index, in device pixels with the outermost `origin`. A picture of what
/// lies beneath a later backdrop draws these as they are: making each
/// again from its own beneath, as that picture's own pass would, costs
/// time exponential in a chain of glass beside glass (48 small glasses
/// in a grid took 14 minutes).
struct Made {
    origin: Vec2,
    glass: HashMap<(usize, usize), (Arc<Pixmap>, Rect)>,
}

/// The most pixels a picture or area has to be drawn on the calling
/// thread alone, with workers to hand. Sharing a part out wakes every
/// worker several times (a broadcast to start, one to finish, a barrier
/// to reset), and an animation that changes a few pixels a frame paid
/// some twenty wakes a frame for it (#834); a part this small draws in
/// well under a millisecond on one thread.
pub const ALONE_PIXELS: u32 = 256 * 256;

/// Device pixels kept around an item's bounds when an area is culled:
/// antialiasing and a snapped baseline reach a little past them.
const CULL_MARGIN: f64 = 2.0;

/// An image's identity, the part of it cut out, and the tint laid on it.
type PixmapKey = (u64, Option<[u32; 4]>, Option<[u8; 4]>);

/// How one blit samples and colours its picture.
#[derive(Clone, Copy)]
struct Look {
    smooth: bool,
    opacity: f32,
    tint: Option<Rgba>,
}

struct PixmapEntry {
    owner: WeakImage,
    pixmap: Arc<Pixmap>,
}

impl std::fmt::Debug for VelloCpuReference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VelloCpuReference")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl Default for VelloCpuReference {
    fn default() -> Self {
        Self::new(RasterConfig::default())
    }
}

fn alpha_color(c: Rgba) -> AlphaColor<Srgb> {
    let [r, g, b, a] = c.to_straight();
    AlphaColor::new([r, g, b, a])
}

fn rounded_rect(rect: Rect, radii: [f32; 4]) -> RoundedRect {
    RoundedRect::from_rect(
        rect,
        RoundedRectRadii::new(
            f64::from(radii[0]),
            f64::from(radii[1]),
            f64::from(radii[2]),
            f64::from(radii[3]),
        ),
    )
}

fn to_paint(paint: &Paint) -> Option<PaintType> {
    match paint {
        Paint::Solid(c) => Some(PaintType::Solid(alpha_color(*c))),
        Paint::LinearGradient(g) => {
            let stops: Vec<ColorStop> = g
                .stops
                .iter()
                .map(|s| ColorStop::from((s.offset, alpha_color(s.color))))
                .collect();
            Some(PaintType::Gradient(Gradient {
                kind: LinearGradientPosition {
                    start: g.start,
                    end: g.end,
                }
                .into(),
                stops: ColorStops::from(stops.as_slice()),
                extend: Extend::Pad,
                ..Default::default()
            }))
        }
        Paint::Image(_) => None,
    }
}

impl VelloCpuReference {
    /// New renderer.
    pub fn new(config: RasterConfig) -> Self {
        Self {
            config,
            ctx: None,
            alone: None,
            resources: Resources::new(),
            outlines: OutlineCache::default(),
            colors: ColorGlyphCache::default(),
            pixmaps: HashMap::new(),
            settings: RenderSettings {
                level: Level::baseline(),
                num_threads: 0,
            },
            area: None,
            views3d: crate::scene3d::Pictures::default(),
            made: None,
        }
    }

    /// R drawing a window instead of a reference picture: with the SIMD
    /// level the processor offers and `threads` workers beside the calling
    /// thread (none without the `threads` feature). Its pictures may differ
    /// from the reference's in the last bit of a channel.
    pub fn for_screen(mut self, threads: u16) -> Self {
        self.settings = RenderSettings {
            level: Level::try_detect().unwrap_or(Level::baseline()),
            num_threads: if cfg!(feature = "threads") {
                threads
            } else {
                0
            },
        };
        self.ctx = None;
        self.alone = None;
        self
    }

    /// Whether a picture or area `width` by `height` pixels is shared out
    /// among the workers, rather than drawn on the calling thread alone.
    pub fn shares_out(&self, width: u16, height: u16) -> bool {
        self.settings.num_threads > 0 && u32::from(width) * u32::from(height) > ALONE_PIXELS
    }

    /// The colour the picture is cleared to from the next render on.
    pub fn set_background(&mut self, background: Rgba) {
        self.config.background = background;
    }

    /// How many 3D views it keeps a read-back picture of.
    pub fn view3d_pictures(&self) -> usize {
        self.views3d.len()
    }

    /// How many image copies R holds (whole images and isolated parts).
    pub fn cached_images(&self) -> usize {
        self.pixmaps.len()
    }

    /// Render at `viewport.size() * scale_factor` physical pixels.
    pub fn render(&mut self, view: &FrameView<'_>) -> Result<RgbaImage, RenderError> {
        let vp = view.snapshot.viewport;
        let w = (vp.width() * f64::from(view.scale_factor)).ceil() as u32;
        let h = (vp.height() * f64::from(view.scale_factor)).ceil() as u32;
        self.render_sized(view, w, h)
    }

    /// Render at an explicit pixel size; `scale_factor` still maps logical to
    /// physical pixels, the viewport origin maps to pixel (0, 0).
    pub fn render_sized(
        &mut self,
        view: &FrameView<'_>,
        width: u32,
        height: u32,
    ) -> Result<RgbaImage, RenderError> {
        let (Ok(w16), Ok(h16)) = (u16::try_from(width), u16::try_from(height)) else {
            return Err(RenderError::BadSize { width, height });
        };
        if w16 == 0 || h16 == 0 {
            return Err(RenderError::BadSize { width, height });
        }
        let mut pixmap = Pixmap::new(w16, h16);
        self.raster(view, Vec2::ZERO, false, &mut pixmap);
        Ok(RgbaImage {
            width,
            height,
            data: pixmap.take_rgba8(ImageAlphaType::Alpha),
        })
    }

    /// Draws only `area`, in device pixels, of the picture [`Self::render`]
    /// draws. Items wholly outside it are passed over, so a small change
    /// costs little however much the window holds. The pixels are
    /// premultiplied RGBA8, `area.width` of them to a row.
    pub fn render_area(
        &mut self,
        view: &FrameView<'_>,
        area: PixelRect,
    ) -> Result<&[u8], RenderError> {
        let (width, height) = (area.width, area.height);
        let (Ok(w16), Ok(h16)) = (u16::try_from(width), u16::try_from(height)) else {
            return Err(RenderError::BadSize { width, height });
        };
        if w16 == 0 || h16 == 0 {
            return Err(RenderError::BadSize { width, height });
        }
        let mut pixmap = match self.area.take() {
            Some(mut p) => {
                p.resize(w16, h16);
                p
            }
            None => Pixmap::new(w16, h16),
        };
        let origin = Vec2::new(f64::from(area.x), f64::from(area.y));
        self.raster(view, origin, true, &mut pixmap);
        Ok(self.area.insert(pixmap).data_as_u8_slice())
    }

    /// Draws the picture whose device pixel `origin` lands on the target's
    /// top left corner, at the target's size.
    fn raster(&mut self, view: &FrameView<'_>, origin: Vec2, cull: bool, target: &mut Pixmap) {
        let (w16, h16) = (target.width(), target.height());
        // With no workers the one context draws everything alone already.
        let alone = self.settings.num_threads > 0 && !self.shares_out(w16, h16);
        let (slot, settings) = if !alone {
            (&mut self.ctx, self.settings)
        } else {
            let alone = RenderSettings {
                num_threads: 0,
                ..self.settings
            };
            (&mut self.alone, alone)
        };
        let mut ctx = match slot.take() {
            Some(mut c) => {
                c.reset_and_resize(w16, h16);
                c
            }
            None => RenderContext::new_with(w16, h16, settings),
        };
        self.draw(&mut ctx, view, origin, cull);
        ctx.flush();
        ctx.render_with(
            target,
            &mut self.resources,
            RasterizerSettings {
                render_mode: RenderMode::OptimizeSpeed,
                ..Default::default()
            },
        );
        if alone {
            self.alone = Some(ctx);
        } else {
            self.ctx = Some(ctx);
        }
    }

    fn draw(&mut self, ctx: &mut RenderContext, view: &FrameView<'_>, origin: Vec2, cull: bool) {
        self.colors.begin_frame();
        let snap = view.snapshot;
        let base = Affine::translate(-origin)
            * Affine::scale(f64::from(view.scale_factor))
            * Affine::translate((-snap.viewport.x0, -snap.viewport.y0));
        let canvas = Rect::new(0.0, 0.0, f64::from(ctx.width()), f64::from(ctx.height()));

        if !self.config.background.is_transparent() {
            ctx.set_transform(Affine::IDENTITY);
            ctx.set_paint(alpha_color(self.config.background));
            ctx.fill_rect(&Rect::new(
                0.0,
                0.0,
                f64::from(ctx.width()),
                f64::from(ctx.height()),
            ));
        }

        // Copies of images nothing holds any more are of no use to anyone.
        self.pixmaps.retain(|_, e| e.owner.is_alive());

        // vello_cpu draws the whole picture at once when it is flushed,
        // so what lies beneath a backdrop cannot be read back half way:
        // each backdrop's picture is made first, from the items before it.
        let mut glass = self.backdrops(view, origin, base, canvas, cull);

        let mut pushed: Vec<ClipId> = Vec::new();
        let mut warned: HashSet<&'static str> = HashSet::new();
        for (index, item) in snap.items.iter().enumerate() {
            let Some(list) = &item.list else { continue };
            let to_device = base * item.world;
            if cull
                && !bbox_of(to_device, list.bounds())
                    .inflate(CULL_MARGIN, CULL_MARGIN)
                    .overlaps(canvas)
            {
                continue;
            }
            self.sync_clips(ctx, snap, &mut pushed, item.clip, base);
            ctx.set_transform(to_device);
            for (k, op) in list.ops().iter().enumerate() {
                if matches!(op, DrawOp::Backdrop { .. }) {
                    if let Some((pixmap, at)) = glass.remove(&(index, k)) {
                        Self::draw_device_pixmap(ctx, pixmap, at);
                        ctx.set_transform(to_device);
                    }
                    continue;
                }
                self.draw_op(ctx, op, item.opacity, to_device, &mut warned);
            }
        }
        for _ in pushed.drain(..) {
            ctx.pop_clip();
        }
        self.views3d.frame_drawn();
        // A part of the picture may leave a view out that is still shown.
        if !cull {
            self.views3d.end_frame();
        }
    }

    /// Every backdrop's picture over the target, by item index and op
    /// index, with the target pixels it covers. Each is drawn from a
    /// picture of the items painted before it, made by drawing them alone
    /// over the region the material reads (a backdrop beneath another is
    /// drawn into that picture the same way). The reference is plain and
    /// slow on purpose: it is what the GPU painters are compared with.
    fn backdrops(
        &mut self,
        view: &FrameView<'_>,
        origin: Vec2,
        base: Affine,
        canvas: Rect,
        cull: bool,
    ) -> HashMap<(usize, usize), (Arc<Pixmap>, Rect)> {
        let snap = view.snapshot;
        let mut out = HashMap::new();
        let outermost = self.made.is_none();
        if outermost {
            self.made = Some(Made {
                origin,
                glass: HashMap::new(),
            });
        }
        // What the material may read: the whole picture, not just the part
        // being drawn, so an area's glass matches the whole frame's.
        let picture = bbox_of(base, snap.viewport);
        for (index, item) in snap.items.iter().enumerate() {
            let Some(list) = &item.list else { continue };
            for (k, op) in list.ops().iter().enumerate() {
                let DrawOp::Backdrop { op: backdrop, .. } = op else {
                    continue;
                };
                if !outermost
                    && let Some(made) = &self.made
                    && let Some((pixmap, at)) = made.glass.get(&(index, k))
                {
                    out.insert(
                        (index, k),
                        (Arc::clone(pixmap), *at + (made.origin - origin)),
                    );
                    continue;
                }
                let to_device = base * item.world;
                let within = if cull { canvas } else { picture.union(canvas) };
                let Some(paint) = pixel_box(bbox_of(to_device, backdrop.bounds()), within) else {
                    continue;
                };
                // A paint box past a pixmap's sides is narrowed to the
                // canvas, which is a pixmap's size already: what lies
                // outside the canvas is never seen.
                let fits = |r: Rect| {
                    u16::try_from(r.width() as u32).is_ok()
                        && u16::try_from(r.height() as u32).is_ok()
                };
                let paint = if fits(paint) {
                    paint
                } else {
                    let Some(seen) = pixel_box(paint, canvas) else {
                        continue;
                    };
                    seen
                };
                let sample = pixel_box(bbox_of(to_device, backdrop.sample_region()), picture);
                let mut beneath = None;
                // A region wider or taller than a pixmap can be is not read:
                // the material then falls back to its opaque colour below,
                // as with nothing beneath, rather than not being drawn.
                if let Some(sample) = sample.filter(|_| backdrop.material.samples())
                    && fits(sample)
                {
                    let (w, h) = (sample.width() as u16, sample.height() as u16);
                    let before = FrameSnapshot {
                        frame: snap.frame,
                        viewport: snap.viewport,
                        items: snap.items[..index].to_vec(),
                        clips: snap.clips.clone(),
                        stats: Default::default(),
                    };
                    let mut pixmap = Pixmap::new(w, h);
                    self.raster(
                        &FrameView::new(&before, view.scale_factor),
                        origin + Vec2::new(sample.x0, sample.y0),
                        true,
                        &mut pixmap,
                    );
                    beneath = Some((pixmap, sample));
                }
                let captured = match &beneath {
                    Some((pixmap, at)) => crate::backdrop::Captured {
                        pixels: pixmap.data_as_u8_slice(),
                        width: u32::from(pixmap.width()),
                        height: u32::from(pixmap.height()),
                        x: at.x0 as i32,
                        y: at.y0 as i32,
                    },
                    None => crate::backdrop::Captured {
                        pixels: &[],
                        width: 0,
                        height: 0,
                        x: 0,
                        y: 0,
                    },
                };
                let place = crate::backdrop::Placement {
                    to_device,
                    captured: beneath.as_ref().map_or(Rect::ZERO, |(_, at)| *at),
                    opacity: item.opacity,
                };
                // With nothing to read the material falls back to its
                // opaque colour.
                let drawn_op = if beneath.is_none() && backdrop.material.samples() {
                    crate::backdrop::opaque_fallback(backdrop)
                } else {
                    Arc::clone(backdrop)
                };
                let (w, h) = (paint.width() as u32, paint.height() as u32);
                let data = crate::backdrop::glass_cpu(
                    &drawn_op,
                    &place,
                    &captured,
                    (paint.x0 as i32, paint.y0 as i32, w, h),
                );
                let meta = PixelMetadata::new(ImageAlphaType::AlphaPremultiplied, true);
                let pixmap = Arc::new(Pixmap::from_parts(data, w as u16, h as u16, meta));
                // Kept for the pictures beneath later backdrops only when
                // drawn whole: those read anywhere in the picture.
                let whole = pixel_box(bbox_of(to_device, backdrop.bounds()), picture)
                    .is_none_or(|all| paint.union(all) == paint);
                if outermost
                    && whole
                    && let Some(made) = &mut self.made
                {
                    made.glass.insert(
                        (index, k),
                        (Arc::clone(&pixmap), paint + (origin - made.origin)),
                    );
                }
                out.insert((index, k), (pixmap, paint));
            }
        }
        if outermost {
            self.made = None;
        }
        out
    }

    /// Draws a premultiplied picture whose pixels are the target's own,
    /// at `at`, inside the clips already pushed.
    fn draw_device_pixmap(ctx: &mut RenderContext, pixmap: Arc<Pixmap>, at: Rect) {
        ctx.set_transform(Affine::IDENTITY);
        ctx.set_paint(Image {
            image: ImageSource::Pixmap(pixmap),
            sampler: ImageSampler {
                x_extend: Extend::Pad,
                y_extend: Extend::Pad,
                quality: ImageQuality::Low,
                alpha: 1.0,
            },
        });
        ctx.set_paint_transform(Affine::translate((at.x0, at.y0)));
        ctx.set_fill_rule(Fill::NonZero);
        ctx.fill_rect(&at);
        ctx.reset_paint_transform();
    }

    /// Make the context's clip stack equal the chain ending at `target`, popping
    /// and pushing only the differing tail.
    fn sync_clips(
        &self,
        ctx: &mut RenderContext,
        snap: &FrameSnapshot,
        pushed: &mut Vec<ClipId>,
        target: Option<ClipId>,
        base: Affine,
    ) {
        let mut chain = Vec::new();
        let mut cur = target;
        while let Some(id) = cur {
            chain.push(id);
            cur = snap.clip(id).parent;
        }
        chain.reverse();
        let common = pushed
            .iter()
            .zip(&chain)
            .take_while(|(a, b)| a == b)
            .count();
        while pushed.len() > common {
            pushed.pop();
            ctx.pop_clip();
        }
        for id in &chain[common..] {
            let c = snap.clip(*id);
            ctx.set_transform(base * c.transform);
            if c.is_rounded() {
                ctx.push_clip_path(&rounded_rect(c.rect, c.radii).to_path(0.1));
            } else {
                ctx.push_clip_rect(&c.rect);
            }
            pushed.push(*id);
        }
    }

    /// Fill a run's outlines, and draw its colour glyphs' pictures. Runs
    /// wholly outside the canvas are skipped, so text scrolled out of view
    /// costs nothing.
    #[allow(clippy::too_many_arguments)]
    fn draw_glyphs(
        &mut self,
        ctx: &mut RenderContext,
        run: &GlyphRun,
        origin: Vec2,
        decorations: &Decorations,
        color: Rgba,
        opacity: f32,
        to_device: Affine,
        warned: &mut HashSet<&'static str>,
    ) {
        // A colour glyph's layers in the text's colour take it unfaded: the
        // picture is faded as a whole, like the others.
        let foreground = color;
        let color = color.with_opacity(opacity);
        let canvas = Rect::new(0.0, 0.0, f64::from(ctx.width()), f64::from(ctx.height()));
        let snapped = Affine::translate((
            0.0,
            baseline_snap(to_device, f64::from(run.baseline) + origin.y),
        )) * to_device;
        let ink = snapped.transform_rect_bbox(run.bounds + origin);
        if ink.overlaps(canvas) {
            let size = f64::from(run.font_size);
            // A colour glyph is drawn at the size it has on the device, so
            // its picture is resampled once, not on every draw.
            let scale = snapped.determinant().abs().sqrt();
            for g in &run.glyphs {
                let at = origin + Vec2::new(f64::from(g.x), f64::from(g.y));
                if let Some(picture) = self.colors.get(run, g.id, size * scale, foreground) {
                    self.draw_color_glyph(ctx, &picture, snapped, at, scale, opacity, warned);
                    continue;
                }
                if color.is_transparent() {
                    continue;
                }
                let Some(outline) = self.outlines.get(run, g.id) else {
                    continue;
                };
                if outline.path.is_empty() {
                    continue;
                }
                ctx.set_paint(alpha_color(color));
                ctx.set_fill_rule(Fill::NonZero);
                ctx.set_transform(snapped * Affine::translate(at) * outline.to_size(run, size));
                ctx.fill_path(&outline.path);
                let smoothing = crate::glyph::smoothing(run, size * scale, color);
                if let Some(width) = outline.stroke_width(run, size * scale, smoothing) {
                    ctx.set_stroke(Stroke::new(width));
                    ctx.stroke_path(&outline.path);
                }
            }
        }
        if !color.is_transparent() {
            ctx.set_paint(alpha_color(color));
            ctx.set_fill_rule(Fill::NonZero);
            for bar in decorations.bars() {
                match snap_bar(to_device, bar + origin) {
                    Some(device) => {
                        ctx.set_transform(Affine::IDENTITY);
                        ctx.fill_rect(&device);
                    }
                    None => {
                        ctx.set_transform(to_device);
                        ctx.fill_rect(&(bar + origin));
                    }
                }
            }
        }
        ctx.set_transform(to_device);
    }

    /// Draws a colour glyph's picture with its origin at `at`. Upright, it
    /// lands on whole device pixels, texel on pixel, as Qt draws them.
    #[allow(clippy::too_many_arguments)]
    fn draw_color_glyph(
        &mut self,
        ctx: &mut RenderContext,
        picture: &ColorGlyph,
        snapped: Affine,
        at: Vec2,
        scale: f64,
        opacity: f32,
        warned: &mut HashSet<&'static str>,
    ) {
        let src = picture.image.rect();
        // Placed on whole pixels only when the picture was made at the
        // size it shows: a scale that differs across and down stretches it.
        let [sx, _, _, sy, _, _] = snapped.as_coeffs();
        let (place, dst) = if is_upright(snapped) && (sx - sy).abs() <= 1e-6 * sx.max(sy) {
            let o = snapped * vello_cpu::kurbo::Point::new(at.x, at.y);
            let (x, y) = (
                (o.x + picture.rect.x0).round(),
                (o.y + picture.rect.y0).round(),
            );
            (
                Affine::IDENTITY,
                Rect::new(x, y, x + picture.rect.width(), y + picture.rect.height()),
            )
        } else {
            (
                snapped * Affine::translate(at) * Affine::scale(1.0 / scale),
                picture.rect,
            )
        };
        ctx.set_transform(place);
        let blit = image_blit(src, dst, None, [false, false]);
        let look = Look {
            smooth: true,
            opacity,
            tint: None,
        };
        self.draw_blit(ctx, &picture.image, &blit, look, warned);
    }

    /// vello_cpu's copy of `image`, or of the part `crop` (x, y, width,
    /// height) of it. `None` for an image past vello_cpu's 16-bit sizes.
    fn pixmap(
        &mut self,
        image: &ImageHandle,
        crop: Option<[u32; 4]>,
        tint: Option<[u8; 4]>,
    ) -> Option<Arc<Pixmap>> {
        if let Some(e) = self.pixmaps.get(&(image.id(), crop, tint)) {
            return Some(Arc::clone(&e.pixmap));
        }
        let part = match crop {
            Some([x, y, w, h]) => image.cropped(x, y, w, h)?,
            None => image.clone(),
        };
        let (w, h) = (
            u16::try_from(part.width()).ok()?,
            u16::try_from(part.height()).ok()?,
        );
        // A tint below full alpha lets what lies behind show through even
        // an opaque picture.
        let opaque = part.is_opaque() && tint.is_none_or(|t| t[3] == 255);
        let meta = PixelMetadata::new(ImageAlphaType::AlphaPremultiplied, !opaque);
        let mut data = part.data().to_vec();
        if let Some(t) = tint {
            // Premultiplied channels times a premultiplied colour. A colour
            // above its alpha leaves channels above theirs, which source-over
            // blending turns into added light.
            for px in data.as_chunks_mut::<4>().0 {
                for (c, t) in px.iter_mut().zip(t) {
                    *c = crate::rgba::mul_u8(*c, t);
                }
            }
        }
        let pixmap = Arc::new(Pixmap::from_parts(data, w, h, meta));
        self.pixmaps.insert(
            (image.id(), crop, tint),
            PixmapEntry {
                owner: image.downgrade(),
                pixmap: Arc::clone(&pixmap),
            },
        );
        Some(pixmap)
    }

    fn draw_blit(
        &mut self,
        ctx: &mut RenderContext,
        image: &ImageHandle,
        blit: &ImageBlit,
        look: Look,
        warned: &mut HashSet<&'static str>,
    ) {
        let Look {
            smooth,
            opacity,
            tint,
        } = look;
        if !blit.is_visible() || opacity <= 0.0 {
            return;
        }
        // A part that repeats, or that must not pick up its neighbours'
        // colours, is sampled from a copy of just that part: the sampler's
        // extend mode then does both jobs.
        let alone = (blit.isolate || blit.cover.is_some()) && blit.src != image.rect();
        let (crop, src) = if alone {
            let x0 = blit.src.x0.floor().max(0.0);
            let y0 = blit.src.y0.floor().max(0.0);
            let x1 = blit.src.x1.ceil().min(f64::from(image.width()));
            let y1 = blit.src.y1.ceil().min(f64::from(image.height()));
            (
                Some([x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32]),
                blit.src - Vec2::new(x0, y0),
            )
        } else {
            (None, blit.src)
        };
        let tint = tint.map(Rgba::to_premul_u8);
        // Source-over in u8 wraps where a channel is above its alpha, so a
        // tint that adds light is drawn as two pictures: one that hides what
        // lies behind, and one that adds its colour.
        let passes = match tint {
            Some([r, g, b, a]) if r.max(g).max(b) > a => [
                Some((Some([0, 0, 0, a]), Compose::SrcOver)),
                Some((Some([r, g, b, 0]), Compose::Plus)),
            ],
            _ => [Some((tint, Compose::SrcOver)), None],
        };
        for (tint, compose) in passes.into_iter().flatten() {
            let Some(pixmap) = self.pixmap(image, crop, tint) else {
                if warned.insert("image-size") {
                    tracing::debug!("R: an image larger than 65535 pixels is not drawn");
                }
                return;
            };
            ctx.set_blend_mode(BlendMode::new(Mix::Normal, compose));
            Self::fill_blit(ctx, pixmap, blit, src, smooth, opacity);
        }
        ctx.set_blend_mode(BlendMode::default());
    }

    /// Fills `blit`'s area with `pixmap`, the part `src` of its picture.
    fn fill_blit(
        ctx: &mut RenderContext,
        pixmap: Arc<Pixmap>,
        blit: &ImageBlit,
        src: Rect,
        smooth: bool,
        opacity: f32,
    ) {
        let dst = blit.dst;
        // Image pixels to node coordinates.
        let mut place = Affine::translate((dst.x0, dst.y0))
            * Affine::scale_non_uniform(dst.width() / src.width(), dst.height() / src.height())
            * Affine::translate((-src.x0, -src.y0));
        // Flipping about the middle of one copy leaves the lattice of copies
        // where it is.
        if blit.mirror[0] {
            place = Affine::translate((dst.x0 + dst.x1, 0.0))
                * Affine::scale_non_uniform(-1.0, 1.0)
                * place;
        }
        if blit.mirror[1] {
            place = Affine::translate((0.0, dst.y0 + dst.y1))
                * Affine::scale_non_uniform(1.0, -1.0)
                * place;
        }
        let extend = |repeat: bool| {
            if repeat { Extend::Repeat } else { Extend::Pad }
        };
        let [repeat_x, repeat_y] = blit.repeats();
        ctx.set_paint(Image {
            image: ImageSource::Pixmap(pixmap),
            sampler: ImageSampler {
                x_extend: extend(repeat_x),
                y_extend: extend(repeat_y),
                quality: if smooth {
                    ImageQuality::Medium
                } else {
                    ImageQuality::Low
                },
                alpha: opacity.clamp(0.0, 1.0),
            },
        });
        ctx.set_paint_transform(place);
        ctx.set_fill_rule(Fill::NonZero);
        ctx.fill_rect(&blit.area());
        ctx.reset_paint_transform();
    }

    fn draw_op(
        &mut self,
        ctx: &mut RenderContext,
        op: &DrawOp,
        opacity: f32,
        to_device: Affine,
        warned: &mut HashSet<&'static str>,
    ) {
        match op {
            DrawOp::Rect {
                rect,
                radii,
                fill,
                border,
                aa,
            } => {
                ctx.set_aliasing_threshold(if *aa { None } else { Some(128) });
                let outer = rounded_rect(*rect, *radii);
                if !fill.is_invisible()
                    && let Some((area, area_radii)) =
                        fill_area(*rect, *radii, border.as_ref(), opacity)
                    && let Some(p) = to_paint(&fill.with_opacity(opacity))
                {
                    ctx.set_paint(p);
                    ctx.set_fill_rule(Fill::NonZero);
                    ctx.fill_path(&rounded_rect(area, area_radii).to_path(0.1));
                }
                if let Some(b) = border
                    && b.width > 0.0
                    && !b.paint.is_invisible()
                    && let Some(p) = to_paint(&b.paint.with_opacity(opacity))
                {
                    let bw = f64::from(b.width);
                    let inner_rect = rect.inset(-bw);
                    let mut path = outer.to_path(0.1);
                    // A border thicker than half the rect fills it completely.
                    if inner_rect.width() > 0.0 && inner_rect.height() > 0.0 {
                        let inner_radii = radii.map(|r| (r - b.width).max(0.0));
                        path.extend(rounded_rect(inner_rect, inner_radii).to_path(0.1));
                        ctx.set_fill_rule(Fill::EvenOdd);
                    } else {
                        ctx.set_fill_rule(Fill::NonZero);
                    }
                    ctx.set_paint(p);
                    ctx.fill_path(&path);
                    ctx.set_fill_rule(Fill::NonZero);
                }
                ctx.set_aliasing_threshold(None);
            }
            DrawOp::Shadow {
                rect,
                radii,
                blur,
                spread,
                color,
            } => {
                let c = color.with_opacity(opacity);
                if c.is_transparent() {
                    return;
                }
                let s = f64::from(*spread);
                let grown = rect.inset(s);
                let radius = radii.iter().copied().fold(0.0_f32, f32::max) + *spread;
                ctx.set_paint(alpha_color(c));
                // Gaussian sigma is half the CSS-style blur width.
                ctx.fill_blurred_rounded_rect(&grown, radius, (*blur / 2.0).max(0.0), false);
            }
            DrawOp::Path { path, style, paint } => {
                let Some(p) = to_paint(&paint.with_opacity(opacity)) else {
                    return;
                };
                ctx.set_paint(p);
                match style {
                    PathStyle::Fill => {
                        ctx.set_fill_rule(Fill::NonZero);
                        ctx.fill_path(path);
                    }
                    PathStyle::FillEvenOdd => {
                        ctx.set_fill_rule(Fill::EvenOdd);
                        ctx.fill_path(path);
                        ctx.set_fill_rule(Fill::NonZero);
                    }
                    PathStyle::Stroke { width } => {
                        ctx.set_stroke(Stroke::new(f64::from(*width)));
                        ctx.stroke_path(path);
                    }
                }
            }
            DrawOp::Shape { path, style, brush } => {
                let scale = to_device.determinant().abs().sqrt();
                crate::shape::draw_shape(ctx, path, style, brush, opacity, scale);
            }
            DrawOp::Text {
                rect, color, size, ..
            } => {
                if self.config.text == TextMode::Boxes {
                    let _ = size;
                    ctx.set_paint(alpha_color(color.with_opacity(opacity * 0.25)));
                    ctx.fill_rect(rect);
                }
            }
            DrawOp::Glyphs {
                run,
                origin,
                paint,
                decorations,
            } => {
                let color = match paint {
                    Paint::Solid(c) => *c,
                    Paint::LinearGradient(g) => {
                        if warned.insert("glyph-gradient") {
                            tracing::debug!("R: gradient text uses its first stop colour");
                        }
                        g.stops.first().map_or(Rgba::TRANSPARENT, |s| s.color)
                    }
                    Paint::Image(_) => Rgba::TRANSPARENT,
                };
                self.draw_glyphs(
                    ctx,
                    run,
                    *origin,
                    decorations,
                    color,
                    opacity,
                    to_device,
                    warned,
                );
            }
            DrawOp::Image {
                image,
                src,
                dst,
                tile,
                mirror,
                smooth,
                opacity: own,
                tint,
            } => {
                let blit = image_blit(*src, *dst, *tile, *mirror);
                let look = Look {
                    smooth: *smooth,
                    opacity: opacity * own,
                    tint: *tint,
                };
                self.draw_blit(ctx, image, &blit, look, warned);
            }
            DrawOp::NinePatch {
                image,
                insets,
                dst,
                tile,
                mirror,
                smooth,
            } => {
                let size = (image.width(), image.height());
                for blit in nine_patch_blits(size, *insets, *dst, *tile, *mirror) {
                    let look = Look {
                        smooth: *smooth,
                        opacity,
                        tint: None,
                    };
                    self.draw_blit(ctx, image, &blit, look, warned);
                }
            }
            // Qt's software scene graph draws no ShaderEffect either.
            DrawOp::Shader { .. } => {
                if warned.insert("shader") {
                    tracing::debug!("R: shader effects are not rendered");
                }
            }
            DrawOp::View3d { rect, view } => {
                let scale = to_device.determinant().abs().sqrt();
                let size = crate::scene3d::size_px(rect.width(), rect.height(), scale);
                let Some(image) = self.views3d.picture(view, size) else {
                    if warned.insert("view3d") {
                        tracing::debug!("R: a 3D view has no picture");
                    }
                    return;
                };
                let blit = image_blit(image.rect(), *rect, None, [false, false]);
                let look = Look {
                    smooth: true,
                    opacity,
                    tint: None,
                };
                self.draw_blit(ctx, &image, &blit, look, warned);
            }
            // Drawn by `draw` from the picture `backdrops` made, which
            // needs the op's place in the frame; inside a blend group it
            // is not drawn.
            DrawOp::Backdrop { .. } => {
                if warned.insert("blend-backdrop") {
                    tracing::debug!("R: a backdrop inside a blend group is not drawn");
                }
            }
            DrawOp::Blend { mode, ops, .. } => {
                // The item's opacity fades each op, as it does outside a
                // group, so that R and B0 draw a faded group alike.
                ctx.push_blend_layer(mode.peniko());
                for op in ops.iter() {
                    self.draw_op(ctx, op, opacity, to_device, warned);
                }
                ctx.pop_layer();
            }
            DrawOp::Embed { .. } => {
                if warned.insert("embed") {
                    tracing::debug!("R: Embed surfaces are not rendered");
                }
            }
            DrawOp::Coverage { .. } => {
                if warned.insert("coverage") {
                    tracing::debug!("R: coverage images are drawn by T alone");
                }
            }
        }
    }
}

impl RenderBackend for VelloCpuReference {
    type Sink<'a> = RgbaImage;

    fn sync(&mut self, _view: &FrameView<'_>) {}

    fn encode(&mut self, view: &FrameView<'_>, sink: &mut RgbaImage) -> EncodeStats {
        let mut stats = EncodeStats {
            items: view
                .snapshot
                .items
                .iter()
                .filter(|i| i.list.is_some())
                .count() as u32,
            ..Default::default()
        };
        match self.render_sized(view, sink.width, sink.height) {
            Ok(img) => {
                *sink = img;
                stats.shapes = view.snapshot.op_count() as u32;
            }
            Err(e) => {
                tracing::warn!("R: encode failed: {e}");
                stats.warnings += 1;
            }
        }
        stats
    }

    fn trim(&mut self, _pressure: MemoryPressure) {
        self.ctx = None;
        self.alone = None;
        self.views3d.clear();
        self.resources = Resources::new();
        self.outlines.clear();
        self.colors.clear();
        self.pixmaps.clear();
        self.area = None;
    }

    fn snapshot_rgba(&mut self, view: &FrameView<'_>) -> Option<RgbaImage> {
        self.render(view).ok()
    }
}
