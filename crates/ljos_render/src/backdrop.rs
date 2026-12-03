//! Backdrop materials: what a `BackdropEffect` draws (ARCHITECTURE.md
//! section 7.1.1).
//!
//! Sources, for what the material is meant to look like (no code was read
//! or copied from any implementation of it):
//!
//! * Apple, Human Interface Guidelines, "Materials":
//!   https://developer.apple.com/design/human-interface-guidelines/materials
//! * Apple, SwiftUI `glassEffect(_:in:)`, `Glass`, `GlassEffectContainer`:
//!   https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:)
//!   https://developer.apple.com/documentation/swiftui/glasseffectcontainer
//! * Apple, WWDC25 "Meet Liquid Glass" (session 219) and "Build a SwiftUI
//!   app with the new design" (session 323), the transcripts' prose on
//!   lensing, highlights, adaptivity and merging.
//! * Microsoft, "Acrylic material":
//!   https://learn.microsoft.com/en-us/windows/apps/design/style/acrylic
//! * The dual filter ("dual kawase") blur as Marius Bjørge describes it in
//!   "Bandwidth-Efficient Rendering", SIGGRAPH 2015 (the talk's slides).
//! * The signed distance of a rounded box and the polynomial smooth
//!   minimum, as standard geometry (derived here, not copied).
//! * CIE 1976 L*, for whether what lies beneath reads as light or dark.
//! * docs/research/liquid-glass.md for the measures and their unknowns.
//!
//! The material is general: Apple's Liquid Glass, Fluent's Acrylic and
//! Mica, and an application's own frosted panel are each a choice of the
//! numbers in [`Material`]. Nothing here names egui or a GPU API: B0 hands
//! the op to a host painter as `b0::BackdropPaint`; the shaders
//! that host runs are [`BLUR_WGSL`] and [`GLASS_WGSL`]
//! (`src/shaders/backdrop_*.wgsl`), which follow
//! [`GlassUniforms`] field for field; R draws the same picture on the
//! processor with [`glass_cpu`], the reference the shaders are held to.
//!
//! # The optics, in the order they are applied
//!
//! 1. What was painted before the item, inside [`BackdropOp::sample_region`],
//!    is captured.
//! 2. It is blurred: a gaussian of standard deviation [`Material::blur`]
//!    (as CSS's `backdrop-filter: blur()` means it). The GPU approximates it
//!    with dual-filter passes ([`blur_plan`]); R blurs exactly.
//! 3. Each pixel of the shape reads the blurred picture: within
//!    [`Material::edge`] of the rim it reads further out along the
//!    outward normal, by up to [`Material::lensing`], as a thick convex
//!    lens bends light at its edge; with [`Material::dispersion`] red reads
//!    a little further and blue a little nearer.
//! 4. Saturation, then brightness, then [`Material::tint`] (its hue laid
//!    over, the luminance kept), then [`Material::fill`] over it all, then
//!    grain ([`Material::noise`]).
//! 5. A light rim: the edge band lit where its normal faces
//!    [`Material::light_angle`], more faintly on the opposite side.
//! 6. A glow where the user touches ([`Material::highlight`]).
//! 7. The contrast border, then the shape's antialiased coverage; outside
//!    the shape, the shadow.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use rustc_hash::FxHasher;
use vello_cpu::kurbo::{Affine, Point, Rect, Shape as _, Vec2};

use crate::compose::{FrameSnapshot, bbox_of};
use crate::display_list::{Brush, DrawOp, Paint};
use crate::rgba::Rgba;

/// The most shapes one op merges. The shaders' uniform array has this
/// many; a group with more draws the rest as ops of their own.
pub const MAX_SHAPES: usize = 8;

/// One rounded rectangle of a backdrop, in the item's coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropShape {
    pub rect: Rect,
    /// Corner radii: top left, top right, bottom right, bottom left. Each
    /// is held to half the shorter side, so a large one makes a capsule.
    pub radii: [f32; 4],
}

impl BackdropShape {
    /// `rect` with every corner rounded by `radius`.
    pub fn rounded(rect: Rect, radius: f32) -> Self {
        Self {
            rect,
            radii: [radius; 4],
        }
    }

    /// The radii as they are drawn: none larger than half the shorter side.
    pub fn clamped_radii(&self) -> [f32; 4] {
        let half = (self.rect.width().min(self.rect.height()) / 2.0).max(0.0) as f32;
        self.radii.map(|r| r.clamp(0.0, half))
    }
}

/// How much of the material is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tier {
    /// Everything [`Material`] says.
    #[default]
    Full,
    /// Blur, colour, tint and fill; no lens, dispersion, rim or glow. What
    /// a small device draws, and what a painter that cannot capture at
    /// full rate falls back to.
    BlurOnly,
    /// [`Material::opaque`], no capture at all: what the user who asks
    /// for less transparency sees, and what a painter that cannot capture
    /// draws.
    Opaque,
}

/// A soft shadow around the shape, drawn only outside it, so the glass
/// never darkens with its own shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropShadow {
    pub offset: Vec2,
    /// How far it fades, in logical pixels: about two standard deviations.
    pub blur: f32,
    /// Premultiplied, at its strongest.
    pub color: Rgba,
}

/// The numbers of one material. Every length is in the item's logical
/// pixels; a backend multiplies by the device scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    /// Standard deviation of the gaussian, as CSS `blur()`.
    pub blur: f32,
    /// 1 keeps the colours; 0 is grey; above 1 more vivid.
    pub saturation: f32,
    /// Added to each channel, -1..1.
    pub brightness: f32,
    /// Premultiplied; its alpha is how strongly its hue is laid over.
    pub tint: Rgba,
    /// Premultiplied, drawn over the material.
    pub fill: Rgba,
    /// How far the rim reads outward, at the very edge.
    pub lensing: f32,
    /// How wide the band at the rim is where the lens bends and the light
    /// rim shows.
    pub edge: f32,
    /// 0..1: how far apart red and blue are bent.
    pub dispersion: f32,
    /// 0..1: the strength of the light rim.
    pub rim: f32,
    /// Where the light comes from, in degrees, clockwise from the right
    /// with y pointing down: -90 is from above, -135 from the top left.
    pub light_angle: f32,
    /// 0..1: the touch glow, at [`Self::highlight_at`].
    pub highlight: f32,
    pub highlight_at: Point,
    /// Grain amplitude, 0..1 of a channel (Acrylic's noise is about 0.02).
    pub noise: f32,
    pub tier: Tier,
    /// Premultiplied; what [`Tier::Opaque`] fills the shape with. Drawn
    /// opaque whatever its alpha.
    pub opaque: Rgba,
    /// A line just inside the rim, for users who ask for more contrast:
    /// width in logical pixels and premultiplied colour.
    pub border: Option<(f32, Rgba)>,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            blur: 0.0,
            saturation: 1.0,
            brightness: 0.0,
            tint: Rgba::TRANSPARENT,
            fill: Rgba::TRANSPARENT,
            lensing: 0.0,
            edge: 0.0,
            dispersion: 0.0,
            rim: 0.0,
            light_angle: -45.0,
            highlight: 0.0,
            highlight_at: Point::ZERO,
            noise: 0.0,
            tier: Tier::Full,
            opaque: Rgba::from_straight(0.949, 0.949, 0.949, 1.0),
            border: None,
        }
    }
}

