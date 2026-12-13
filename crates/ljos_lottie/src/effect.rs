//! A layer's effects (`ef`), applied to what the layer drew, one after
//! another in their order.
//!
//! The colour effects (Fill, Tint, Tritone) map colours: those of the
//! ops' brushes, each stop of a gradient and each pixel of a picture, so a
//! layer stays shapes and stays sharp at any scale. Gaussian Blur and Drop
//! Shadow need the layer as pixels: its ops are drawn on the processor by
//! the painter `Canvas` draws with ([`CanvasPainter`]), one pixel to a
//! unit of the coordinates the frame was asked in, then blurred and drawn
//! back as a picture.
//!
//! The numbers are those of ThorVG and lottie-web, the players the
//! conformance suite compares with: a blurriness is three tenths of a
//! standard deviation, scaled as the layer is; the blur is three box
//! blurs, Kovesi's almost-Gaussian, as ThorVG's is; a drop shadow's
//! opacity runs to 255 and its direction turns clockwise from straight
//! up; luma weighs the channels as BT.709 does.

use std::sync::Arc;

use ljos::item::kurbo::{Affine, Rect, Shape as _, Vec2};
use ljos::item::{
    Brush, BrushGradient, CanvasPaint, CanvasPainter, DrawState, FillRule, ImageBrush, ImageHandle,
    Rgba, ShapeStyle,
};

use crate::model::{Effect, Prop};
use crate::render::{Op, TOLERANCE, color};

/// After Effects' blurriness to a Gaussian's standard deviation, as
/// ThorVG converts it.
const BLUR_TO_SIGMA: f64 = 0.3;

/// The most pixels one layer is drawn into for a blur or a shadow; a
/// larger layer is drawn without the effect rather than fill the memory.
const MAX_PIXELS: f64 = 4096.0 * 4096.0;

/// The longest side [`CanvasPainter`] draws: it cuts a longer one, so a
/// picture asked longer would not be the size it is indexed as.
const MAX_SIDE: f64 = u16::MAX as f64;

const TINT: i64 = 20;
const FILL: i64 = 21;
const TRITONE: i64 = 23;
const DROP_SHADOW: i64 = 25;
const GAUSSIAN_BLUR: i64 = 29;

/// Applies `effects` at `t` to `ops`, what a layer whose matrix is
/// `world` drew. `area` is what the frame shows: nothing outside it is
/// drawn into pixels, only what blurs into it.
pub(crate) fn apply(effects: &[Effect], t: f64, world: Affine, area: Rect, ops: &mut Vec<Op>) {
    for effect in effects.iter().filter(|e| e.enabled) {
        if ops.is_empty() {
            return;
        }
        let c = &effect.controls;
        match effect.kind {
            FILL => {
                let map = ColorMap::Fill {
                    color: rgb(c, 2, t),
                    opacity: num(c, 6, t, 1.0).clamp(0.0, 1.0) as f32,
                };
                recolour(ops, &map);
            }
            TINT => {
                let map = ColorMap::Tint {
                    black: rgb(c, 0, t),
                    white: rgb(c, 1, t),
                    amount: (num(c, 2, t, 100.0) / 100.0).clamp(0.0, 1.0) as f32,
                };
                recolour_drawn(ops, &map, area);
            }
            TRITONE => {
                let map = ColorMap::Tritone {
                    bright: rgb(c, 0, t),
                    mid: rgb(c, 1, t),
                    dark: rgb(c, 2, t),
                    blend: (num(c, 3, t, 0.0) / 100.0).clamp(0.0, 1.0) as f32,
                };
                recolour_drawn(ops, &map, area);
            }
            GAUSSIAN_BLUR => {
                let sigma = num(c, 0, t, 0.0).max(0.0) * BLUR_TO_SIGMA * x_scale(world);
                // 1 both ways, 2 across only, 3 down only.
                let dimensions = num(c, 1, t, 1.0).round() as i64;
                let (across, down) = (dimensions != 3, dimensions != 2);
                if let Some(op) = blurred(ops, area, sigma, across, down) {
                    *ops = vec![op];
                }
            }
            DROP_SHADOW => {
                let opacity = (num(c, 1, t, 127.5) / 255.0).clamp(0.0, 1.0);
                let angle = num(c, 2, t, 135.0).to_radians();
                let distance = num(c, 3, t, 5.0);
                let sigma = num(c, 4, t, 0.0).max(0.0) * BLUR_TO_SIGMA * x_scale(world);
                // Clockwise from straight up, turned and scaled as the layer
                // is but not moved.
                let [a, b, cc, d, _, _] = world.as_coeffs();
                let (x, y) = (distance * angle.sin(), -distance * angle.cos());
                let offset = Vec2::new(a * x + cc * y, b * x + d * y);
                let [r, g, bl] = rgb(c, 0, t);
                let shadow = Shadow {
                    color: Rgba::from_straight(r, g, bl, opacity as f32),
                    offset,
                    sigma,
                };
                if let Some(op) = shadowed(ops, area, shadow) {
                    ops.insert(0, op);
                }
            }
            _ => {}
        }
    }
}

