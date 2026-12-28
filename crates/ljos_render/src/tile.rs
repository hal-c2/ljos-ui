//! T: the damaged parts of a frame, drawn tile by tile into a caller-owned
//! 16-bit (RGB565) picture, for a device with no GPU and little memory.
//!
//! The picture is the caller's ([`Rgb565Target`]): a whole frame buffer, or
//! a band of lines it sends to a panel one at a time. T never reads it. It
//! cuts every damaged [`PixelRect`], less what an earlier one covers, into
//! tiles of at most [`TileRenderer::with_tile_pixels`] pixels and, for each
//! tile, clears a small buffer of its own to the background, draws every
//! item that meets the tile into it in paint order, and writes the tile out
//! once. So a pixel is rounded to 16 bits once, the target is written once
//! per frame and never read, and the memory T holds is the tile's, whatever
//! the frame's size ([`TileRenderer::buffer_bytes`]).
//!
//! Shapes are filled from first principles: each outline, flattened to
//! lines, adds the signed area it covers in every pixel of a row to an
//! accumulation buffer, and a running sum along the row is the coverage
//! (non-zero or even-odd). Colours are mixed in premultiplied 8-bit sRGB,
//! as R's vello_cpu pipeline does, so the two agree to within a 16-bit step
//! nearly everywhere.
//!
//! Text arrives as alpha masks through [`GlyphMasks`]: T reads no font. What
//! T cannot draw it counts in [`TileStats`] rather than passing over in
//! silence: unshaped [`DrawOp::Text`], embedded surfaces, a glyph its seam
//! has no mask for or that is not upright, image paints of
//! [`Paint::Image`], and the blend modes of [`DrawOp::Blend`] groups, drawn
//! as if normal.

use alloc::vec::Vec;

use peniko::kurbo::{
    self, Affine, BezPath, PathEl, Point, Rect, RoundedRect, RoundedRectRadii, Shape, Stroke,
};
use thiserror::Error;

use crate::backend::{EncodeStats, FrameView, MemoryPressure, RenderBackend, RgbaImage};
use crate::brush::{Resolved, resolve, stroke_is_visible, stroke_outline};
use crate::compose::{ClipId, FrameSnapshot, bbox_of};
use crate::damage::PixelRect;
use crate::display_list::{
    Decorations, DrawOp, FillRule, GlyphRun, GradientGeometry, Paint, PathStyle, ShapeStyle,
    Spread, fill_area,
};
#[cfg(not(feature = "std"))]
#[allow(unused_imports)] // see `crate::float`
use crate::float::FloatExt;
use crate::image::{CoverageImage, ImageBlit, ImageHandle, image_blit, nine_patch_blits};
use crate::rgba::{Rgba, mul_u8};
use crate::snap::{baseline_snap, is_upright, snap_bar};

/// How far, in device pixels, a flattened curve may stray from the curve.
const FLATTEN_TOLERANCE: f64 = 0.1;

/// How far, in device pixels, a stroke's outline may stray from the
/// stroke it stands for.
const STROKE_TOLERANCE: f64 = 0.05;

/// A shape's curves and strokes are cut as finely as R cuts them
/// (`shape.rs`). A flattened curve lies inside the true one, by up to the
/// tolerance: at [`FLATTEN_TOLERANCE`] a circle's edge would move a tenth of
/// a pixel from R's, a tenth of the edge pixels' coverage, which is more
/// than one 16-bit step.
const SHAPE_TOLERANCE: f64 = 0.02;

/// Rounded rectangles become curves this close to their arcs, in their own
/// coordinates, as R makes them.
const ARC_TOLERANCE: f64 = 0.1;

/// Device pixels kept around an item's or op's bounds when a tile is culled:
/// antialiasing and a snapped baseline reach a little past them.
const CULL_MARGIN: f64 = 2.0;

/// The tile size T starts with: 4096 pixels, eight rows of a 480-pixel line.
pub const DEFAULT_TILE_PIXELS: usize = 4096;

/// The smallest tile T accepts.
const MIN_TILE_PIXELS: usize = 64;

/// Why a [`Rgb565Target`] cannot be made.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum TileError {
    /// The rows are narrower than the area.
    #[error("a stride of {stride} pixels is narrower than the area's {width}")]
    Stride {
        /// Pixels from one row to the next.
        stride: usize,
        /// The area's width.
        width: u32,
    },
    /// The buffer does not hold the area.
    #[error("{width}x{height} pixels at a stride of {stride} need {needed} pixels, not {len}")]
    TooSmall {
        /// The area's width.
        width: u32,
        /// The area's height.
        height: u32,
        /// Pixels from one row to the next.
        stride: usize,
        /// Pixels the area needs.
        needed: usize,
        /// Pixels in the buffer.
        len: usize,
    },
}

/// Where T writes: an area of the frame's device pixels, held by the caller
/// as RGB565 (red in the top five bits), `stride` pixels from one row to the
/// next. A whole frame buffer is the area of the whole frame; a band of
/// lines is an area as wide as the frame and as tall as the band.
#[derive(Debug)]
pub struct Rgb565Target<'a> {
    pixels: &'a mut [u16],
    stride: usize,
    area: PixelRect,
    swap: bool,
}

impl<'a> Rgb565Target<'a> {
    /// `pixels` hold `area` of the frame, row after row, `stride` apart.
    pub fn new(pixels: &'a mut [u16], stride: usize, area: PixelRect) -> Result<Self, TileError> {
        if stride < area.width as usize {
            return Err(TileError::Stride {
                stride,
                width: area.width,
            });
        }
        let needed = if area.is_empty() {
            0
        } else {
            (area.height as usize - 1) * stride + area.width as usize
        };
        if pixels.len() < needed {
            return Err(TileError::TooSmall {
                width: area.width,
                height: area.height,
                stride,
                needed,
                len: pixels.len(),
            });
        }
        Ok(Self {
            pixels,
            stride,
            area,
            swap: false,
        })
    }

    /// Each pixel with its two bytes swapped, for a panel that reads the
    /// high byte first from a little-endian processor's memory.
    #[must_use]
    pub fn with_swapped_bytes(mut self) -> Self {
        self.swap = true;
        self
    }

    /// The frame's pixels this target holds.
    pub fn area(&self) -> PixelRect {
        self.area
    }

    /// The pixels, as the caller handed them over.
    pub fn pixels(&self) -> &[u16] {
        self.pixels
    }
}

/// A glyph's coverage, one byte a pixel, row after row, `width` to a row.
/// `left` and `top` are where its top left pixel lies from the whole device
/// pixel the glyph's origin falls in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlyphMask<'a> {
    /// Columns.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// Offset of the first column from the origin's pixel.
    pub left: i32,
    /// Offset of the first row from the origin's pixel.
    pub top: i32,
    /// `width * height` coverage bytes.
    pub coverage: &'a [u8],
}

/// Where T gets text: a mask for each glyph it draws. A device fills it
/// from masks baked ahead of time, a desktop from font outlines (see
/// [`AlphaMask::of_path`]). The seam decides what it keeps and how finely
/// it tells subpixel positions apart.
pub trait GlyphMasks {
    /// The mask of `glyph` of `run`'s font, `size_px` device pixels tall
    /// (the run's em), with the glyph's origin `phase` (each `0..1`) to the
    /// right of and below the top left corner of its pixel. `None` when
    /// there is none; T counts the glyph as missing.
    fn mask(
        &mut self,
        run: &GlyphRun,
        glyph: u32,
        size_px: f32,
        phase: [f32; 2],
    ) -> Option<GlyphMask<'_>>;
}

/// No text: every glyph is counted as missing.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoGlyphs;

impl GlyphMasks for NoGlyphs {
    fn mask(&mut self, _: &GlyphRun, _: u32, _: f32, _: [f32; 2]) -> Option<GlyphMask<'_>> {
        None
    }
}