impl Material {
    /// Whether drawing it needs what lies beneath.
    pub fn samples(&self) -> bool {
        self.tier != Tier::Opaque
    }
}

/// What one `BackdropEffect`, or one `BackdropGroup` of them, draws. Held
/// in an `Arc` that stays the same while nothing in it changes, as a
/// backend's caches are keyed on it.
#[derive(Clone, Debug, PartialEq)]
pub struct BackdropOp {
    /// One to [`MAX_SHAPES`] shapes, merged where they come close.
    pub shapes: Vec<BackdropShape>,
    /// The smooth union's width, in logical pixels; 0 keeps the shapes
    /// apart. Two shapes a gap `g` apart are bridged when `smooth` is more
    /// than `2 g`, so `BackdropGroup` sets it to twice its `spacing`: a
    /// gap narrower than the spacing closes, as `GlassEffectContainer`'s
    /// spacing is described.
    pub smooth: f32,
    pub material: Material,
    pub shadow: Option<BackdropShadow>,
}

/// One logical pixel past the shape that antialiasing may reach.
const AA_REACH: f64 = 1.0;

impl BackdropOp {
    /// One shape of one material.
    pub fn single(shape: BackdropShape, material: Material) -> Self {
        Self {
            shapes: vec![shape],
            smooth: 0.0,
            material,
            shadow: None,
        }
    }

    /// The box around the shapes, and the bridges between them.
    pub fn shape_bounds(&self) -> Rect {
        let Some(first) = self.shapes.first() else {
            return Rect::ZERO;
        };
        let b = self
            .shapes
            .iter()
            .skip(1)
            .fold(first.rect, |acc, s| acc.union(s.rect));
        // A smooth union only ever fills in between its shapes, within
        // the box around them all, but the bulge of a bridge reaches a
        // quarter of `smooth` past the shapes' own edges.
        let bulge = f64::from(self.smooth.max(0.0)) / 4.0;
        if self.shapes.len() > 1 {
            b.inflate(bulge, bulge)
        } else {
            b
        }
    }

    /// Where it paints: the shapes, and the shadow around them.
    pub fn bounds(&self) -> Rect {
        let b = self.shape_bounds().inflate(AA_REACH, AA_REACH);
        match &self.shadow {
            Some(s) => {
                let reach = f64::from(s.blur.max(0.0));
                b.union(
                    (self.shape_bounds() + s.offset).inflate(reach + AA_REACH, reach + AA_REACH),
                )
            }
            None => b,
        }
    }

    /// How far beyond the shapes the material reads what lies beneath.
    pub fn reach(&self) -> f64 {
        let m = &self.material;
        if !m.samples() {
            return 0.0;
        }
        let blur = 3.0 * f64::from(m.blur.max(0.0));
        let lens = if m.tier == Tier::Full {
            f64::from(m.lensing.max(0.0))
                * (1.0 + f64::from(m.dispersion.clamp(0.0, 1.0)) * DISPERSION)
        } else {
            0.0
        };
        blur + lens + 2.0 * AA_REACH
    }

    /// What lies beneath that the material reads, in the item's
    /// coordinates: what a painter captures before it draws the op.
    pub fn sample_region(&self) -> Rect {
        let r = self.reach();
        self.shape_bounds().inflate(r, r)
    }

    /// The same op `s` times as large, as [`DrawOp::scaled`] makes it.
    #[must_use]
    pub fn scaled(&self, s: f64) -> Self {
        let sf = s as f32;
        let scale_rect = |r: Rect| Rect::new(r.x0 * s, r.y0 * s, r.x1 * s, r.y1 * s);
        let m = &self.material;
        Self {
            shapes: self
                .shapes
                .iter()
                .map(|sh| BackdropShape {
                    rect: scale_rect(sh.rect),
                    radii: sh.radii.map(|r| r * sf),
                })
                .collect(),
            smooth: self.smooth * sf,
            material: Material {
                blur: m.blur * sf,
                lensing: m.lensing * sf,
                edge: m.edge * sf,
                highlight_at: Point::new(m.highlight_at.x * s, m.highlight_at.y * s),
                border: m.border.map(|(w, c)| (w * sf, c)),
                ..*m
            },
            shadow: self.shadow.map(|sh| BackdropShadow {
                offset: sh.offset * s,
                blur: sh.blur * sf,
                ..sh
            }),
        }
    }

    /// The field of the merged shapes.
    pub fn field(&self) -> Field<'_> {
        Field {
            shapes: &self.shapes[..self.shapes.len().min(MAX_SHAPES)],
            smooth: f64::from(self.smooth.max(0.0)),
        }
    }
}

/// How much further red reads than green, and blue nearer, at full
/// dispersion: a third of the lens. DECISION: chosen by eye from Apple's
/// screenshots, where the fringe is a pixel or two at most; the Mac
/// side-by-side (tools/liquid-glass-reference) is where it is tuned.
pub const DISPERSION: f64 = 0.35;

// ---------------------------------------------------------------------------
// The shape: signed distance, smooth union, normal.