fn num(controls: &[Prop], i: usize, t: f64, or: f64) -> f64 {
    controls.get(i).map_or(or, |p| p.num(t, 0, or))
}

fn rgb(controls: &[Prop], i: usize, t: f64) -> [f32; 3] {
    let v = controls
        .get(i)
        .map(|p| p.at(t).into_owned())
        .unwrap_or_default();
    color(&v).map(|c| c.clamp(0.0, 1.0) as f32)
}

/// How much `m` stretches its x axis, which ThorVG scales a blur by.
fn x_scale(m: Affine) -> f64 {
    let [a, _, c, ..] = m.as_coeffs();
    a.hypot(c)
}

/// What a colour effect does to one colour.
enum ColorMap {
    /// One colour, the layer's coverage scaled by `opacity`.
    Fill { color: [f32; 3], opacity: f32 },
    /// Black to `black`, white to `white`, by luma; `amount` of it over
    /// the colour as it was.
    Tint {
        black: [f32; 3],
        white: [f32; 3],
        amount: f32,
    },
    /// Luma 0 to `dark`, a half to `mid`, 1 to `bright`; `blend` of the
    /// colour as it was over it.
    Tritone {
        bright: [f32; 3],
        mid: [f32; 3],
        dark: [f32; 3],
        blend: f32,
    },
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn luma([r, g, b]: [f32; 3]) -> f32 {
    (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0)
}

impl ColorMap {
    /// Maps a straight colour.
    fn straight(&self, rgb: [f32; 3], a: f32) -> ([f32; 3], f32) {
        match *self {
            Self::Fill { color, opacity } => (color, a * opacity),
            Self::Tint {
                black,
                white,
                amount,
            } => (mix(rgb, mix(black, white, luma(rgb)), amount), a),
            Self::Tritone {
                bright,
                mid,
                dark,
                blend,
            } => {
                let l = luma(rgb);
                let toned = if l < 0.5 {
                    mix(dark, mid, l * 2.0)
                } else {
                    mix(mid, bright, (l - 0.5) * 2.0)
                };
                (mix(toned, rgb, blend), a)
            }
        }
    }

    fn rgba(&self, c: Rgba) -> Rgba {
        if c.a <= 0.0 {
            return c;
        }
        let ([r, g, b], a) = self.straight([c.r / c.a, c.g / c.a, c.b / c.a], c.a);
        Rgba::from_straight(r, g, b, a)
    }

    /// Maps premultiplied 8-bit pixels.
    fn pixels(&self, image: &ImageHandle) -> Option<ImageHandle> {
        let mut data = image.data().to_vec();
        for px in data.as_chunks_mut::<4>().0 {
            let [r, g, b, a] = px.map(|c| f32::from(c) / 255.0);
            let c = self.rgba(Rgba::from_premul(r, g, b, a));
            *px = [c.r, c.g, c.b, c.a].map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8);
        }
        ImageHandle::from_premultiplied(image.width(), image.height(), data).ok()
    }
}

/// Maps the colours of the layer as drawn. Where a translucent op lies
/// over another, mapping each op's colours is not the same (a Tritone maps
/// black at half opacity over white to its midtone, not to a blend of its
/// shadow and highlight), so the layer is drawn into pixels and those are
/// mapped; otherwise the ops stay shapes. Fill needs neither: it keeps no
/// colour of what it paints, and the coverage of ops one over another is
/// the layer's.
fn recolour_drawn(ops: &mut Vec<Op>, map: &ColorMap, area: Rect) {
    let rect = overlapping(ops)
        .then(|| pixel_rect(ops, |b| b, area, 0.0))
        .flatten();
    let Some(mut px) = rect.and_then(|r| draw(ops, r)) else {
        recolour(ops, map);
        return;
    };
    for p in px.channels.as_chunks_mut::<4>().0 {
        let c = map.rgba(Rgba::from_premul(p[0], p[1], p[2], p[3]));
        *p = [c.r, c.g, c.b, c.a];
    }
    if let Some(op) = picture_op(&px) {
        *ops = vec![op];
    }
}