/// A coverage mask of its own, as a glyph seam keeps one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AlphaMask {
    /// Columns.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// Device pixel of the first column.
    pub left: i32,
    /// Device pixel of the first row.
    pub top: i32,
    /// `width * height` coverage bytes.
    pub coverage: Vec<u8>,
}

impl AlphaMask {
    /// `path`, moved by `transform` into device pixels, filled by `rule`
    /// with T's own rasterizer: what a glyph seam bakes from an outline, so
    /// its masks are T's own fills.
    pub fn of_path(path: &BezPath, transform: Affine, rule: FillRule) -> Self {
        let b = bbox_of(transform, path.bounding_box());
        if !(b.x0.is_finite() && b.y0.is_finite() && b.x1.is_finite() && b.y1.is_finite())
            || b.width() <= 0.0
            || b.height() <= 0.0
        {
            return Self::default();
        }
        let (left, top) = (b.x0.floor(), b.y0.floor());
        let width = (b.x1.ceil() - left) as usize;
        let height = (b.y1.ceil() - top) as usize;
        let mut cov = Coverage::default();
        cov.reset(width, height);
        cov.path(
            path.elements().iter().copied(),
            Affine::translate((-left, -top)) * transform,
        );
        let mut coverage = alloc::vec![0_u8; width * height];
        cov.sweep(rule, true, false, |r, c, a| coverage[r * width + c] = a);
        Self {
            width: width as u32,
            height: height as u32,
            left: left as i32,
            top: top as i32,
            coverage,
        }
    }

    /// The mask as a [`GlyphMask`] whose origin pixel is device pixel
    /// `origin`.
    pub fn as_glyph(&self, origin: [i32; 2]) -> GlyphMask<'_> {
        GlyphMask {
            width: self.width,
            height: self.height,
            left: self.left - origin[0],
            top: self.top - origin[1],
            coverage: &self.coverage,
        }
    }
}

/// What one [`TileRenderer::render`] did, and what it did not draw. The
/// counts of things not drawn go up once for every tile they meet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileStats {
    /// Tiles drawn.
    pub tiles: u32,
    /// Items drawn into a tile, once for each tile.
    pub items: u32,
    /// Ops drawn into a tile, once for each tile.
    pub ops: u32,
    /// Target pixels written, each once however many damage rectangles
    /// hold it.
    pub pixels: u64,
    /// Unshaped [`DrawOp::Text`], which only an egui painter lays out.
    pub text: u32,
    /// Embedded surfaces ([`DrawOp::Embed`]).
    pub embeds: u32,
    /// Shader effects, 3D views and backdrop materials, which a build with
    /// std has and T does not draw.
    pub effects: u32,
    /// Rectangle fills and borders, paths and glyphs painted with a
    /// [`Paint::Image`], which no painter draws yet.
    pub image_paints: u32,
    /// Glyphs the [`GlyphMasks`] seam had no mask for.
    pub glyphs_missing: u32,
    /// Glyphs not drawn because their run is rotated, sheared or stretched.
    pub glyphs_not_upright: u32,
    /// [`DrawOp::Blend`] groups whose ops T drew as if their mode were
    /// normal: it cannot read back what lies beneath a group.
    pub blends_normal: u32,
}

impl TileStats {
    /// Everything not drawn, or drawn otherwise than asked.
    pub fn not_drawn(&self) -> u32 {
        self.text
            + self.embeds
            + self.effects
            + self.image_paints
            + self.glyphs_missing
            + self.glyphs_not_upright
            + self.blends_normal
    }
}

/// T: draws the damaged parts of a frame into an [`Rgb565Target`], a tile at
/// a time (see the module documentation).
#[derive(Debug)]
pub struct TileRenderer<G = NoGlyphs> {
    glyphs: G,
    background: Rgba,
    tile_pixels: usize,
    tile: Tile,
    stats: TileStats,
}

impl Default for TileRenderer<NoGlyphs> {
    fn default() -> Self {
        Self::new(NoGlyphs)
    }
}

impl<G: GlyphMasks> TileRenderer<G> {
    /// A renderer that takes its text from `glyphs`, with tiles of
    /// [`DEFAULT_TILE_PIXELS`] and a black background.
    pub fn new(glyphs: G) -> Self {
        Self {
            glyphs,
            background: Rgba::BLACK,
            tile_pixels: DEFAULT_TILE_PIXELS,
            tile: Tile::default(),
            stats: TileStats::default(),
        }
    }

    /// Tiles of at most `pixels` pixels (64 at least): the buffers T holds
    /// grow with it, and how often a shape that spans many tiles is
    /// flattened again shrinks with it.
    #[must_use]
    pub fn with_tile_pixels(mut self, pixels: usize) -> Self {
        self.tile_pixels = pixels.max(MIN_TILE_PIXELS);
        self
    }

    /// What the picture is cleared to, laid over black: the target has no
    /// alpha.
    pub fn set_background(&mut self, background: Rgba) {
        self.background = background;
    }

    /// What the picture is cleared to: one who borrows the renderer for a
    /// picture of their own puts it back after.
    pub fn background(&self) -> Rgba {
        self.background
    }

    /// The glyph seam.
    pub fn glyphs_mut(&mut self) -> &mut G {
        &mut self.glyphs
    }

    /// What the last [`Self::render`] did.
    pub fn stats(&self) -> TileStats {
        self.stats
    }

    /// Bytes T holds between frames: its tile's buffers, which reach their
    /// full size with the first tile as large as [`Self::with_tile_pixels`].
    pub fn buffer_bytes(&self) -> usize {
        self.tile.bytes()
    }

    /// Draws the parts `damage` of the frame `view` shows, in device pixels
    /// of the whole frame, that lie in `target`'s area. Pixels of the
    /// target outside them are left as they were.
    pub fn render(
        &mut self,
        view: &FrameView<'_>,
        damage: &[PixelRect],
        target: &mut Rgb565Target<'_>,
    ) -> TileStats {
        self.stats = TileStats::default();
        let window = target.area;
        let background = self.background.to_premul_u8();
        let background = [background[0], background[1], background[2]];
        for (i, rect) in damage.iter().enumerate() {
            let Some(rect) = intersect(*rect, window) else {
                continue;
            };
            // Damage rectangles may overlap (a caller's own list, or one
            // not merged): what an earlier one drew is not drawn again, so
            // each pixel is drawn, and counted, once.
            uncovered(rect, &damage[..i], |part| {
                self.draw_part(view, part, background, target);
            });
        }
        self.stats
    }

    /// `part` of the target, cut into tiles.
    fn draw_part(
        &mut self,
        view: &FrameView<'_>,
        part: PixelRect,
        background: [u8; 3],
        target: &mut Rgb565Target<'_>,
    ) {
        // Tiles as wide as the part where they can be, so a tile's rows are
        // whole rows of it.
        let tw = (part.width as usize).min(self.tile_pixels);
        let max_rows = (self.tile_pixels / MIN_TILE_PIXELS * 4).max(1);
        let th = (self.tile_pixels / tw).clamp(1, max_rows);
        let mut y = part.y;
        while y < part.y + part.height {
            let h = (th as u32).min(part.y + part.height - y);
            let mut x = part.x;
            while x < part.x + part.width {
                let w = (tw as u32).min(part.x + part.width - x);
                let tile = PixelRect {
                    x,
                    y,
                    width: w,
                    height: h,
                };
                self.tile.reset(w as usize, h as usize, background);
                let mut painter = Painter {
                    tile: &mut self.tile,
                    glyphs: &mut self.glyphs,
                    stats: &mut self.stats,
                };
                painter.draw(view, tile);
                self.tile.store(tile, target);
                self.stats.tiles += 1;
                self.stats.pixels += tile.area();
                x += w;
            }
            y += h;
        }
    }
}