/// The signed distance from `p` to the rounded box `r`, negative inside.
/// Each quadrant takes its own corner's radius.
pub fn rounded_box_distance(p: Point, r: Rect, radii: [f32; 4]) -> f64 {
    let c = r.center();
    let (hx, hy) = (r.width() / 2.0, r.height() / 2.0);
    let (qx, qy) = (p.x - c.x, p.y - c.y);
    // tl, tr, br, bl, picked by the quadrant p lies in.
    let radius = f64::from(match (qx >= 0.0, qy >= 0.0) {
        (false, false) => radii[0],
        (true, false) => radii[1],
        (true, true) => radii[2],
        (false, true) => radii[3],
    })
    .clamp(0.0, hx.min(hy).max(0.0));
    let dx = qx.abs() - hx + radius;
    let dy = qy.abs() - hy + radius;
    let outside = Vec2::new(dx.max(0.0), dy.max(0.0)).hypot();
    let inside = dx.max(dy).min(0.0);
    outside + inside - radius
}

/// The polynomial smooth minimum: `min(a, b)`, with the corner where the
/// two meet rounded over `k`. With `k` 0 it is `min`.
pub fn smooth_min(a: f64, b: f64, k: f64) -> f64 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// The shapes of an op, merged.
#[derive(Clone, Copy, Debug)]
pub struct Field<'a> {
    shapes: &'a [BackdropShape],
    smooth: f64,
}

impl Field<'_> {
    /// Signed distance in the item's coordinates, negative inside.
    pub fn distance(&self, p: Point) -> f64 {
        let mut d = f64::INFINITY;
        for s in self.shapes {
            let sd = rounded_box_distance(p, s.rect, s.clamped_radii());
            d = if d.is_finite() {
                smooth_min(d, sd, self.smooth)
            } else {
                sd
            };
        }
        d
    }

    /// The outward normal at `p`, from the field's slope; zero where it is
    /// flat.
    pub fn normal(&self, p: Point) -> Vec2 {
        const H: f64 = 0.5;
        let dx = self.distance(p + Vec2::new(H, 0.0)) - self.distance(p - Vec2::new(H, 0.0));
        let dy = self.distance(p + Vec2::new(0.0, H)) - self.distance(p - Vec2::new(0.0, H));
        let n = Vec2::new(dx, dy);
        let len = n.hypot();
        if len > 1e-9 { n / len } else { Vec2::ZERO }
    }
}

// ---------------------------------------------------------------------------
// The blur a GPU runs.

/// Dual-filter passes that come near a gaussian of a given deviation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlurPlan {
    /// Halvings, each followed on the way back by a doubling. 0: no blur.
    pub levels: u32,
    /// How far each pass's taps lie from the pixel's centre, in pixels of
    /// the level it reads.
    pub offset: f32,
}

/// The most halvings: 2^6 is enough for a deviation of about 60 device
/// pixels, beyond which glass is a flat wash anyway.
pub const MAX_LEVELS: u32 = 6;

/// How one dual-filter level pair, at an offset of one, widens a picture,
/// as a multiple of its scale. UNKNOWN: an estimate from the tap pattern
/// (a down pass reads half a pixel out, an up pass one to two); the
/// harness in tools/liquid-glass-reference fits it against [`glass_cpu`],
/// and this constant changes then.
pub const LEVEL_SIGMA: f32 = 0.9;

/// The passes for a deviation of `sigma_px` device pixels.
pub fn blur_plan(sigma_px: f32) -> BlurPlan {
    // NaN blurs nothing, as a deviation too small to see does.
    if sigma_px.is_nan() || sigma_px <= LEVEL_SIGMA * 0.5 {
        return BlurPlan {
            levels: 0,
            offset: 0.0,
        };
    }
    let levels = ((sigma_px / LEVEL_SIGMA).log2().ceil() as u32).clamp(1, MAX_LEVELS);
    let offset = sigma_px / (LEVEL_SIGMA * (1u32 << levels) as f32);
    BlurPlan {
        levels,
        // Past the top level the taps spread further rather than the
        // picture shrinking more; beyond about 3 they leave gaps.
        offset: offset.clamp(0.5, 3.0),
    }
}

// ---------------------------------------------------------------------------
// The uniforms of shaders/backdrop_glass.wgsl.

/// The composite pass's uniforms, in the order `backdrop_glass.wgsl`'s
/// `Glass` struct declares them, every member a `vec4<f32>` so that the
/// layout is the same under WGSL's uniform rules and std140.
#[derive(Clone, Debug, PartialEq)]
pub struct GlassUniforms(pub Vec<f32>);

/// Members before the shapes, each four floats.
const HEAD_VEC4S: usize = 15;

impl GlassUniforms {
    /// Bytes, little-endian, as a uniform buffer takes them.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.iter().flat_map(|f| f.to_le_bytes()).collect()
    }

    /// How many bytes the buffer is: fixed, whatever the shape count.
    pub const SIZE: usize = (HEAD_VEC4S + 2 * MAX_SHAPES) * 16;
}

/// The dual-filter blur: `vs_main`, then `fs_down` for each halving and
/// `fs_up` for each doubling, with [`blur_pass_uniforms`] at binding 0.
pub const BLUR_WGSL: &str = include_str!("shaders/backdrop_blur.wgsl");

/// The composite: `vs_main` and `fs_main`, with [`glass_uniforms`] at
/// binding 0, the blurred picture at 1, its sampler at 2 and
/// [`quad_uniforms`] at 3. Blend premultiplied source-over.
pub const GLASS_WGSL: &str = include_str!("shaders/backdrop_glass.wgsl");

/// Bytes of [`blur_pass_uniforms`].
pub const BLUR_PASS_SIZE: usize = 16;

/// The uniforms of one blur pass that draws a `target_w` × `target_h`
/// picture: half a target pixel in texture coordinates, then the offset.
/// The same half pixel serves both ways, as the source is twice the target
/// going down and half of it going up.
pub fn blur_pass_uniforms(target_w: u32, target_h: u32, offset: f32) -> [f32; 4] {
    [
        0.5 / target_w.max(1) as f32,
        0.5 / target_h.max(1) as f32,
        offset,
        0.0,
    ]
}

/// Bytes of [`quad_uniforms`].
pub const QUAD_SIZE: usize = 32;

/// The composite's quad: `device` is where the op paints (its
/// [`BackdropOp::bounds`] taken to device pixels), `viewport` the target's
/// size in device pixels.
pub fn quad_uniforms(device: Rect, viewport: (u32, u32)) -> [f32; 8] {
    [
        device.x0 as f32,
        device.y0 as f32,
        device.x1 as f32,
        device.y1 as f32,
        viewport.0.max(1) as f32,
        viewport.1.max(1) as f32,
        0.0,
        0.0,
    ]
}