/// Whether a translucent op of `ops` (bottom first) lies over another.
fn overlapping(ops: &[Op]) -> bool {
    let reach = |op: &Op| {
        let r = op.style.reach();
        op.path.bounding_box().inflate(r, r)
    };
    ops.iter().enumerate().skip(1).any(|(i, op)| {
        let over = reach(op);
        !opaque(&op.brush)
            && ops[..i]
                .iter()
                .any(|below| over.intersect(reach(below)).area() > 0.0)
    })
}

fn opaque(brush: &Brush) -> bool {
    match brush {
        Brush::Solid(c) => c.a >= 1.0,
        Brush::Gradient(g) => g.stops.iter().all(|s| s.color.a >= 1.0),
        Brush::Image(i) => i.opacity >= 1.0 && i.image.is_opaque(),
    }
}

fn recolour(ops: &mut [Op], map: &ColorMap) {
    for op in ops {
        op.brush = match &op.brush {
            Brush::Solid(c) => Brush::Solid(map.rgba(*c)),
            Brush::Gradient(g) => {
                let mut g = BrushGradient::clone(g);
                for stop in &mut g.stops {
                    stop.color = map.rgba(stop.color);
                }
                Brush::Gradient(Arc::new(g))
            }
            Brush::Image(i) => {
                let Some(image) = map.pixels(&i.image) else {
                    continue;
                };
                Brush::Image(Arc::new(ImageBrush {
                    image,
                    ..ImageBrush::clone(i)
                }))
            }
        };
    }
}

/// The whole pixels around what `ops` draw, grown by `grow` and kept to
/// `area` grown by `reach`: nothing further out shows or blurs in.
fn pixel_rect(ops: &[Op], grow: impl Fn(Rect) -> Rect, area: Rect, reach: f64) -> Option<Rect> {
    let drawn = ops
        .iter()
        .map(|op| {
            let r = op.style.reach();
            op.path.bounding_box().inflate(r, r)
        })
        .reduce(|a, b| a.union(b))?;
    let r = grow(drawn).intersect(area.inflate(reach, reach)).expand();
    let side = |s: f64| s > 0.0 && s <= MAX_SIDE;
    let fits = side(r.width()) && side(r.height()) && r.area() <= MAX_PIXELS;
    fits.then_some(r)
}

/// A layer drawn into the pixels of `rect`, `w` by `h` of them:
/// premultiplied channels, 0 to 1.
struct Pixels {
    rect: Rect,
    w: usize,
    h: usize,
    channels: Vec<f32>,
}

/// `ops` drawn into the pixels of `rect`, or `None` when the painter
/// cannot hold that many: every buffer is then sized and indexed as the
/// painter allocated, never as asked.
fn draw(ops: &[Op], rect: Rect) -> Option<Pixels> {
    let mut painter = CanvasPainter::new(rect.width() as u32, rect.height() as u32);
    let (w, h) = painter.size();
    if f64::from(w) != rect.width() || f64::from(h) != rect.height() {
        return None;
    }
    let shift = Affine::translate(-rect.origin().to_vec2());
    let st = DrawState {
        transform: shift,
        ..DrawState::default()
    };
    for op in ops {
        let path = shift * op.path.as_ref();
        let paint = CanvasPaint::Brush(op.brush.clone());
        match &op.style {
            ShapeStyle::Fill(rule) => painter.fill(&path, *rule, &paint, &st),
            ShapeStyle::Stroke(stroke) => painter.stroke(&path, stroke, &paint, &st),
        }
    }
    let (w, h) = (w as usize, h as usize);
    let channels = match painter.picture() {
        Some(p) if (p.width(), p.height()) == painter.size() => {
            p.data().iter().map(|&c| f32::from(c) / 255.0).collect()
        }
        Some(_) => return None,
        None => vec![0.0; w * h * 4],
    };
    Some(Pixels {
        rect,
        w,
        h,
        channels,
    })
}

/// A picture of the pixels as an op that draws it where they were drawn.
fn picture_op(px: &Pixels) -> Option<Op> {
    let data = px
        .channels
        .iter()
        .map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8)
        .collect();
    let image = ImageHandle::from_premultiplied(px.w as u32, px.h as u32, data).ok()?;
    let rect = px.rect;
    Some(Op {
        path: Arc::new(rect.to_path(TOLERANCE)),
        style: ShapeStyle::Fill(FillRule::NonZero),
        brush: Brush::Image(Arc::new(ImageBrush {
            image,
            transform: Affine::translate(rect.origin().to_vec2()),
            repeat: [false, false],
            smooth: true,
            opacity: 1.0,
        })),
    })
}