/// Calls `part` with the parts of `rect` that no rectangle of `before`
/// covers, disjoint, in bands from the top. It holds nothing: a band ends
/// where a rectangle of `before` that meets `rect` starts or stops, and
/// within a band the parts are the gaps between the rectangles that cover
/// its rows. Only rectangles that meet `rect` cut it, so damage with no
/// overlap is drawn in the tiles it always was. The damage of a frame is a
/// handful of rectangles, so looking through all of them at every step
/// costs less than a list of parts would.
fn uncovered(rect: PixelRect, before: &[PixelRect], mut part: impl FnMut(PixelRect)) {
    let bottom = rect.y + rect.height;
    let right = rect.x + rect.width;
    let meeting = || before.iter().filter_map(move |b| intersect(*b, rect));
    let mut y = rect.y;
    while y < bottom {
        let mut band_end = bottom;
        for b in meeting() {
            for edge in [b.y, b.y + b.height] {
                if edge > y {
                    band_end = band_end.min(edge);
                }
            }
        }
        let mut x = rect.x;
        while x < right {
            // No edge of `before` lies inside the band, so a rectangle
            // that covers its first row covers all of it.
            let mut covered_to = None;
            let mut gap_end = right;
            for b in meeting().filter(|b| b.y <= y && y < b.y + b.height) {
                if b.x <= x && x < b.x + b.width {
                    covered_to = Some(covered_to.unwrap_or(0).max(b.x + b.width));
                } else if b.x > x {
                    gap_end = gap_end.min(b.x);
                }
            }
            x = match covered_to {
                Some(end) => end,
                None => {
                    part(PixelRect {
                        x,
                        y,
                        width: gap_end - x,
                        height: band_end - y,
                    });
                    gap_end
                }
            };
        }
        y = band_end;
    }
}

fn intersect(a: PixelRect, b: PixelRect) -> Option<PixelRect> {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = a.x.saturating_add(a.width).min(b.x.saturating_add(b.width));
    let y1 =
        a.y.saturating_add(a.height)
            .min(b.y.saturating_add(b.height));
    (x1 > x0 && y1 > y0).then(|| PixelRect {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    })
}

/// RGB565 of an 8-bit colour, each channel rounded to the nearest step.
#[inline]
fn rgb565([r, g, b]: [u8; 3]) -> u16 {
    let q = |c: u8, steps: u32| (u32::from(c) * steps + 127) / 255;
    ((q(r, 31) << 11) | (q(g, 63) << 5) | q(b, 31)) as u16
}

/// The 8-bit colour nearest each channel of an RGB565 pixel.
#[inline]
fn rgb888(p: u16) -> [u8; 3] {
    let e = |c: u16, steps: u32| ((u32::from(c) * 255 + steps / 2) / steps) as u8;
    [e(p >> 11, 31), e((p >> 5) & 63, 63), e(p & 31, 31)]
}

/// The tile's buffers, kept from frame to frame.
#[derive(Debug, Default)]
struct Tile {
    w: usize,
    h: usize,
    /// Premultiplied colour over black: opaque, so three channels.
    color: Vec<[u8; 3]>,
    /// The clip chain's coverage, when `clipped`.
    clip: Vec<u8>,
    clipped: bool,
    cov: Coverage,
}

impl Tile {
    fn bytes(&self) -> usize {
        self.color.capacity() * 3 + self.clip.capacity() + self.cov.bytes()
    }

    fn reset(&mut self, w: usize, h: usize, background: [u8; 3]) {
        self.w = w;
        self.h = h;
        self.color.clear();
        self.color.resize(w * h, background);
        self.clipped = false;
        self.cov.reset(w, h);
    }

    fn store(&self, at: PixelRect, target: &mut Rgb565Target<'_>) {
        let dx = (at.x - target.area.x) as usize;
        let dy = (at.y - target.area.y) as usize;
        for (r, row) in self.color.chunks_exact(self.w).enumerate() {
            let start = (dy + r) * target.stride + dx;
            let out = &mut target.pixels[start..start + self.w];
            for (o, c) in out.iter_mut().zip(row) {
                let p = rgb565(*c);
                *o = if target.swap { p.swap_bytes() } else { p };
            }
        }
    }

    /// Fills what `cov` holds with `shade`, inside the clip.
    fn fill(&mut self, rule: FillRule, aa: bool, shade: &Shade<'_>) {
        let Self {
            w,
            color,
            clip,
            clipped,
            cov,
            ..
        } = self;
        let w = *w;
        let clip = clipped.then_some(&clip[..]);
        cov.sweep(rule, aa, false, |r, c, a| {
            let i = r * w + c;
            let a = match clip {
                Some(m) => mul_u8(a, m[i]),
                None => a,
            };
            if a == 0 {
                return;
            }
            if let Some(s) = shade.at(c, r) {
                over(&mut color[i], s, a);
            }
        });
    }

    /// Lays `color` through `mask`, whose top left pixel is tile pixel
    /// `(x, y)`, inside the clip.
    fn mask(&mut self, mask: &GlyphMask<'_>, x: i64, y: i64, color: [u8; 4]) {
        let (mw, mh) = (i64::from(mask.width), i64::from(mask.height));
        if mask.coverage.len() < (mw * mh) as usize {
            return;
        }
        let c0 = x.max(0);
        let c1 = (x + mw).min(self.w as i64);
        let r0 = y.max(0);
        let r1 = (y + mh).min(self.h as i64);
        for r in r0..r1 {
            for c in c0..c1 {
                let a = mask.coverage[((r - y) * mw + (c - x)) as usize];
                let i = r as usize * self.w + c as usize;
                let a = if self.clipped {
                    mul_u8(a, self.clip[i])
                } else {
                    a
                };
                if a != 0 {
                    over(&mut self.color[i], color, a);
                }
            }
        }
    }

    /// Makes the clip the coverage of the chain ending at `clip`.
    fn set_clip(&mut self, snap: &FrameSnapshot, clip: Option<ClipId>, base: Affine) {
        let Some(first) = clip else {
            self.clipped = false;
            return;
        };
        self.clip.clear();
        self.clip.resize(self.w * self.h, 255);
        self.clipped = true;
        let mut cur = Some(first);
        while let Some(id) = cur {
            let c = snap.clip(id);
            let t = base * c.transform;
            if c.is_rounded() {
                self.cov
                    .path(rounded(c.rect, c.radii).path_elements(ARC_TOLERANCE), t);
            } else {
                self.cov.path(c.rect.path_elements(ARC_TOLERANCE), t);
            }
            let (w, mask) = (self.w, &mut self.clip);
            self.cov.sweep(FillRule::NonZero, true, true, |r, col, a| {
                let m = &mut mask[r * w + col];
                *m = mul_u8(*m, a);
            });
            cur = c.parent;
        }
    }
}

/// Source over in premultiplied 8-bit colour, the source first faded by
/// `a`. A channel above its alpha (a tint that adds light) adds, up to
/// white, as R's two passes do.
#[inline]
fn over(dst: &mut [u8; 3], s: [u8; 4], a: u8) {
    let s = if a == 255 { s } else { s.map(|c| mul_u8(c, a)) };
    let keep = 255 - s[3];
    for (d, s) in dst.iter_mut().zip(s) {
        *d = s.saturating_add(mul_u8(*d, keep));
    }
}

/// Signed area accumulation: each line adds the area it covers in each
/// pixel of a row, and a running sum along the row is the winding there.
#[derive(Debug, Default)]
struct Coverage {
    w: usize,
    h: usize,
    /// `(w + 2) * h`: a line on the right edge adds to the column past it.
    acc: Vec<f32>,
    /// The columns touched in each row, first and last.
    spans: Vec<(u32, u32)>,
    /// The rows touched, first and last.
    rows: (usize, usize),
}

const UNTOUCHED: (u32, u32) = (u32::MAX, 0);