/// Where a painter draws one op, in device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// From the item's coordinates to device pixels of the target.
    pub to_device: Affine,
    /// The captured picture's rectangle in device pixels of the target:
    /// texture coordinate (0, 0) is its top left corner.
    pub captured: Rect,
    /// The item's opacity, multiplied down.
    pub opacity: f32,
}

/// The uniforms for drawing `op` at `place`.
pub fn glass_uniforms(op: &BackdropOp, place: &Placement) -> GlassUniforms {
    let m = &op.material;
    let to_local = place.to_device.inverse();
    let [a, b, c, d, e, f] = to_local.as_coeffs();
    let [da, db, dc, dd, _, _] = place.to_device.as_coeffs();
    let scale = place.to_device.determinant().abs().sqrt() as f32;
    let (lx, ly) = light_direction(m.light_angle);
    let cap = place.captured;
    let tier = match m.tier {
        Tier::Full => 0.0,
        Tier::BlurOnly => 1.0,
        Tier::Opaque => 2.0,
    };
    let premul = |c: Rgba| [c.r, c.g, c.b, c.a];
    let (border_w, border_c) = m.border.unwrap_or((0.0, Rgba::TRANSPARENT));
    let (shadow_off, shadow_blur, shadow_c) = match &op.shadow {
        Some(s) => (s.offset, s.blur, s.color),
        None => (Vec2::ZERO, 0.0, Rgba::TRANSPARENT),
    };
    let bounds = op.shape_bounds();
    let mut v: Vec<f32> = Vec::with_capacity(GlassUniforms::SIZE / 4);
    // to_local_x, to_local_y: device pixel to item coordinates (kurbo's
    // [a b c d e f] is x' = a x + c y + e, y' = b x + d y + f).
    v.extend([a as f32, c as f32, e as f32, 0.0]);
    v.extend([b as f32, d as f32, f as f32, 0.0]);
    // to_device_linear: the normal's direction on the screen.
    v.extend([da as f32, dc as f32, db as f32, dd as f32]);
    // captured: x, y, width, height in device pixels.
    v.extend([
        cap.x0 as f32,
        cap.y0 as f32,
        cap.width() as f32,
        cap.height() as f32,
    ]);
    // params0: smooth (item units), device pixels per item unit, shape
    // count, tier.
    v.extend([
        op.smooth.max(0.0),
        scale,
        op.shapes.len().min(MAX_SHAPES) as f32,
        tier,
    ]);
    // params1: blur sigma (device px), saturation, brightness, noise.
    v.extend([m.blur.max(0.0) * scale, m.saturation, m.brightness, m.noise]);
    // params2: lensing (device px), edge (device px), dispersion, rim.
    v.extend([
        m.lensing.max(0.0) * scale,
        m.edge.max(0.0) * scale,
        m.dispersion.clamp(0.0, 1.0),
        m.rim.clamp(0.0, 1.0),
    ]);
    // params3: light direction, highlight, opacity.
    v.extend([lx, ly, m.highlight.clamp(0.0, 1.0), place.opacity]);
    // highlight: where (item units), its radius (item units), border width
    // (device px).
    v.extend([
        m.highlight_at.x as f32,
        m.highlight_at.y as f32,
        highlight_radius(bounds),
        border_w.max(0.0) * scale,
    ]);
    v.extend(premul(m.tint));
    v.extend(premul(m.fill));
    v.extend(premul(opaque(m.opaque)));
    v.extend(premul(border_c));
    // shadow: offset (item units), blur (item units), then its colour.
    v.extend([
        shadow_off.x as f32,
        shadow_off.y as f32,
        shadow_blur.max(0.0),
        0.0,
    ]);
    v.extend(premul(shadow_c));
    debug_assert_eq!(v.len(), HEAD_VEC4S * 4);
    // The shapes: rect (x0, y0, x1, y1) then radii, item units.
    for i in 0..MAX_SHAPES {
        match op.shapes.get(i) {
            Some(s) => {
                v.extend([
                    s.rect.x0 as f32,
                    s.rect.y0 as f32,
                    s.rect.x1 as f32,
                    s.rect.y1 as f32,
                ]);
                v.extend(s.clamped_radii());
            }
            None => v.extend([0.0; 8]),
        }
    }
    debug_assert_eq!(v.len() * 4, GlassUniforms::SIZE);
    GlassUniforms(v)
}

/// `c` drawn opaque: its own colour, its alpha ignored.
pub fn opaque(c: Rgba) -> Rgba {
    let [r, g, b, _] = c.to_straight();
    Rgba::from_premul(r, g, b, 1.0)
}

/// The light's direction, as a unit vector on the screen.
pub fn light_direction(degrees: f32) -> (f32, f32) {
    let r = degrees.to_radians();
    (r.cos(), r.sin())
}

/// How far the touch glow spreads: DECISION, six tenths of the shorter
/// side, so it fills a button and stays a spot on a bar.
pub fn highlight_radius(bounds: Rect) -> f32 {
    (bounds.width().min(bounds.height()) * 0.6).max(1.0) as f32
}

// ---------------------------------------------------------------------------
// The reference, on the processor.

/// A premultiplied RGBA8 picture of what lies beneath, and where it lies.
#[derive(Clone, Copy, Debug)]
pub struct Captured<'a> {
    pub pixels: &'a [u8],
    pub width: u32,
    pub height: u32,
    /// Its top left corner, in device pixels of the target.
    pub x: i32,
    pub y: i32,
}

/// A premultiplied picture in `f32`, for the processor's passes.
#[derive(Clone, Debug)]
struct Plane {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Plane {
    fn from_captured(c: &Captured<'_>) -> Self {
        let (w, h) = (c.width as usize, c.height as usize);
        let px = c
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .take(w * h)
            .map(|p| p.map(|v| f32::from(v) / 255.0))
            .collect();
        Self { w, h, px }
    }

    fn at(&self, x: isize, y: isize) -> [f32; 4] {
        let x = x.clamp(0, self.w as isize - 1) as usize;
        let y = y.clamp(0, self.h as isize - 1) as usize;
        self.px[y * self.w + x]
    }