/// What `ops` draw, blurred: one picture in their place.
fn blurred(ops: &[Op], area: Rect, sigma: f64, across: bool, down: bool) -> Option<Op> {
    let radii = box_radii(sigma);
    let r = radii.iter().sum::<usize>() as f64;
    if r == 0.0 || !(across || down) {
        return None;
    }
    let (rx, ry) = (if across { r } else { 0.0 }, if down { r } else { 0.0 });
    let rect = pixel_rect(ops, |b| b.inflate(rx, ry), area, r)?;
    let mut px = draw(ops, rect)?;
    blur(&mut px.channels, px.w, px.h, 4, radii, across, down);
    picture_op(&px)
}

/// A drop shadow's colour (premultiplied, its opacity in its alpha), how
/// far it lies from the layer and how soft it is.
#[derive(Clone, Copy)]
struct Shadow {
    color: Rgba,
    offset: Vec2,
    sigma: f64,
}

/// The shadow `ops` cast: a picture to draw under them.
fn shadowed(ops: &[Op], area: Rect, shadow: Shadow) -> Option<Op> {
    if shadow.color.a <= 0.0 {
        return None;
    }
    // Whole pixels, as ThorVG moves it.
    let offset = Vec2::new(shadow.offset.x.trunc(), shadow.offset.y.trunc());
    let radii = box_radii(shadow.sigma);
    let r = radii.iter().sum::<usize>() as f64;
    if r == 0.0 && offset == Vec2::ZERO {
        return None;
    }
    let rect = pixel_rect(
        ops,
        |b| b.union(b + offset).inflate(r, r),
        area,
        r + offset.hypot(),
    )?;
    let mut px = draw(ops, rect)?;
    let (w, h) = (px.w, px.h);
    // The coverage, moved.
    let (dx, dy) = (offset.x as isize, offset.y as isize);
    let mut alpha = vec![0.0f32; w * h];
    for y in 0..h {
        let Some(sy) = y.checked_add_signed(-dy).filter(|&s| s < h) else {
            continue;
        };
        for x in 0..w {
            if let Some(sx) = x.checked_add_signed(-dx).filter(|&s| s < w) {
                alpha[y * w + x] = px.channels[(sy * w + sx) * 4 + 3];
            }
        }
    }
    blur(&mut alpha, w, h, 1, radii, true, true);
    let c = shadow.color;
    px.channels = alpha
        .iter()
        .flat_map(|&a| [c.r * a, c.g * a, c.b * a, c.a * a])
        .collect();
    picture_op(&px)
}

/// The radii of the three box blurs that together come near a Gaussian
/// of `sigma` (Kovesi, "Fast Almost-Gaussian Filtering").
fn box_radii(sigma: f64) -> [usize; 3] {
    if sigma.is_nan() || sigma <= 0.0 {
        return [0; 3];
    }
    const N: f64 = 3.0;
    let var = sigma * sigma;
    let mut wl = ((12.0 * var / N) + 1.0).sqrt().floor() as i64;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wu = wl + 2;
    let wlf = wl as f64;
    let m = ((12.0 * var - N * wlf * wlf - 4.0 * N * wlf - 3.0 * N) / (-4.0 * wlf - 4.0)).round();
    [0, 1, 2].map(|i| {
        let width = if (i as f64) < m { wl } else { wu };
        ((width - 1) / 2).max(0) as usize
    })
}

/// Blurs `px`, `w` by `h` of `n` channels each, by three box blurs of
/// `radii`, across and down as asked. Outside the picture is transparent.
fn blur(px: &mut [f32], w: usize, h: usize, n: usize, radii: [usize; 3], across: bool, down: bool) {
    let mut line = Vec::new();
    if across {
        for row in px.chunks_exact_mut(w * n) {
            for &r in &radii {
                box_line(row, n, r, &mut line);
            }
        }
    }
    if down {
        let mut column = vec![0.0f32; h * n];
        for x in 0..w {
            for y in 0..h {
                column[y * n..(y + 1) * n].copy_from_slice(&px[(y * w + x) * n..][..n]);
            }
            for &r in &radii {
                box_line(&mut column, n, r, &mut line);
            }
            for y in 0..h {
                px[(y * w + x) * n..][..n].copy_from_slice(&column[y * n..(y + 1) * n]);
            }
        }
    }
}