impl Coverage {
    fn bytes(&self) -> usize {
        self.acc.capacity() * 4 + self.spans.capacity() * 8
    }

    fn reset(&mut self, w: usize, h: usize) {
        self.w = w;
        self.h = h;
        self.acc.clear();
        self.acc.resize((w + 2) * h, 0.0);
        self.spans.clear();
        self.spans.resize(h, UNTOUCHED);
        self.rows = (usize::MAX, 0);
    }

    /// Adds the outline `els`, moved by `t` into tile pixels, closing every
    /// subpath.
    fn path(&mut self, els: impl IntoIterator<Item = PathEl>, t: Affine) {
        self.path_within(els, t, FLATTEN_TOLERANCE);
    }

    /// [`Self::path`], with its curves within `tolerance` device pixels.
    fn path_within(&mut self, els: impl IntoIterator<Item = PathEl>, t: Affine, tolerance: f64) {
        let mut start = Point::ZERO;
        let mut last = Point::ZERO;
        kurbo::flatten(els.into_iter().map(|e| t * e), tolerance, |el| {
            match el {
                PathEl::MoveTo(p) => {
                    self.line(last, start);
                    start = p;
                    last = p;
                }
                PathEl::LineTo(p) => {
                    self.line(last, p);
                    last = p;
                }
                PathEl::ClosePath => {
                    self.line(last, start);
                    last = start;
                }
                // Flattening leaves lines only.
                PathEl::QuadTo(..) | PathEl::CurveTo(..) => {}
            }
        });
        self.line(last, start);
    }

    fn line(&mut self, p0: Point, p1: Point) {
        let (x0, y0, x1, y1) = (p0.x as f32, p0.y as f32, p1.x as f32, p1.y as f32);
        if y0 == y1 || !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
            return;
        }
        // Downward lines wind +1.
        let (dir, xa, ya, xb, yb) = if y0 < y1 {
            (1.0, x0, y0, x1, y1)
        } else {
            (-1.0, x1, y1, x0, y0)
        };
        let h = self.h as f32;
        if yb <= 0.0 || ya >= h {
            return;
        }
        let dxdy = (xb - xa) / (yb - ya);
        let ye = yb.min(h);
        let mut y = ya.max(0.0);
        let mut x = xa + (y - ya) * dxdy;
        while y < ye {
            let r = y.floor();
            let ny = (r + 1.0).min(ye);
            let nx = xa + (ny - ya) * dxdy;
            self.piece(r as usize, x, nx, (ny - y) * dir);
            y = ny;
            x = nx;
        }
    }

    /// A line's part within row `r`, from `xa` to `xb`, `dy` tall (signed).
    fn piece(&mut self, r: usize, xa: f32, xb: f32, dy: f32) {
        let w = self.w as f32;
        let (mut l, rt) = if xa <= xb { (xa, xb) } else { (xb, xa) };
        let mut dy = dy;
        if l >= w {
            // Right of every pixel: no pixel's coverage changes.
            return;
        }
        if rt > w {
            let keep = (w - l) / (rt - l);
            self.piece(r, l, w, dy * keep);
            return;
        }
        if l < 0.0 {
            // Left of the tile, a line covers every pixel to its right, as
            // a line down the left edge does.
            let left = if rt <= 0.0 { 1.0 } else { -l / (rt - l) };
            self.add(r, 0, dy * left);
            if rt <= 0.0 {
                return;
            }
            dy *= 1.0 - left;
            l = 0.0;
        }
        let first = l.floor();
        if rt - first <= 1.0 {
            let mid = (l + rt) * 0.5 - first;
            self.deposit(r, first as usize, dy, mid);
            return;
        }
        let per = dy / (rt - l);
        let mut c = first;
        let mut xs = l;
        while xs < rt {
            let xe = (c + 1.0).min(rt);
            let mid = (xs + xe) * 0.5 - c;
            self.deposit(r, c as usize, per * (xe - xs), mid);
            xs = xe;
            c += 1.0;
        }
    }

    /// `dy` of a line through column `c`, `mid` across it on average: the
    /// pixel gets the part right of the line, the next pixel the rest.
    #[inline]
    fn deposit(&mut self, r: usize, c: usize, dy: f32, mid: f32) {
        let c = c.min(self.w);
        let i = r * (self.w + 2) + c;
        self.acc[i] += dy * (1.0 - mid);
        self.acc[i + 1] += dy * mid;
        self.touch(r, c, c + 1);
    }

    #[inline]
    fn add(&mut self, r: usize, c: usize, dy: f32) {
        self.acc[r * (self.w + 2) + c] += dy;
        self.touch(r, c, c);
    }

    #[inline]
    fn touch(&mut self, r: usize, lo: usize, hi: usize) {
        let s = &mut self.spans[r];
        s.0 = s.0.min(lo as u32);
        s.1 = s.1.max(hi as u32);
        self.rows.0 = self.rows.0.min(r);
        self.rows.1 = self.rows.1.max(r);
    }

    /// Calls `f(row, column, coverage)` for each pixel covered, or for every
    /// pixel when `all`, and clears what was added. Without `aa`, a pixel is
    /// covered wholly or not at all.
    fn sweep(&mut self, rule: FillRule, aa: bool, all: bool, mut f: impl FnMut(usize, usize, u8)) {
        let (w, stride) = (self.w, self.w + 2);
        let byte = |s: f32| -> u8 {
            let s = s.abs();
            let c = match rule {
                FillRule::NonZero => s.min(1.0),
                FillRule::EvenOdd => {
                    let t = s % 2.0;
                    if t > 1.0 { 2.0 - t } else { t }
                }
            };
            if !aa {
                return if c >= 0.5 { 255 } else { 0 };
            }
            (c * 255.0 + 0.5) as u8
        };
        let (first, last) = self.rows;
        let rows = if all {
            0..self.h
        } else if first > last {
            0..0
        } else {
            first..last + 1
        };
        for r in rows {
            let (lo, hi) = core::mem::replace(&mut self.spans[r], UNTOUCHED);
            if lo > hi {
                if all {
                    (0..w).for_each(|c| f(r, c, 0));
                }
                continue;
            }
            let (lo, hi) = (lo as usize, hi as usize);
            if all {
                (0..lo.min(w)).for_each(|c| f(r, c, 0));
            }
            let row = &mut self.acc[r * stride..(r + 1) * stride];
            let mut s = 0.0_f32;
            for (c, a) in row.iter_mut().enumerate().take(hi + 1).skip(lo) {
                s += *a;
                *a = 0.0;
                if c < w {
                    let b = byte(s);
                    if b != 0 || all {
                        f(r, c, b);
                    }
                }
            }
            // Past the last line the winding holds to the row's end.
            if hi + 1 < w {
                let b = byte(s);
                if b != 0 || all {
                    (hi + 1..w).for_each(|c| f(r, c, b));
                }
            }
        }
        self.rows = (usize::MAX, 0);
    }
}

fn rounded(rect: Rect, radii: [f32; 4]) -> RoundedRect {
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

/// What a shape is filled with, at each tile pixel.
#[expect(
    clippy::large_enum_variant,
    reason = "one lives on the stack while an op is drawn, never in a collection; boxing the table would allocate for every gradient in every tile"
)]
enum Shade<'a> {
    Solid([u8; 4]),
    /// 256 premultiplied colours along the gradient, read where the pixel's
    /// centre falls once moved back into the gradient's coordinates.
    Gradient {
        lut: [[u8; 4]; 256],
        geometry: GradientGeometry,
        spread: Spread,
        inv: Affine,
    },
    Image(Sampler<'a>),
    Shadow(BlurredBox),
}