    /// Bilinear, at a point in this plane's pixels (centres at +0.5),
    /// clamped at the edges.
    fn sample(&self, x: f64, y: f64) -> [f32; 4] {
        if self.w == 0 || self.h == 0 {
            return [0.0; 4];
        }
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = ((fx - x0) as f32, (fy - y0) as f32);
        let (x0, y0) = (x0 as isize, y0 as isize);
        let a = self.at(x0, y0);
        let b = self.at(x0 + 1, y0);
        let c = self.at(x0, y0 + 1);
        let d = self.at(x0 + 1, y0 + 1);
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * tx;
            let bottom = c[i] + (d[i] - c[i]) * tx;
            top + (bottom - top) * ty
        })
    }

    /// Averages `f` × `f` blocks.
    fn shrink(&self, f: usize) -> Self {
        if f <= 1 {
            return self.clone();
        }
        let (w, h) = (self.w.div_ceil(f), self.h.div_ceil(f));
        let mut px = vec![[0.0; 4]; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                let mut n = 0.0;
                for sy in y * f..((y + 1) * f).min(self.h) {
                    for sx in x * f..((x + 1) * f).min(self.w) {
                        let p = self.px[sy * self.w + sx];
                        for i in 0..4 {
                            acc[i] += p[i];
                        }
                        n += 1.0;
                    }
                }
                px[y * w + x] = acc.map(|v| v / n);
            }
        }
        Self { w, h, px }
    }

    /// A separable gaussian of deviation `sigma` pixels, edges clamped.
    fn blurred(&self, sigma: f32) -> Self {
        if sigma < 0.3 {
            return self.clone();
        }
        let kernel = gaussian(sigma);
        let r = (kernel.len() / 2) as isize;
        let pass = |src: &Self, across: bool| {
            let mut px = vec![[0.0f32; 4]; src.w * src.h];
            for y in 0..src.h as isize {
                for x in 0..src.w as isize {
                    let mut acc = [0.0f32; 4];
                    for (k, wgt) in kernel.iter().enumerate() {
                        let o = k as isize - r;
                        let p = if across {
                            src.at(x + o, y)
                        } else {
                            src.at(x, y + o)
                        };
                        for i in 0..4 {
                            acc[i] += p[i] * wgt;
                        }
                    }
                    px[y as usize * src.w + x as usize] = acc;
                }
            }
            Self {
                w: src.w,
                h: src.h,
                px,
            }
        };
        pass(&pass(self, true), false)
    }
}

fn gaussian(sigma: f32) -> Vec<f32> {
    let r = (sigma * 3.0).ceil().max(1.0) as i32;
    let mut k: Vec<f32> = (-r..=r)
        .map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f32 = k.iter().sum();
    for v in &mut k {
        *v /= sum;
    }
    k
}

/// The blurred picture and the scale it was shrunk by.
struct Blurred {
    plane: Plane,
    shrink: usize,
    /// The captured picture's corner, in device pixels.
    x: f64,
    y: f64,
}

impl Blurred {
    fn new(c: &Captured<'_>, sigma_px: f32) -> Self {
        let full = Plane::from_captured(c);
        // A blur this wide loses nothing to a smaller picture, and the
        // passes over it cost the square of the shrink less.
        let shrink = ((sigma_px / 3.0).floor() as usize).clamp(1, 8);
        let plane = full.shrink(shrink).blurred(sigma_px / shrink as f32);
        Self {
            plane,
            shrink,
            x: f64::from(c.x),
            y: f64::from(c.y),
        }
    }

    /// The colour at device point `p`.
    fn at(&self, p: Point) -> [f32; 4] {
        let s = self.shrink as f64;
        self.plane.sample((p.x - self.x) / s, (p.y - self.y) / s)
    }
}

/// Rec. 601 luma on gamma-encoded channels, as MultiEffect's saturation.
pub fn luma(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// A small, fixed hash of a pixel's position to -0.5..0.5, the grain.
fn grain(x: i64, y: i64) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0 - 0.5
}

fn straight(p: [f32; 4]) -> [f32; 3] {
    if p[3] <= 0.0 {
        [0.0; 3]
    } else {
        [p[0] / p[3], p[1] / p[3], p[2] / p[3]]
    }
}

fn over(dst: [f32; 4], src: Rgba) -> [f32; 4] {
    let k = 1.0 - src.a;
    [
        src.r + dst[0] * k,
        src.g + dst[1] * k,
        src.b + dst[2] * k,
        src.a + dst[3] * k,
    ]
}

/// What the material makes of the colour `c` (straight) read from
/// beneath, before the rim, glow, border and coverage.
pub fn colour(m: &Material, c: [f32; 3]) -> [f32; 3] {
    let l = luma(c);
    let mut c = c.map(|v| l + (v - l) * m.saturation);
    c = c.map(|v| (v + m.brightness).clamp(0.0, 1.0));
    if m.tint.a > 0.0 {
        let t = [
            m.tint.r / m.tint.a,
            m.tint.g / m.tint.a,
            m.tint.b / m.tint.a,
        ];
        // The tint's hue at the colour's own luma: a colour blend that
        // keeps light parts light and dark parts dark.
        let shift = luma(c) - luma(t);
        let tinted = t.map(|v| (v + shift).clamp(0.0, 1.0));
        c = std::array::from_fn(|i| c[i] + (tinted[i] - c[i]) * m.tint.a);
    }
    c
}