/// One box blur of radius `r` along a line of `n`-channel values.
fn box_line(values: &mut [f32], n: usize, r: usize, scratch: &mut Vec<f32>) {
    if r == 0 {
        return;
    }
    let len = values.len() / n;
    scratch.clear();
    scratch.extend_from_slice(values);
    let scale = 1.0 / (2 * r + 1) as f32;
    for c in 0..n {
        let at = |i: usize| scratch[i * n + c];
        // The sum of the window around index 0.
        let mut sum: f32 = (0..=r.min(len - 1)).map(at).sum();
        for i in 0..len {
            values[i * n + c] = sum * scale;
            if i + r + 1 < len {
                sum += at(i + r + 1);
            }
            if let Some(j) = i.checked_sub(r) {
                sum -= at(j);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_boxes_come_near_the_sigma() {
        for sigma in [1.0, 2.5, 6.0, 20.0] {
            // A box of radius r has variance r(r + 1) / 3.
            let var: f64 = box_radii(sigma)
                .iter()
                .map(|&r| (r * (r + 1)) as f64 / 3.0)
                .sum();
            assert!((var.sqrt() - sigma).abs() < 0.6, "{sigma}: {}", var.sqrt());
        }
        assert_eq!(box_radii(0.0), [0; 3]);
    }

    #[test]
    fn a_box_blur_keeps_the_total() {
        let mut v = vec![0.0f32; 21];
        v[10] = 1.0;
        let mut scratch = Vec::new();
        box_line(&mut v, 1, 3, &mut scratch);
        let total: f32 = v.iter().sum();
        assert!((total - 1.0).abs() < 1e-5, "{total}");
        assert_eq!(v[7], v[13]);
        assert_eq!(v[6], 0.0);
    }

    /// A layer whose side the painter cannot hold is drawn without the
    /// effects that need it as pixels, not indexed past the painter's
    /// pixels: 65536 by 200 is under `MAX_PIXELS` but past `MAX_SIDE`.
    #[test]
    fn a_layer_too_wide_for_the_painter_keeps_its_shapes() {
        use serde_json::json;
        let wide = Rect::new(0.0, 0.0, 65536.0, 200.0);
        assert!(wide.area() <= MAX_PIXELS);
        let op = |a: f32| Op {
            path: Arc::new(wide.to_path(TOLERANCE)),
            style: ShapeStyle::Fill(FillRule::NonZero),
            brush: Brush::Solid(Rgba::from_straight(1.0, 0.0, 0.0, a)),
        };
        let fixed = |v: serde_json::Value| crate::model::prop(&json!({ "a": 0, "k": v }));
        let effect = |kind, controls| Effect {
            kind,
            enabled: true,
            controls,
        };
        let shadow = effect(
            DROP_SHADOW,
            vec![
                fixed(json!([0, 0, 0, 1])),
                fixed(json!(255)),
                fixed(json!(135)),
                fixed(json!(10)),
                fixed(json!(20)),
            ],
        );
        let blur = effect(GAUSSIAN_BLUR, vec![fixed(json!(20)), fixed(json!(1))]);
        let tint = effect(
            TINT,
            vec![fixed(json!([0, 0, 0, 1])), fixed(json!([1, 1, 1, 1]))],
        );
        for e in [shadow, blur, tint] {
            let mut ops = vec![op(1.0), op(0.5)];
            apply(
                std::slice::from_ref(&e),
                0.0,
                Affine::IDENTITY,
                wide,
                &mut ops,
            );
            assert_eq!(ops.len(), 2, "kind {}", e.kind);
            assert!(ops.iter().all(|o| matches!(o.brush, Brush::Solid(_))));
        }
    }

    #[test]
    fn tritone_meets_its_three_colours() {
        let map = ColorMap::Tritone {
            bright: [1.0, 1.0, 0.0],
            mid: [0.0, 1.0, 0.0],
            dark: [1.0, 0.0, 0.0],
            blend: 0.0,
        };
        assert_eq!(map.straight([0.0; 3], 1.0).0, [1.0, 0.0, 0.0]);
        assert_eq!(map.straight([1.0; 3], 1.0).0, [1.0, 1.0, 0.0]);
        let (mid, _) = map.straight([0.5; 3], 1.0);
        assert!(
            mid.iter()
                .zip([0.0, 1.0, 0.0])
                .all(|(a, b)| (a - b).abs() < 1e-3)
        );
    }
}