impl Shade<'_> {
    #[inline]
    fn at(&self, x: usize, y: usize) -> Option<[u8; 4]> {
        let p = || Point::new(x as f64 + 0.5, y as f64 + 0.5);
        match self {
            Self::Solid(c) => Some(*c),
            Self::Gradient {
                lut,
                geometry,
                spread,
                inv,
            } => {
                let t = geometry.param(*inv * p())?;
                let t = spread.fold(t);
                Some(lut[lut_index(t)])
            }
            Self::Image(s) => Some(s.sample(p())),
            Self::Shadow(b) => Some(b.at(p())),
        }
    }
}

/// The entry of a 256-colour table nearest `t`, folded into `0..=1`.
/// Clamped, not masked: a fold a rounding past 1 would otherwise wrap to
/// the first colour, at the far end of the gradient.
#[inline]
fn lut_index(t: f32) -> usize {
    // `as` takes NaN and what lies below 0 to 0.
    ((t * 255.0 + 0.5) as usize).min(255)
}

fn lut(color_at: impl Fn(f32) -> Rgba, opacity: f32) -> [[u8; 4]; 256] {
    core::array::from_fn(|i| {
        color_at(i as f32 / 255.0)
            .with_opacity(opacity)
            .to_premul_u8()
    })
}

/// Reads a picture's premultiplied pixels for tile pixels.
struct Sampler<'a> {
    pixels: &'a [u8],
    /// Bytes a pixel: 4 for premultiplied RGBA, 1 for coverage, which
    /// reads as white with that alpha (and so as the tint, when there is
    /// one).
    channels: usize,
    width: usize,
    /// The pixels it may read: x0, y0, x1, y1.
    region: [i64; 4],
    repeat: [bool; 2],
    smooth: bool,
    alpha: u8,
    tint: Option<[u8; 4]>,
    /// Tile pixels to picture pixels.
    inv: Affine,
}

impl Sampler<'_> {
    #[inline]
    fn texel(&self, x: i64, y: i64) -> [u8; 4] {
        let wrap = |v: i64, lo: i64, hi: i64, repeat: bool| {
            if repeat {
                lo + (v - lo).rem_euclid(hi - lo)
            } else {
                v.clamp(lo, hi - 1)
            }
        };
        let [x0, y0, x1, y1] = self.region;
        let x = wrap(x, x0, x1, self.repeat[0]) as usize;
        let y = wrap(y, y0, y1, self.repeat[1]) as usize;
        let i = (y * self.width + x) * self.channels;
        let mut t = if self.channels == 1 {
            [self.pixels[i]; 4]
        } else {
            [
                self.pixels[i],
                self.pixels[i + 1],
                self.pixels[i + 2],
                self.pixels[i + 3],
            ]
        };
        if let Some(tint) = self.tint {
            for (c, k) in t.iter_mut().zip(tint) {
                *c = mul_u8(*c, k);
            }
        }
        t
    }

    fn sample(&self, p: Point) -> [u8; 4] {
        let q = self.inv * p;
        let px = if self.smooth {
            let (fx, fy) = (q.x - 0.5, q.y - 0.5);
            let (ix, iy) = (fx.floor(), fy.floor());
            let (tx, ty) = ((fx - ix) as f32, (fy - iy) as f32);
            let (ix, iy) = (ix as i64, iy as i64);
            let a = self.texel(ix, iy);
            let b = self.texel(ix + 1, iy);
            let c = self.texel(ix, iy + 1);
            let d = self.texel(ix + 1, iy + 1);
            core::array::from_fn(|k| {
                let top = f32::from(a[k]) + (f32::from(b[k]) - f32::from(a[k])) * tx;
                let bottom = f32::from(c[k]) + (f32::from(d[k]) - f32::from(c[k])) * tx;
                (top + (bottom - top) * ty + 0.5) as u8
            })
        } else {
            self.texel(q.x.floor() as i64, q.y.floor() as i64)
        };
        if self.alpha == 255 {
            px
        } else {
            px.map(|c| mul_u8(c, self.alpha))
        }
    }
}

/// A rounded rectangle blurred by a Gaussian, in its own coordinates: the
/// Gaussian across, times the part of the Gaussian down that falls within
/// the rectangle's column there, integrated across.
struct BlurredBox {
    rect: Rect,
    radius: f64,
    sigma: f64,
    color: [u8; 4],
    /// Tile pixels to the rectangle's coordinates.
    inv: Affine,
}