/// Draws `op` placed by `place` over the `area` of the target (device
/// pixels: x, y, width, height), reading `beneath`. The result is
/// premultiplied RGBA8, `area.2` pixels to a row, to be drawn over the
/// target with source-over blending. With [`Tier::Opaque`] `beneath` is
/// not read and may be empty.
pub fn glass_cpu(
    op: &BackdropOp,
    place: &Placement,
    beneath: &Captured<'_>,
    area: (i32, i32, u32, u32),
) -> Vec<u8> {
    let m = &op.material;
    let field = op.field();
    let to_local = place.to_device.inverse();
    let scale = place.to_device.determinant().abs().sqrt();
    let linear = {
        let [a, b, c, d, _, _] = place.to_device.as_coeffs();
        Affine::new([a, b, c, d, 0.0, 0.0])
    };
    let blurred = m
        .samples()
        .then(|| Blurred::new(beneath, m.blur.max(0.0) * scale as f32));
    let (lx, ly) = light_direction(m.light_angle);
    let lens_px = f64::from(m.lensing.max(0.0)) * scale;
    let edge_px = f64::from(m.edge.max(0.0)) * scale;
    let full = m.tier == Tier::Full;
    let hl_r = f64::from(highlight_radius(op.shape_bounds()));
    let (x0, y0, w, h) = area;
    let mut out = vec![0u8; w as usize * h as usize * 4];
    for row in 0..h {
        for col in 0..w {
            let dev = Point::new(
                f64::from(x0) + f64::from(col) + 0.5,
                f64::from(y0) + f64::from(row) + 0.5,
            );
            let local = to_local * dev;
            let d_px = field.distance(local) * scale;
            let coverage = (0.5 - d_px).clamp(0.0, 1.0) as f32;
            let mut px = [0.0f32; 4];
            if coverage > 0.0 {
                let glass = shade(
                    m,
                    &field,
                    blurred.as_ref(),
                    local,
                    dev,
                    d_px,
                    Shading {
                        linear,
                        lens_px,
                        edge_px,
                        light: (lx, ly),
                        full,
                        hl_r,
                        scale,
                    },
                );
                px = glass.map(|v| v * coverage * place.opacity);
            }
            if coverage < 1.0
                && let Some(s) = &op.shadow
            {
                let a =
                    shadow_alpha(&field, local - s.offset, f64::from(s.blur)) * (1.0 - coverage);
                let c = s.color.with_opacity(a * place.opacity);
                px = over(px, c);
            }
            let i = (row as usize * w as usize + col as usize) * 4;
            for k in 0..4 {
                out[i + k] = (px[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
    out
}

#[derive(Clone, Copy)]
struct Shading {
    linear: Affine,
    lens_px: f64,
    edge_px: f64,
    light: (f32, f32),
    full: bool,
    hl_r: f64,
    scale: f64,
}

/// The material's premultiplied colour at one pixel inside the shape.
fn shade(
    m: &Material,
    field: &Field<'_>,
    blurred: Option<&Blurred>,
    local: Point,
    dev: Point,
    d_px: f64,
    s: Shading,
) -> [f32; 4] {
    // How far into the rim band: 1 at the very edge, 0 at its inner side.
    let e = if s.edge_px > 0.0 {
        (1.0 + d_px / s.edge_px).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let normal = if s.full && e > 0.0 {
        let n = s.linear * field.normal(local).to_point();
        let n = n.to_vec2();
        let len = n.hypot();
        if len > 1e-9 { n / len } else { Vec2::ZERO }
    } else {
        Vec2::ZERO
    };
    let mut c: [f32; 3] = match (m.tier, blurred) {
        (Tier::Opaque, _) | (_, None) => {
            let o = opaque(m.opaque);
            [o.r, o.g, o.b]
        }
        (_, Some(b)) => {
            let bend = s.lens_px * e * e;
            if bend > 0.0 && m.dispersion > 0.0 {
                let spread = f64::from(m.dispersion.clamp(0.0, 1.0)) * DISPERSION;
                let r = straight(b.at(dev + normal * (bend * (1.0 + spread))));
                let g = straight(b.at(dev + normal * bend));
                let bl = straight(b.at(dev + normal * (bend * (1.0 - spread))));
                [r[0], g[1], bl[2]]
            } else {
                straight(b.at(dev + normal * bend))
            }
        }
    };
    if m.tier != Tier::Opaque {
        c = colour(m, c);
    }
    let mut p = [c[0], c[1], c[2], 1.0];
    p = over(p, m.fill);
    if m.noise > 0.0 && m.tier != Tier::Opaque {
        let n = grain(dev.x.floor() as i64, dev.y.floor() as i64) * m.noise;
        for v in &mut p[..3] {
            *v = (*v + n).clamp(0.0, 1.0);
        }
    }
    if s.full && m.rim > 0.0 && e > 0.0 {
        let facing = (normal.x as f32) * s.light.0 + (normal.y as f32) * s.light.1;
        let lit = facing.max(0.0).powi(2) + 0.35 * (-facing).max(0.0).powi(2);
        // A thin bright line at the rim and a softer sheen inside it.
        let spec = m.rim * (e.powi(6) as f32 * (0.25 + lit) + 0.4 * e.powi(2) as f32 * lit);
        for v in &mut p[..3] {
            *v += (1.0 - *v) * spec.clamp(0.0, 1.0);
        }
    }
    if s.full && m.highlight > 0.0 {
        let dist = (local - m.highlight_at).hypot() / s.hl_r;
        let glow = m.highlight * (-(dist * dist) as f32 * 2.0).exp() * 0.35;
        for v in &mut p[..3] {
            *v += (1.0 - *v) * glow;
        }
    }
    if let Some((width, color)) = m.border {
        let w = f64::from(width) * s.scale;
        if w > 0.0 {
            let inner = (d_px + w + 0.5).clamp(0.0, 1.0) as f32;
            p = over(p, color.with_opacity(inner));
        }
    }
    p
}

/// The shadow's strength at `p` (item coordinates, already moved back by
/// its offset): an error-function-like falloff from the shape's edge over
/// `blur`, half at the edge.
fn shadow_alpha(field: &Field<'_>, p: Point, blur: f64) -> f32 {
    let d = field.distance(p);
    if blur <= 0.0 {
        return (0.5 - d).clamp(0.0, 1.0) as f32;
    }
    // A smoothstep over ±blur is within a few hundredths of the gaussian's
    // integral for a deviation of blur / 2.
    let t = ((d + blur) / (2.0 * blur)).clamp(0.0, 1.0);
    (1.0 - t * t * (3.0 - 2.0 * t)) as f32
}

// ---------------------------------------------------------------------------
// Whether what lies beneath is light or dark.

/// CIE L* / 100 of a straight sRGB colour: 0 black, 1 white, 0.5 a grey
/// that looks half way.
pub fn lightness(c: [f32; 3]) -> f32 {
    fn linear(v: f32) -> f32 {
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    let y = 0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2]);
    let f = if y > 0.008_856 {
        y.cbrt()
    } else {
        7.787 * y + 16.0 / 116.0
    };
    ((116.0 * f - 16.0) / 100.0).clamp(0.0, 1.0)
}

/// How far past the middle the lightness must go before the answer
/// changes. DECISION: 0.1, so a backdrop scrolling through mid greys does
/// not flip its text's colour back and forth; Apple says its glass
/// "adapts" with hysteresis but gives no number (docs/research/
/// liquid-glass.md, unknowns).
pub const HYSTERESIS: f32 = 0.1;

/// Whether what lies beneath is dark, given the `lightness` measured and
/// what was said before.
pub fn is_dark(lightness: f32, was_dark: Option<bool>) -> bool {
    match was_dark {
        None => lightness < 0.5,
        Some(true) => lightness < 0.5 + HYSTERESIS,
        Some(false) => lightness < 0.5 - HYSTERESIS,
    }
}

/// Points measured across and down the region.
pub const PROBES: usize = 8;

/// The mean lightness of what the items painted before `index` show in
/// `region` (world coordinates), over `background`. It reads display
/// lists, not pixels, so it costs the same on every painter and needs no
/// GPU read-back: a rectangle's colour, a gradient at the point, text as a
/// quarter of its colour, a picture as mid grey unless its mean is known
/// (`image_mean`), and what only a GPU draws (shader effects, 3D) as mid
/// grey.
pub fn lightness_beneath(
    snap: &FrameSnapshot,
    index: usize,
    region: Rect,
    background: Rgba,
    image_mean: &mut dyn FnMut(&crate::image::ImageHandle) -> Option<Rgba>,
) -> f32 {
    if region.width() <= 0.0 || region.height() <= 0.0 {
        return lightness(straight([
            background.r,
            background.g,
            background.b,
            background.a,
        ]));
    }
    let candidates: Vec<usize> = snap.items[..index.min(snap.items.len())]
        .iter()
        .enumerate()
        .filter(|(_, i)| {
            i.list
                .as_ref()
                .is_some_and(|l| bbox_of(i.world, l.bounds()).overlaps(region))
        })
        .map(|(n, _)| n)
        .collect();
    let mut sum = 0.0;
    for py in 0..PROBES {
        for px in 0..PROBES {
            let p = Point::new(
                region.x0 + region.width() * (px as f64 + 0.5) / PROBES as f64,
                region.y0 + region.height() * (py as f64 + 0.5) / PROBES as f64,
            );
            let mut c = [background.r, background.g, background.b, background.a];
            for &n in &candidates {
                let item = &snap.items[n];
                if !snap.clip_chain_contains(item.clip, p) {
                    continue;
                }
                let Some(list) = &item.list else { continue };
                let local = item.world.inverse() * p;
                for op in list.ops() {
                    if let Some(src) = op_colour_at(op, local, image_mean) {
                        c = over(c, src.with_opacity(item.opacity));
                    }
                }
            }
            sum += lightness(straight(c));
        }
    }
    sum / (PROBES * PROBES) as f32
}

const MID_GREY: Rgba = Rgba::from_premul(0.5, 0.5, 0.5, 1.0);

/// What one op paints at `p` (its own coordinates), roughly.
fn op_colour_at(
    op: &DrawOp,
    p: Point,
    image_mean: &mut dyn FnMut(&crate::image::ImageHandle) -> Option<Rgba>,
) -> Option<Rgba> {
    let paint =
        |paint: &Paint, image_mean: &mut dyn FnMut(&crate::image::ImageHandle) -> Option<Rgba>| {
            match paint {
                Paint::Solid(c) => *c,
                Paint::LinearGradient(g) => g.color_at(g.param(p)),
                Paint::Image(i) => image_mean(i).unwrap_or(MID_GREY),
            }
        };
    match op {
        DrawOp::Rect {
            rect,
            radii,
            fill,
            border,
            ..
        } => {
            if rounded_box_distance(p, *rect, *radii) > 0.0 {
                return None;
            }
            if let Some(b) = border
                && b.width > 0.0
                && rounded_box_distance(p, *rect, *radii) > -f64::from(b.width)
            {
                return Some(paint(&b.paint, image_mean));
            }
            Some(paint(fill, image_mean))
        }
        DrawOp::Image { image, dst, .. } => dst
            .contains(p)
            .then(|| image_mean(image).unwrap_or(MID_GREY)),
        DrawOp::NinePatch { image, dst, .. } => dst
            .contains(p)
            .then(|| image_mean(image).unwrap_or(MID_GREY)),
        DrawOp::Glyphs { .. } | DrawOp::Text { .. } => {
            if !op.bounds().contains(p) {
                return None;
            }
            let c = match op {
                DrawOp::Glyphs { paint: pt, .. } => paint(pt, image_mean),
                DrawOp::Text { color, .. } => *color,
                _ => unreachable!(),
            };
            // Ink covers about a quarter of a line of text.
            Some(c.with_opacity(0.25))
        }
        DrawOp::Path {
            path,
            style,
            paint: pt,
        } => {
            let filled = !matches!(style, crate::display_list::PathStyle::Stroke { .. });
            (filled && path.contains(p)).then(|| paint(pt, image_mean))
        }
        DrawOp::Shape { path, style, brush } => {
            let filled = matches!(style, crate::display_list::ShapeStyle::Fill(_));
            if !(filled && path.contains(p)) {
                return None;
            }
            Some(match brush {
                Brush::Solid(c) => *c,
                Brush::Gradient(g) => g.param(p).map_or(Rgba::TRANSPARENT, |t| g.color_at(t)),
                Brush::Image(i) => image_mean(&i.image)
                    .unwrap_or(MID_GREY)
                    .with_opacity(i.opacity),
            })
        }
        DrawOp::Shader { rect, .. } | DrawOp::View3d { rect, .. } | DrawOp::Embed { rect, .. } => {
            rect.contains(p).then_some(MID_GREY)
        }
        // Glass beneath glass passes what lies under it through, with its
        // fill over it.
        DrawOp::Backdrop { op, .. } => (op.field().distance(p) <= 0.0)
            .then_some(op.material.fill)
            .filter(|c| c.a > 0.0),
        DrawOp::Shadow { .. } => None,
    }
}

/// A hash of what the items before `index` paint in `region` (world
/// coordinates): equal while what lies beneath is the same, so its
/// lightness need not be measured again, and a painter's picture of it
/// may be kept.
pub fn beneath_fingerprint(
    snap: &FrameSnapshot,
    index: usize,
    region: Rect,
    background: Rgba,
) -> u64 {
    let mut h = FxHasher::default();
    for c in [background.r, background.g, background.b, background.a] {
        c.to_bits().hash(&mut h);
    }
    for item in &snap.items[..index.min(snap.items.len())] {
        let Some(list) = &item.list else { continue };
        let bbox = bbox_of(item.world, list.bounds());
        if !bbox.overlaps(region) {
            continue;
        }
        list.id().hash(&mut h);
        for k in item.world.as_coeffs() {
            k.to_bits().hash(&mut h);
        }
        item.opacity.to_bits().hash(&mut h);
        let mut clip = item.clip;
        while let Some(id) = clip {
            let c = snap.clip(id);
            for k in [c.bbox.x0, c.bbox.y0, c.bbox.x1, c.bbox.y1] {
                k.to_bits().hash(&mut h);
            }
            clip = c.parent;
        }
    }
    h.finish()
}

/// The mean of a picture from a few of its pixels, when they are in
/// memory: a picture let go after upload is not decoded again for this.
pub fn resident_mean(image: &crate::image::ImageHandle) -> Option<Rgba> {
    if !image.is_resident() || image.width() == 0 || image.height() == 0 {
        return None;
    }
    let data = image.data_to_upload();
    let (w, h) = (image.width() as usize, image.height() as usize);
    let mut acc = [0.0f32; 4];
    const N: usize = 4;
    for j in 0..N {
        for i in 0..N {
            let x = (w * (2 * i + 1)) / (2 * N);
            let y = (h * (2 * j + 1)) / (2 * N);
            let k = (y * w + x) * 4;
            for c in 0..4 {
                acc[c] += f32::from(data[k + c]) / 255.0;
            }
        }
    }
    let n = (N * N) as f32;
    Some(Rgba::from_premul(
        acc[0] / n,
        acc[1] / n,
        acc[2] / n,
        acc[3] / n,
    ))
}

/// An op that nothing reads beneath and that fills its shapes with one
/// colour: what a backend draws for [`Tier::Opaque`], and what one
/// without a host that captures draws for every tier.
pub fn opaque_fallback(op: &BackdropOp) -> Arc<BackdropOp> {
    Arc::new(BackdropOp {
        material: Material {
            tier: Tier::Opaque,
            ..op.material
        },
        ..op.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rounded_box_is_negative_inside_and_zero_on_its_edge() {
        let r = Rect::new(0.0, 0.0, 100.0, 50.0);
        assert!(rounded_box_distance(Point::new(50.0, 25.0), r, [10.0; 4]) < 0.0);
        assert!(rounded_box_distance(Point::new(50.0, 0.0), r, [10.0; 4]).abs() < 1e-9);
        // The corner is cut: (1, 1) lies outside a radius of 10.
        assert!(rounded_box_distance(Point::new(1.0, 1.0), r, [10.0; 4]) > 0.0);
        assert!(rounded_box_distance(Point::new(1.0, 1.0), r, [0.0; 4]) < 0.0);
    }

    #[test]
    fn a_smooth_union_bridges_a_gap_smaller_than_its_smoothness() {
        let a = BackdropShape::rounded(Rect::new(0.0, 0.0, 40.0, 40.0), 20.0);
        let b = BackdropShape::rounded(Rect::new(50.0, 0.0, 90.0, 40.0), 20.0);
        let mut op = BackdropOp::single(a, Material::default());
        op.shapes.push(b);
        // Twice a spacing of 20 bridges a gap of 10; twice 4 does not.
        op.smooth = 40.0;
        assert!(op.field().distance(Point::new(45.0, 20.0)) < 0.0);
        op.smooth = 8.0;
        assert!(op.field().distance(Point::new(45.0, 20.0)) > 0.0);
    }

    #[test]
    fn saturation_zero_is_luma() {
        let m = Material {
            saturation: 0.0,
            ..Material::default()
        };
        let c = colour(&m, [1.0, 0.0, 0.0]);
        assert!((c[0] - 0.299).abs() < 1e-6 && (c[1] - 0.299).abs() < 1e-6);
    }

    #[test]
    fn lightness_of_white_black_and_mid_grey() {
        assert!((lightness([1.0; 3]) - 1.0).abs() < 1e-3);
        assert!(lightness([0.0; 3]) < 1e-3);
        // sRGB 119 is about L* 50.
        assert!((lightness([119.0 / 255.0; 3]) - 0.5).abs() < 0.01);
    }

    #[test]
    fn the_answer_holds_until_the_middle_is_passed_clearly() {
        assert!(is_dark(0.55, Some(true)));
        assert!(!is_dark(0.65, Some(true)));
        assert!(!is_dark(0.45, Some(false)));
        assert!(is_dark(0.35, Some(false)));
    }

    #[test]
    fn a_plan_comes_near_the_deviation_asked_for() {
        assert_eq!(blur_plan(0.0).levels, 0);
        for sigma in [2.0f32, 7.0, 20.0, 45.0] {
            let p = blur_plan(sigma);
            let got = LEVEL_SIGMA * (1u32 << p.levels) as f32 * p.offset;
            assert!((got - sigma).abs() / sigma < 0.05, "{sigma}: {p:?}");
        }
    }

    #[test]
    fn the_uniforms_are_their_stated_size() {
        let op = BackdropOp::single(
            BackdropShape::rounded(Rect::new(0.0, 0.0, 10.0, 10.0), 2.0),
            Material::default(),
        );
        let u = glass_uniforms(
            &op,
            &Placement {
                to_device: Affine::scale(2.0),
                captured: Rect::new(0.0, 0.0, 40.0, 40.0),
                opacity: 1.0,
            },
        );
        assert_eq!(u.bytes().len(), GlassUniforms::SIZE);
    }

    #[test]
    fn with_nothing_set_the_cpu_glass_shows_what_lies_beneath() {
        let op = BackdropOp::single(
            BackdropShape::rounded(Rect::new(0.0, 0.0, 4.0, 4.0), 0.0),
            Material::default(),
        );
        let pixels: Vec<u8> = [0x33u8, 0x66, 0xcc, 0xff].repeat(16);
        let beneath = Captured {
            pixels: &pixels,
            width: 4,
            height: 4,
            x: 0,
            y: 0,
        };
        let place = Placement {
            to_device: Affine::IDENTITY,
            captured: Rect::new(0.0, 0.0, 4.0, 4.0),
            opacity: 1.0,
        };
        let out = glass_cpu(&op, &place, &beneath, (0, 0, 4, 4));
        let i = (4 + 1) * 4;
        assert_eq!(&out[i..i + 4], &[0x33, 0x66, 0xcc, 0xff]);
    }
}