/// Abramowitz and Stegun's 7.1.26, within 1.5e-7 of erf.
fn erf(x: f64) -> f64 {
    let (sign, x) = if x < 0.0 { (-1.0, -x) } else { (1.0, x) };
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let poly = t
        * (0.254_829_592
            + t * (-0.284_496_736
                + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    sign * (1.0 - poly * (-x * x).exp())
}

/// The normal distribution's CDF at `z` standard deviations.
fn phi(z: f64) -> f64 {
    0.5 * (1.0 + erf(z * core::f64::consts::FRAC_1_SQRT_2))
}

impl BlurredBox {
    /// Samples across each corner's quarter circle.
    const CORNER_SAMPLES: usize = 8;

    fn at(&self, p: Point) -> [u8; 4] {
        let a = self.alpha(self.inv * p);
        let a = (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        self.color.map(|c| mul_u8(c, a))
    }

    fn alpha(&self, q: Point) -> f64 {
        let Rect { x0, y0, x1, y1 } = self.rect;
        let (s, r) = (self.sigma, self.radius);
        let reach = 4.0 * s;
        let (a, b) = ((q.x - reach).max(x0), (q.x + reach).min(x1));
        if a >= b {
            return 0.0;
        }
        // How much of the Gaussian down at `u` falls within the column.
        let column = |u: f64| {
            let d = (x0 + r - u).max(u - (x1 - r)).max(0.0);
            let e = if d > 0.0 {
                r - (r * r - d * d).max(0.0).sqrt()
            } else {
                0.0
            };
            phi((y1 - e - q.y) / s) - phi((y0 + e - q.y) / s)
        };
        // How much of the Gaussian across falls between `u0` and `u1`.
        let mass = |u0: f64, u1: f64| phi((u1 - q.x) / s) - phi((u0 - q.x) / s);
        let mut total = 0.0;
        for (p0, p1, curved) in [
            (x0, x0 + r, true),
            (x0 + r, x1 - r, false),
            (x1 - r, x1, true),
        ] {
            let (p0, p1) = (p0.max(a), p1.min(b));
            if p0 >= p1 {
                continue;
            }
            if !curved {
                total += mass(p0, p1) * column(0.5 * (p0 + p1));
                continue;
            }
            let step = (p1 - p0) / Self::CORNER_SAMPLES as f64;
            for k in 0..Self::CORNER_SAMPLES {
                let u0 = p0 + step * k as f64;
                total += mass(u0, u0 + step) * column(u0 + 0.5 * step);
            }
        }
        total
    }
}

/// One tile's drawing: the tile, the glyph seam and the counts.
struct Painter<'r, G> {
    tile: &'r mut Tile,
    glyphs: &'r mut G,
    stats: &'r mut TileStats,
}

impl<G: GlyphMasks> Painter<'_, G> {
    fn draw(&mut self, view: &FrameView<'_>, at: PixelRect) {
        let snap = view.snapshot;
        let base = Affine::translate((-f64::from(at.x), -f64::from(at.y)))
            * Affine::scale(f64::from(view.scale_factor))
            * Affine::translate((-snap.viewport.x0, -snap.viewport.y0));
        let canvas = Rect::new(0.0, 0.0, f64::from(at.width), f64::from(at.height));
        let meets = |r: Rect| r.inflate(CULL_MARGIN, CULL_MARGIN).overlaps(canvas);
        let mut clip: Option<Option<ClipId>> = None;
        for item in &snap.items {
            let Some(list) = &item.list else { continue };
            let to_device = base * item.world;
            if !meets(bbox_of(to_device, list.bounds())) {
                continue;
            }
            if let Some(id) = item.clip
                && !meets(bbox_of(base, snap.clip(id).bbox))
            {
                continue;
            }
            if clip != Some(item.clip) {
                self.tile.set_clip(snap, item.clip, base);
                clip = Some(item.clip);
            }
            self.stats.items += 1;
            for op in list.ops() {
                if meets(bbox_of(to_device, op.bounds())) {
                    self.op(op, item.opacity, to_device);
                }
            }
        }
    }

    /// The shade of a [`Paint`], faded by `opacity`; `None` for an image
    /// paint, which no painter draws.
    fn paint(&mut self, paint: &Paint, opacity: f32, to_device: Affine) -> Option<Shade<'static>> {
        match paint {
            Paint::Solid(c) => Some(Shade::Solid(c.with_opacity(opacity).to_premul_u8())),
            Paint::LinearGradient(g) => Some(Shade::Gradient {
                lut: lut(|t| g.color_at(t), opacity),
                geometry: GradientGeometry::Linear {
                    start: g.start,
                    end: g.end,
                },
                spread: Spread::Pad,
                inv: invert(to_device)?,
            }),
            Paint::Image(_) => {
                self.stats.image_paints += 1;
                None
            }
        }
    }

    fn fill(
        &mut self,
        els: impl IntoIterator<Item = PathEl>,
        t: Affine,
        rule: FillRule,
        aa: bool,
        shade: &Shade<'_>,
    ) {
        self.fill_within(els, t, rule, aa, shade, FLATTEN_TOLERANCE);
    }

    /// [`Self::fill`], with the curves within `tolerance` device pixels.
    fn fill_within(
        &mut self,
        els: impl IntoIterator<Item = PathEl>,
        t: Affine,
        rule: FillRule,
        aa: bool,
        shade: &Shade<'_>,
        tolerance: f64,
    ) {
        self.tile.cov.path_within(els, t, tolerance);
        self.tile.fill(rule, aa, shade);
    }

    fn op(&mut self, op: &DrawOp, opacity: f32, to_device: Affine) {
        self.stats.ops += 1;
        match op {
            DrawOp::Rect {
                rect,
                radii,
                fill,
                border,
                aa,
            } => {
                if !fill.is_invisible()
                    && let Some((area, area_radii)) =
                        fill_area(*rect, *radii, border.as_ref(), opacity)
                    && let Some(shade) = self.paint(fill, opacity, to_device)
                {
                    let shape = rounded(area, area_radii);
                    let els = shape.path_elements(ARC_TOLERANCE);
                    self.fill(els, to_device, FillRule::NonZero, *aa, &shade);
                }
                if let Some(b) = border
                    && b.width > 0.0
                    && !b.paint.is_invisible()
                    && let Some(shade) = self.paint(&b.paint, opacity, to_device)
                {
                    let outer = rounded(*rect, *radii);
                    let inner_rect = rect.inset(-f64::from(b.width));
                    // A border thicker than half the rect fills it completely.
                    if inner_rect.width() > 0.0 && inner_rect.height() > 0.0 {
                        let inner = rounded(inner_rect, radii.map(|r| (r - b.width).max(0.0)));
                        let els = outer
                            .path_elements(ARC_TOLERANCE)
                            .chain(inner.path_elements(ARC_TOLERANCE));
                        self.fill(els, to_device, FillRule::EvenOdd, *aa, &shade);
                    } else {
                        let els = outer.path_elements(ARC_TOLERANCE);
                        self.fill(els, to_device, FillRule::NonZero, *aa, &shade);
                    }
                }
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
                let grown = rect.inset(f64::from(*spread));
                let radius = f64::from(radii.iter().copied().fold(0.0_f32, f32::max) + *spread);
                let radius = radius.clamp(0.0, grown.width().min(grown.height()) / 2.0);
                // Gaussian sigma is half the CSS-style blur width.
                let sigma = f64::from(*blur / 2.0);
                let color = c.to_premul_u8();
                // NaN, from a NaN blur, is drawn sharp too.
                if sigma.is_nan() || sigma <= 1e-3 {
                    let shape = RoundedRect::new(grown.x0, grown.y0, grown.x1, grown.y1, radius);
                    let els = shape.path_elements(ARC_TOLERANCE);
                    self.fill(
                        els,
                        to_device,
                        FillRule::NonZero,
                        true,
                        &Shade::Solid(color),
                    );
                    return;
                }
                let Some(inv) = invert(to_device) else { return };
                let shade = Shade::Shadow(BlurredBox {
                    rect: grown,
                    radius,
                    sigma,
                    color,
                    inv,
                });
                // As far as the op's bounds reach, so a frame's damage
                // holds all of it.
                let area = op.bounds();
                self.fill(
                    area.path_elements(ARC_TOLERANCE),
                    to_device,
                    FillRule::NonZero,
                    true,
                    &shade,
                );
            }
            DrawOp::Path { path, style, paint } => {
                let Some(shade) = self.paint(paint, opacity, to_device) else {
                    return;
                };
                let els = path.elements().iter().copied();
                match style {
                    PathStyle::Fill => self.fill(els, to_device, FillRule::NonZero, true, &shade),
                    PathStyle::FillEvenOdd => {
                        self.fill(els, to_device, FillRule::EvenOdd, true, &shade);
                    }
                    PathStyle::Stroke { width } => {
                        let stroke = Stroke::new(f64::from(*width));
                        if !stroke_is_visible(&stroke) {
                            return;
                        }
                        let tolerance = local_tolerance(to_device, STROKE_TOLERANCE);
                        let outline = stroke_outline(path, &stroke, tolerance);
                        let els = outline.elements().iter().copied();
                        self.fill(els, to_device, FillRule::NonZero, true, &shade);
                    }
                }
            }
            DrawOp::Shape { path, style, brush } => {
                if opacity <= 0.0 || path.elements().is_empty() {
                    return;
                }
                let image;
                let shade = match resolve(brush) {
                    Resolved::Nothing => return,
                    Resolved::Solid(c) => Shade::Solid(c.with_opacity(opacity).to_premul_u8()),
                    Resolved::Gradient(g) => {
                        let Some(inv) = invert(to_device * g.transform) else {
                            return;
                        };
                        Shade::Gradient {
                            lut: lut(|t| g.color_at(t), opacity),
                            geometry: g.geometry,
                            spread: match g.geometry {
                                GradientGeometry::Conical { .. } => Spread::Pad,
                                _ => g.spread,
                            },
                            inv,
                        }
                    }
                    Resolved::Image(i) => {
                        image = i.image.data();
                        let Some(inv) = invert(to_device * i.transform) else {
                            return;
                        };
                        let (w, h) = (i.image.width(), i.image.height());
                        Shade::Image(Sampler {
                            pixels: &image,
                            channels: 4,
                            width: w as usize,
                            region: [0, 0, i64::from(w), i64::from(h)],
                            repeat: i.repeat,
                            smooth: i.smooth,
                            alpha: unit_byte(i.opacity * opacity),
                            tint: None,
                            inv,
                        })
                    }
                };
                match style {
                    ShapeStyle::Fill(rule) => {
                        let els = path.elements().iter().copied();
                        self.fill_within(els, to_device, *rule, true, &shade, SHAPE_TOLERANCE);
                    }
                    ShapeStyle::Stroke(stroke) => {
                        if !stroke_is_visible(stroke) {
                            return;
                        }
                        let tolerance = local_tolerance(to_device, SHAPE_TOLERANCE);
                        let outline = stroke_outline(path, stroke, tolerance);
                        let els = outline.elements().iter().copied();
                        let rule = FillRule::NonZero;
                        self.fill_within(els, to_device, rule, true, &shade, SHAPE_TOLERANCE);
                    }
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
                    // As R does: a gradient's first colour.
                    Paint::LinearGradient(g) => {
                        g.stops.first().map_or(Rgba::TRANSPARENT, |s| s.color)
                    }
                    Paint::Image(_) => {
                        self.stats.image_paints += 1;
                        Rgba::TRANSPARENT
                    }
                };
                self.glyphs(
                    run,
                    *origin,
                    decorations,
                    color.with_opacity(opacity),
                    to_device,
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
                self.blit(image, &blit, *smooth, opacity * own, *tint, to_device);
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
                    self.blit(image, &blit, *smooth, opacity, None, to_device);
                }
            }
            DrawOp::Coverage {
                image,
                src,
                dst,
                smooth,
                color,
            } => self.coverage(
                image,
                *src,
                *dst,
                *smooth,
                color.with_opacity(opacity),
                to_device,
            ),
            DrawOp::Text { .. } => self.stats.text += 1,
            DrawOp::Embed { .. } => self.stats.embeds += 1,
            #[cfg(feature = "std")]
            DrawOp::Shader { .. } | DrawOp::View3d { .. } | DrawOp::Backdrop { .. } => {
                self.stats.effects += 1;
            }
            DrawOp::Blend { ops, .. } => {
                // T cannot read back what lies beneath a group, so the ops
                // are laid down one by one, faded as outside a group.
                self.stats.blends_normal += 1;
                for op in ops.iter() {
                    self.op(op, opacity, to_device);
                }
            }
        }
    }

    /// A run's glyphs from the seam, and its decorations.
    fn glyphs(
        &mut self,
        run: &GlyphRun,
        origin: kurbo::Vec2,
        decorations: &Decorations,
        color: Rgba,
        to_device: Affine,
    ) {
        if color.is_transparent() {
            return;
        }
        let premul = color.to_premul_u8();
        let snapped = Affine::translate((
            0.0,
            baseline_snap(to_device, f64::from(run.baseline) + origin.y),
        )) * to_device;
        let canvas = Rect::new(0.0, 0.0, self.tile.w as f64, self.tile.h as f64);
        let ink = snapped.transform_rect_bbox(run.bounds + origin);
        if ink.inflate(CULL_MARGIN, CULL_MARGIN).overlaps(canvas) {
            let [sx, _, _, sy, _, _] = snapped.as_coeffs();
            if is_upright(snapped) && (sx - sy).abs() <= 1e-6 * sx.max(sy) {
                let size_px = (f64::from(run.font_size) * sy) as f32;
                for g in &run.glyphs {
                    let at = origin + kurbo::Vec2::new(f64::from(g.x), f64::from(g.y));
                    let o = snapped * Point::new(at.x, at.y);
                    let (fx, fy) = (o.x.floor(), o.y.floor());
                    let phase = [(o.x - fx) as f32, (o.y - fy) as f32];
                    match self.glyphs.mask(run, g.id, size_px, phase) {
                        Some(mask) => {
                            let x = fx as i64 + i64::from(mask.left);
                            let y = fy as i64 + i64::from(mask.top);
                            self.tile.mask(&mask, x, y, premul);
                        }
                        None => self.stats.glyphs_missing += 1,
                    }
                }
            } else {
                self.stats.glyphs_not_upright += run.glyphs.len() as u32;
            }
        }
        let shade = Shade::Solid(premul);
        for bar in decorations.bars() {
            match snap_bar(to_device, bar + origin) {
                Some(device) => {
                    let els = device.path_elements(ARC_TOLERANCE);
                    self.fill(els, Affine::IDENTITY, FillRule::NonZero, true, &shade);
                }
                None => {
                    let els = (bar + origin).path_elements(ARC_TOLERANCE);
                    self.fill(els, to_device, FillRule::NonZero, true, &shade);
                }
            }
        }
    }

    /// One rectangle of a picture, as R's `fill_blit` draws it.
    fn blit(
        &mut self,
        image: &ImageHandle,
        blit: &ImageBlit,
        smooth: bool,
        opacity: f32,
        tint: Option<Rgba>,
        to_device: Affine,
    ) {
        let (iw, ih) = (image.width(), image.height());
        if !blit.is_visible() || opacity <= 0.0 || iw == 0 || ih == 0 {
            return;
        }
        // A part that repeats, or must not pick up its neighbours' colours,
        // is read from that part alone.
        let alone = (blit.isolate || blit.cover.is_some()) && blit.src != image.rect();
        let region = if alone {
            let s = blit.src;
            [
                s.x0.floor().max(0.0) as i64,
                s.y0.floor().max(0.0) as i64,
                s.x1.ceil().min(f64::from(iw)) as i64,
                s.y1.ceil().min(f64::from(ih)) as i64,
            ]
        } else {
            [0, 0, i64::from(iw), i64::from(ih)]
        };
        if region[2] <= region[0] || region[3] <= region[1] {
            return;
        }
        let (src, dst) = (blit.src, blit.dst);
        // Picture pixels to node coordinates.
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
        let Some(inv) = invert(to_device * place) else {
            return;
        };
        let data = image.data();
        let shade = Shade::Image(Sampler {
            pixels: &data,
            channels: 4,
            width: iw as usize,
            region,
            repeat: blit.repeats(),
            smooth,
            alpha: unit_byte(opacity),
            tint: tint.map(Rgba::to_premul_u8),
            inv,
        });
        let els = blit.area().path_elements(ARC_TOLERANCE);
        self.fill(els, to_device, FillRule::NonZero, true, &shade);
    }

    /// A rectangle of a coverage image in one colour: a white picture's
    /// blit, tinted, read a byte a pixel.
    fn coverage(
        &mut self,
        image: &CoverageImage,
        src: Rect,
        dst: Rect,
        smooth: bool,
        color: Rgba,
        to_device: Affine,
    ) {
        let (iw, ih) = (image.width(), image.height());
        if color.is_transparent() || iw == 0 || ih == 0 {
            return;
        }
        let blit = image_blit(src, dst, None, [false, false]);
        if !blit.is_visible() {
            return;
        }
        let place = Affine::translate((dst.x0, dst.y0))
            * Affine::scale_non_uniform(dst.width() / src.width(), dst.height() / src.height())
            * Affine::translate((-src.x0, -src.y0));
        let Some(inv) = invert(to_device * place) else {
            return;
        };
        let shade = Shade::Image(Sampler {
            pixels: image.data(),
            channels: 1,
            width: iw as usize,
            region: [0, 0, i64::from(iw), i64::from(ih)],
            repeat: [false, false],
            smooth,
            alpha: 255,
            tint: Some(color.to_premul_u8()),
            inv,
        });
        let els = blit.area().path_elements(ARC_TOLERANCE);
        self.fill(els, to_device, FillRule::NonZero, true, &shade);
    }
}

fn invert(t: Affine) -> Option<Affine> {
    (t.determinant().abs() > f64::EPSILON).then(|| t.inverse())
}

fn local_tolerance(to_device: Affine, device: f64) -> f64 {
    let scale = to_device.determinant().abs().sqrt();
    if scale.is_finite() && scale > 0.0 {
        device / scale
    } else {
        device
    }
}

fn unit_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl<G: GlyphMasks> RenderBackend for TileRenderer<G> {
    type Sink<'a> = Rgb565Target<'a>;

    fn sync(&mut self, _view: &FrameView<'_>) {}

    /// Draws the whole of the target's area.
    fn encode(&mut self, view: &FrameView<'_>, sink: &mut Rgb565Target<'_>) -> EncodeStats {
        let area = sink.area();
        let stats = self.render(view, &[area], sink);
        EncodeStats {
            items: stats.items,
            shapes: stats.ops,
            warnings: stats.not_drawn(),
            ..Default::default()
        }
    }

    fn trim(&mut self, _pressure: MemoryPressure) {
        self.tile = Tile::default();
    }

    /// The whole frame, each 16-bit pixel widened to the nearest 8-bit
    /// colour, opaque.
    fn snapshot_rgba(&mut self, view: &FrameView<'_>) -> Option<RgbaImage> {
        let vp = view.snapshot.viewport;
        let width = (vp.width() * f64::from(view.scale_factor)).ceil() as u32;
        let height = (vp.height() * f64::from(view.scale_factor)).ceil() as u32;
        if width == 0 || height == 0 {
            return None;
        }
        let area = PixelRect::whole(width, height);
        let mut pixels = alloc::vec![0_u16; area.area() as usize];
        let mut target = Rgb565Target::new(&mut pixels, width as usize, area).ok()?;
        self.render(view, &[area], &mut target);
        let mut data = Vec::with_capacity(pixels.len() * 4);
        for p in pixels {
            let [r, g, b] = rgb888(p);
            data.extend_from_slice(&[r, g, b, 255]);
        }
        Some(RgbaImage {
            width,
            height,
            data,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_565_round_trip_keeps_every_step() {
        for p in 0..=u16::MAX {
            assert_eq!(rgb565(rgb888(p)), p, "{p:#06x}");
        }
    }

    #[test]
    fn a_square_on_whole_pixels_covers_them_wholly() {
        let mut path = BezPath::new();
        path.move_to((1.0, 1.0));
        path.line_to((3.0, 1.0));
        path.line_to((3.0, 3.0));
        path.line_to((1.0, 3.0));
        path.close_path();
        let m = AlphaMask::of_path(&path, Affine::IDENTITY, FillRule::NonZero);
        assert_eq!((m.left, m.top, m.width, m.height), (1, 1, 2, 2));
        assert_eq!(m.coverage, [255; 4]);
    }

    #[test]
    fn half_a_pixel_is_half_covered() {
        let mut path = BezPath::new();
        path.move_to((0.0, 0.0));
        path.line_to((0.5, 0.0));
        path.line_to((0.5, 1.0));
        path.line_to((0.0, 1.0));
        path.close_path();
        let m = AlphaMask::of_path(&path, Affine::translate((4.0, 0.0)), FillRule::NonZero);
        assert_eq!(m.coverage, [128]);
    }

    #[test]
    fn a_diagonal_halves_its_pixels() {
        // A right triangle over a 4x4 square: the diagonal's pixels half
        // covered, those below it wholly.
        let mut path = BezPath::new();
        path.move_to((0.0, 0.0));
        path.line_to((4.0, 4.0));
        path.line_to((0.0, 4.0));
        path.close_path();
        let m = AlphaMask::of_path(&path, Affine::IDENTITY, FillRule::NonZero);
        for r in 0..4 {
            for c in 0..4 {
                let want = match c.cmp(&r) {
                    core::cmp::Ordering::Less => 255,
                    core::cmp::Ordering::Equal => 128,
                    core::cmp::Ordering::Greater => 0,
                };
                assert_eq!(m.coverage[r * 4 + c], want, "row {r} column {c}");
            }
        }
    }

    #[test]
    fn even_odd_leaves_the_hole() {
        let mut path = BezPath::new();
        for (a, b) in [(0.0, 6.0), (2.0, 4.0)] {
            path.move_to((a, a));
            path.line_to((b, a));
            path.line_to((b, b));
            path.line_to((a, b));
            path.close_path();
        }
        let even = AlphaMask::of_path(&path, Affine::IDENTITY, FillRule::EvenOdd);
        let nonzero = AlphaMask::of_path(&path, Affine::IDENTITY, FillRule::NonZero);
        assert_eq!(even.coverage[3 * 6 + 3], 0);
        assert_eq!(nonzero.coverage[3 * 6 + 3], 255);
        assert_eq!(even.coverage[6 + 1], 255);
    }

    #[test]
    fn a_shape_past_the_tile_still_fills_it() {
        let mut c = Coverage::default();
        c.reset(4, 2);
        c.path(
            Rect::new(-10.0, -10.0, 10.0, 10.0).path_elements(0.1),
            Affine::IDENTITY,
        );
        let mut seen = alloc::vec![0_u8; 8];
        c.sweep(FillRule::NonZero, true, true, |r, col, a| {
            seen[r * 4 + col] = a
        });
        assert_eq!(seen, [255; 8]);
    }

    #[test]
    fn the_blurred_box_is_half_strength_on_a_long_edge() {
        let b = BlurredBox {
            rect: Rect::new(0.0, 0.0, 1000.0, 1000.0),
            radius: 0.0,
            sigma: 4.0,
            color: [255; 4],
            inv: Affine::IDENTITY,
        };
        assert!((b.alpha(Point::new(500.0, 0.0)) - 0.5).abs() < 1e-4);
        assert!((b.alpha(Point::new(500.0, 500.0)) - 1.0).abs() < 1e-4);
        assert!(b.alpha(Point::new(500.0, -20.0)) < 1e-4);
    }

    fn rect(x: u32, y: u32, width: u32, height: u32) -> PixelRect {
        PixelRect {
            x,
            y,
            width,
            height,
        }
    }

    /// The parts [`uncovered`] gives of each rectangle in turn, less those
    /// before it.
    fn parts(damage: &[PixelRect]) -> Vec<PixelRect> {
        let mut out = Vec::new();
        for (i, r) in damage.iter().enumerate() {
            uncovered(*r, &damage[..i], |p| out.push(p));
        }
        out
    }

    #[test]
    fn overlapping_damage_is_cut_into_disjoint_parts() {
        let cases: [&[PixelRect]; 5] = [
            &[rect(0, 0, 10, 10), rect(5, 5, 10, 10)],
            &[rect(0, 0, 10, 10), rect(0, 0, 10, 10)],
            &[rect(2, 2, 4, 4), rect(0, 0, 10, 10)],
            &[rect(0, 4, 20, 2), rect(4, 0, 2, 20), rect(0, 0, 20, 20)],
            &[rect(0, 0, 4, 4), rect(10, 10, 4, 4)],
        ];
        for damage in cases {
            let parts = parts(damage);
            let mut seen = [[0_u8; 32]; 32];
            for p in &parts {
                assert!(p.width > 0 && p.height > 0, "{p:?} of {damage:?}");
                for y in p.y..p.y + p.height {
                    for x in p.x..p.x + p.width {
                        seen[y as usize][x as usize] += 1;
                    }
                }
            }
            for (y, row) in seen.iter().enumerate() {
                for (x, n) in row.iter().enumerate() {
                    let (x, y) = (x as u32, y as u32);
                    let inside = damage
                        .iter()
                        .any(|r| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height);
                    assert_eq!(
                        *n,
                        u8::from(inside),
                        "({x}, {y}) in {parts:?} of {damage:?}"
                    );
                }
            }
        }
        // Damage with no overlap is drawn as it was given.
        assert_eq!(
            parts(&[rect(0, 0, 4, 4), rect(2, 6, 4, 4)]),
            [rect(0, 0, 4, 4), rect(2, 6, 4, 4)]
        );
    }

    #[test]
    fn a_gradient_past_its_end_keeps_the_last_colour() {
        assert_eq!(lut_index(0.0), 0);
        assert_eq!(lut_index(1.0), 255);
        assert_eq!(lut_index(1.0 + f32::EPSILON), 255);
        assert_eq!(lut_index(1.01), 255);
        assert_eq!(lut_index(-0.5), 0);
        assert_eq!(lut_index(f32::NAN), 0);
    }

    #[test]
    fn a_target_too_small_is_refused() {
        let mut px = [0_u16; 10];
        let area = PixelRect {
            x: 0,
            y: 0,
            width: 4,
            height: 3,
        };
        assert!(matches!(
            Rgb565Target::new(&mut px, 4, area),
            Err(TileError::TooSmall { needed: 12, .. })
        ));
        assert!(matches!(
            Rgb565Target::new(&mut px, 3, area),
            Err(TileError::Stride { .. })
        ));
    }
}
