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
//! 4. Saturation, then brightness, then the tone's knee
//!    ([`Material::tone_knee`], which keeps highlights down), then
//!    [`Material::tint`] (its hue laid over, the luminance kept), then
//!    [`Material::fill`] over it all, then grain ([`Material::noise`]).
//! 5. A light rim: a line [`Material::rim_width`] wide at the shape's edge,
//!    whatever its lens band, adding light where its normal faces
//!    [`Material::light_angle`] and [`Material::rim_opposite`] as much on
//!    the opposite side ([`rim_profile`]).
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
    /// How dark it is across its offset, as a share of along it: 1 is
    /// the same all round; less leaves it as it is beyond the side the
    /// offset points to, this share of it at the two sides beside that,
    /// and this share squared on the far side (`sides^(1 − n·ô)`, with
    /// `n` the outline's outward direction and `ô` the offset's). Apple's
    /// glass, lit from above, casts its shadow down: beside it about a
    /// third as dark as below (docs/research/liquid-glass.md §10.8).
    pub sides: f32,
}

/// The numbers of one material. Every length is in the item's logical
/// pixels; a backend multiplies by the device scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    /// Standard deviation of the gaussian, as CSS `blur()`.
    pub blur: f32,
    /// 0..1: how much of the frost is a second, wider gaussian, which
    /// gives the kernel the long tails Apple's frost has (a step under it
    /// climbs slower far from the seam than near it,
    /// docs/research/liquid-glass.md §10.1). 0 is one gaussian.
    pub blur_tail: f32,
    /// The wider gaussian's deviation as a multiple of [`Self::blur`].
    pub blur_tail_scale: f32,
    /// 1 keeps the colours; 0 is grey; above 1 more vivid.
    pub saturation: f32,
    /// The weights of the luma [`Self::saturation`] turns each colour
    /// about, red, green and blue, summing to 1 ([`SaturationLuma`]).
    /// Rec. 601's by default, as MultiEffect's. More green darkens yellow,
    /// green and cyan as they grow more vivid and lightens magenta, as
    /// Apple's glass does (docs/research/liquid-glass.md §10.6).
    pub saturation_luma: SaturationLuma,
    /// Added to each channel, -1..1.
    pub brightness: f32,
    /// Premultiplied; its alpha is how strongly its hue is laid over.
    pub tint: Rgba,
    /// Premultiplied, drawn over the material.
    pub fill: Rgba,
    /// How far the lens moves what the rim reads, at the very edge: a
    /// positive one reads outward, so what lies just outside the shape
    /// shows at its rim; a negative one reads inward, so what lies
    /// beneath the rim is drawn wider, magnified, as a lens of glass
    /// thicker in the middle bends it. It fades across [`Self::edge`] as
    /// the way left to its inner side to the power
    /// [`Self::lens_falloff`].
    pub lensing: f32,
    /// How wide the band at the rim is where the lens bends.
    pub edge: f32,
    /// How the lens fades across [`Self::edge`]: the bend is
    /// [`Self::lensing`] times `(1 - depth / edge)` to this power, so 2
    /// (the default) fades as the square and more keeps the bend near the
    /// rim. A strong inward lens with a steep fall-off folds the picture
    /// into a mirror image partway across the band, as SwiftUI's `.clear`
    /// glass does (docs/research/liquid-glass.md §10.2).
    pub lens_falloff: f32,
    /// A fitted correction to the fall-off's shape: the bend is
    /// multiplied by this spline across the band. Empty keeps the plain
    /// power.
    pub lens_profile: LensProfile,
    /// 0..1: how far apart red and blue are bent.
    pub dispersion: f32,
    /// 0..1: the light the rim adds to each channel where it is brightest,
    /// on the edge that faces the light.
    pub rim: f32,
    /// The rim's line: how wide it is, in logical pixels. It is a line of
    /// its own, whatever [`Self::edge`] is: see [`rim_profile`].
    pub rim_width: f32,
    /// Where the light comes from, in degrees, clockwise from the right
    /// with y pointing down: -90 is from above, -135 from the top left.
    pub light_angle: f32,
    /// 0..1: how brightly the rim is lit on the edges facing away from the
    /// light, as a share of the side facing it. 1 lights both alike, so
    /// that [`Self::light_angle`] names an axis: -90 lights the top and
    /// the bottom edges and leaves the sides dark.
    pub rim_opposite: f32,
    /// 0..1: where the colour's luma starts to be compressed, after the
    /// brightness: see [`tone`]. The channels are scaled by what the curve
    /// does to the luma, so a colour keeps its hue and chroma. 1 with any
    /// slope, or any knee with slope 1, leaves the colours as they are.
    pub tone_knee: f32,
    /// 0..1: above the knee a change in what lies beneath shows as this
    /// much of itself, which keeps highlights down.
    pub tone_slope: f32,
    /// 0..1: how much of the light of what lies at the shape's own edge
    /// (its luma: the colour's hue stays the material's) shows inside
    /// it, at the edge: light gathered from beyond the rim, so a bright
    /// edge beyond the glass lights a band inside it. It fades as the
    /// square of the way across [`Self::spill_width`].
    pub spill: f32,
    /// How far in the spill reaches, in logical pixels.
    pub spill_width: f32,
    /// Where the luma curve bends: the knee is a quadratic this wide on
    /// the luma, centred on [`Self::tone_knee`]. See [`tone`].
    pub tone_width: f32,
    /// 0..1: how much of the curve's scale the chroma takes. At 1 every
    /// channel is scaled as the luma is, so a compressed colour loses its
    /// chroma with its lightness; less keeps more of it, so a bright
    /// colour stays as vivid as a dark one. Apple's light Clear glass
    /// keeps a bright colour's chroma while it lifts it (the hue sweep,
    /// docs/research/liquid-glass.md §10.6).
    pub tone_chroma: f32,
    /// 0..1: how much of the sharp picture beneath shows, mixed with the
    /// one [`Self::blur`] frosts. 0 is all frost, as before; 1 shows what
    /// lies beneath sharp, so small glass reads clear. The lens, the spill
    /// and the colours apply to the mix alike.
    pub clarity: f32,
    /// Premultiplied; laid over the [`Self::fill`] as much as the sharp
    /// picture differs from the frosted one, times [`Self::clarity`]: a
    /// busy backdrop through clear glass gets more fill, a flat one none,
    /// which keeps what is drawn on the glass legible. Its alpha is the
    /// most it adds, where the two differ by half or more.
    pub contrast_fill: Rgba,
    /// The light the outermost line of the rim adds, as a share of the
    /// frosted colour [`Self::edge`] beyond the outline: a line
    /// [`Self::rim_spike_width`] wide on every edge, brightest where it is
    /// bright beyond, whatever [`Self::light_angle`]. It is the bright
    /// hairline Apple's glass draws on its outline
    /// (docs/research/liquid-glass.md §10.4).
    pub rim_spike: f32,
    /// How wide the spike is, in logical pixels: [`RIM_SPIKE_WIDTH`]
    /// unless the op was [`BackdropOp::scaled`].
    pub rim_spike_width: f32,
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
            blur_tail: 0.0,
            blur_tail_scale: BLUR_TAIL_SCALE,
            saturation: 1.0,
            saturation_luma: SaturationLuma::REC_601,
            brightness: 0.0,
            tint: Rgba::TRANSPARENT,
            fill: Rgba::TRANSPARENT,
            lensing: 0.0,
            edge: 0.0,
            lens_falloff: LENS_FALLOFF,
            lens_profile: LensProfile::default(),
            dispersion: 0.0,
            rim: 0.0,
            rim_width: 1.0,
            light_angle: -45.0,
            rim_opposite: 0.35,
            tone_knee: 1.0,
            tone_slope: 1.0,
            spill: 0.0,
            spill_width: 0.0,
            tone_width: TONE_WIDTH,
            tone_chroma: 1.0,
            clarity: 0.0,
            contrast_fill: Rgba::TRANSPARENT,
            rim_spike: 0.0,
            rim_spike_width: RIM_SPIKE_WIDTH,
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

    /// The share of the frost the wider gaussian takes, 0..1.
    pub fn tail(&self) -> f32 {
        if self.blur_tail_scale > 1.0 {
            self.blur_tail.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The widest deviation the frost reads, logical pixels.
    pub fn widest_blur(&self) -> f32 {
        let b = self.blur.max(0.0);
        if self.tail() > 0.0 {
            b * self.blur_tail_scale
        } else {
            b
        }
    }
}

/// [`Material::blur_tail_scale`] by default.
pub const BLUR_TAIL_SCALE: f32 = 2.5;

/// What one `BackdropEffect`, or one `BackdropGroup` of them, draws. Held
/// in an `Arc` that stays the same while nothing in it changes, as a
/// backend's caches are keyed on it.
#[derive(Clone, Debug, PartialEq)]
pub struct BackdropOp {
    /// One to [`MAX_SHAPES`] shapes, merged where they come close.
    pub shapes: Vec<BackdropShape>,
    /// The smooth union's width, in logical pixels; 0 keeps the shapes
    /// apart. Two shapes a gap `g` apart start to lean toward each other
    /// when `g` is under `smooth`, and are bridged when `g` is under half
    /// of it. `BackdropGroup` sets it to its `spacing`: Apple's glass
    /// measured on macOS 27 (docs/research/liquid-glass.md §10.9) draws
    /// two shapes half the spacing apart into the gap until they meet tip
    /// to tip at its middle, as the union does at a gap of `smooth / 2`.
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
        let blur = 3.0 * f64::from(m.widest_blur());
        let lens = if m.tier == Tier::Full {
            // An inward lens reads within the shape, but the reach is
            // the same either way, which keeps it simple.
            f64::from(m.lensing.abs())
                * (1.0 + f64::from(m.dispersion.clamp(0.0, 1.0)) * DISPERSION)
        } else {
            0.0
        };
        // The spike reads the band's width beyond the outline.
        let spike = if m.tier == Tier::Full && m.rim_spike > 0.0 {
            f64::from(m.edge.max(0.0))
        } else {
            0.0
        };
        blur + lens.max(spike) + 2.0 * AA_REACH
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
                rim_width: m.rim_width * sf,
                spill_width: m.spill_width * sf,
                rim_spike_width: m.rim_spike_width * sf,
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
        self.distance_rounded(p, 0.0)
    }

    /// [`Self::distance`] with every corner rounded by at least
    /// `min_radius` (item units, still at most half the shorter side).
    pub fn distance_rounded(&self, p: Point, min_radius: f32) -> f64 {
        let mut d = f64::INFINITY;
        for s in self.shapes {
            let radii = s.radii.map(|r| r.max(min_radius));
            let sd = rounded_box_distance(p, s.rect, radii);
            d = if d.is_finite() {
                smooth_min(d, sd, self.smooth)
            } else {
                sd
            };
        }
        d
    }

    /// The field's slope at `p`, from central differences half a unit
    /// either side. A shape's own field slopes by 1 everywhere; where a
    /// smooth union blends two, by less, down to none at the middle of a
    /// neck.
    pub fn gradient(&self, p: Point) -> Vec2 {
        const H: f64 = 0.5;
        let dx = self.distance(p + Vec2::new(H, 0.0)) - self.distance(p - Vec2::new(H, 0.0));
        let dy = self.distance(p + Vec2::new(0.0, H)) - self.distance(p - Vec2::new(0.0, H));
        Vec2::new(dx, dy) / (2.0 * H)
    }

    /// The outward normal at `p`, from the field's slope; zero where it is
    /// flat.
    pub fn normal(&self, p: Point) -> Vec2 {
        self.normal_rounded(p, 0.0)
    }

    /// The outward normal of the field with its corners rounded by at
    /// least `min_radius` ([`Self::distance_rounded`]): the direction the
    /// lens bends along. Rounded by the lens band's width, the bend turns
    /// smoothly through a corner where the outline's own normal turns at
    /// once on the diagonal, so a band wider than the corner draws the
    /// closed, nested loops Apple's `.clear` glass draws over stripes
    /// (Mac round 7).
    pub fn normal_rounded(&self, p: Point, min_radius: f32) -> Vec2 {
        const H: f64 = 0.5;
        let d = |q| self.distance_rounded(q, min_radius);
        let n = Vec2::new(
            d(p + Vec2::new(H, 0.0)) - d(p - Vec2::new(H, 0.0)),
            d(p + Vec2::new(0.0, H)) - d(p - Vec2::new(0.0, H)),
        );
        let len = n.hypot();
        if len > 1e-9 { n / len } else { Vec2::ZERO }
    }

    /// Whether the field can slope by less than 1: only where a smooth
    /// union blends two shapes.
    pub fn blends(&self) -> bool {
        self.smooth > 0.0 && self.shapes.len() > 1
    }

    /// How far the outline is from a point where the field reads `d`,
    /// with `p` the point: `d` over the field's slope there, to first
    /// order. A smooth union's value near a neck is a fraction of that
    /// distance (a twentieth where two capsules 10 apart meet at a
    /// smoothness of 20), and antialiased by the value alone the neck
    /// fades over several pixels where Apple's outline is as sharp as
    /// anywhere (docs/research/liquid-glass.md §10.9). The slope is
    /// floored at [`MIN_SLOPE`].
    pub fn edge_distance(&self, p: Point, d: f64) -> f64 {
        if !self.blends() {
            return d;
        }
        d / self.gradient(p).hypot().max(MIN_SLOPE)
    }
}

/// How much of the outline's light (the rim line and its spike) a point
/// keeps where the field slopes by `slope`: none at [`NECK_DARK`] and
/// below, all from [`NECK_LIT`], a line between. A shape's own outline
/// slopes by 1 and keeps it all; where a smooth union pinches two shapes
/// into a neck the slope falls towards 0, and Apple's neck shows its
/// body's colour right up to the seam (Mac round 6 #4).
pub fn neck_light(slope: f64) -> f32 {
    ((slope - NECK_DARK) / (NECK_LIT - NECK_DARK)).clamp(0.0, 1.0) as f32
}

/// The slope at and below which a neck's outline keeps none of its light.
/// Fitted with [`NECK_LIT`] to Mac round 6's container (two 100 by 44
/// capsules at a spacing of 20, Tinted): over its body, Apple's outline a
/// pixel in is lifted 0.1 of Ljós's where the field slopes by 0.15, 0.76
/// where it slopes by 0.49 and all of it from 0.75.
pub const NECK_DARK: f64 = 0.1;
/// The slope from which a neck's outline keeps all its light.
pub const NECK_LIT: f64 = 0.6;

/// The least slope [`Field::edge_distance`] divides by. DECISION: 0.05,
/// the slope of the pixel two capsules 10 apart meet in at a smoothness
/// of 20 (the kit's container scene); flatter is only the saddle deep
/// inside a merged neck, where the value is already far below the
/// antialiasing's half pixel.
pub const MIN_SLOPE: f64 = 0.05;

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

/// The passes a material's frost takes at `scale` device pixels to the
/// logical pixel: its blur, and the wider gaussian of its tail when it has
/// one ([`Material::tail`]), which a painter draws into a picture of its
/// own.
pub fn frost_plans(material: &Material, scale: f32) -> (BlurPlan, Option<BlurPlan>) {
    let plan = blur_plan(material.blur.max(0.0) * scale);
    let tail = blur_plan(material.blur.max(0.0) * material.blur_tail_scale * scale);
    let tail = (material.tail() > 0.0 && tail.levels > 0).then_some(tail);
    (plan, tail)
}

/// The passes a [`BlurPlan`] runs: a halving and a doubling for each level.
pub fn blur_passes(plan: BlurPlan) -> u32 {
    plan.levels * 2
}

/// What the backdrops of one picture of a window cost a painter that keeps
/// each one's blurred picture while what it depends on is the same: the
/// op, its place on the screen and what lies beneath it. The GPU painters
/// do (`BackdropPaint` in [`crate::b0`]); a CPU raster blurs anew each
/// time it draws one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BackdropFrame {
    /// Backdrops shown that read what lies beneath them.
    pub shown: u32,
    /// Of those, the ones whose picture is taken and blurred again.
    pub redrawn: u32,
    /// The dual-filter passes those ran ([`blur_passes`]), their tails'
    /// included.
    pub blur_passes: u32,
}

impl std::ops::AddAssign for BackdropFrame {
    fn add_assign(&mut self, other: Self) {
        self.shown += other.shown;
        self.redrawn += other.redrawn;
        self.blur_passes += other.blur_passes;
    }
}

/// Counts [`BackdropFrame`]s picture by picture, remembering what each
/// backdrop's kept picture depends on. Platform-independent: it reads only
/// the composed pictures, as the painters' caches do, and keeps what they
/// keep: one picture a node, read from the device pixels it captured.
#[derive(Debug, Default)]
pub struct BackdropTally {
    kept: rustc_hash::FxHashMap<crate::NodeId, KeptPicture>,
}

#[derive(Debug)]
struct KeptPicture {
    op: Arc<BackdropOp>,
    /// Logical to device pixels, the viewport's corner included: a moved
    /// viewport moves the picture on the target even where what it
    /// captures stays the same.
    device: Affine,
    ppp: f32,
    beneath: u64,
    captured: Rect,
}

impl KeptPicture {
    fn holds_for(
        &self,
        op: &Arc<BackdropOp>,
        device: Affine,
        ppp: f32,
        beneath: u64,
        captured: Rect,
    ) -> bool {
        (Arc::ptr_eq(&self.op, op) || *self.op == **op)
            && self.device == device
            && self.ppp == ppp
            && self.beneath == beneath
            && self.captured == captured
    }
}

impl BackdropTally {
    /// What drawing `snap` at `ppp` device pixels to the logical pixel
    /// costs, after the pictures counted before it. A backdrop no longer
    /// shown lets its picture go, as the painters do.
    pub fn frame(&mut self, snap: &FrameSnapshot, ppp: f32) -> BackdropFrame {
        let mut out = BackdropFrame::default();
        let mut kept = std::mem::take(&mut self.kept);
        let scale = f64::from(ppp);
        // The painters' target, in device pixels, with the viewport's
        // corner at its origin.
        let target = Rect::new(
            0.0,
            0.0,
            (snap.viewport.width() * scale).round(),
            (snap.viewport.height() * scale).round(),
        );
        let to_device =
            Affine::scale(scale) * Affine::translate((-snap.viewport.x0, -snap.viewport.y0));
        for (index, item) in snap.items.iter().enumerate() {
            let Some(list) = &item.list else { continue };
            // An item clipped to nothing is skipped before it paints.
            let mut clip = snap.viewport;
            if let Some(id) = item.clip {
                clip = clip.intersect(snap.clip(id).bbox);
            }
            // The painters cut it to whole device pixels, rounding each
            // edge, so a clip narrower than one paints nothing either.
            let cut = to_device.transform_rect_bbox(clip);
            let cut = Rect::new(
                cut.x0.round(),
                cut.y0.round(),
                cut.x1.round(),
                cut.y1.round(),
            )
            .intersect(target);
            if !(cut.width() >= 1.0 && cut.height() >= 1.0) {
                continue;
            }
            let backdrops = list.ops().iter().filter_map(|d| match d {
                DrawOp::Backdrop { op, .. } if op.material.samples() => Some(op),
                _ => None,
            });
            let device = to_device * item.world;
            for op in backdrops {
                let sample = device.transform_rect_bbox(op.sample_region());
                let captured = Rect::new(
                    sample.x0.floor(),
                    sample.y0.floor(),
                    sample.x1.ceil(),
                    sample.y1.ceil(),
                )
                .intersect(target);
                // Off the window: it reads and shows nothing.
                if !(captured.width() >= 1.0 && captured.height() >= 1.0) {
                    continue;
                }
                out.shown += 1;
                let region = bbox_of(item.world, op.sample_region());
                let beneath = beneath_fingerprint(snap, index, region, Rgba::TRANSPARENT);
                // A second backdrop on a node takes the first one's place in
                // the painters' caches, so it reads its picture anew.
                let held = kept
                    .remove(&item.node)
                    .or_else(|| self.kept.remove(&item.node))
                    .filter(|k| k.holds_for(op, device, ppp, beneath, captured));
                if held.is_none() {
                    out.redrawn += 1;
                    let scale = item.world.determinant().abs().sqrt() as f32 * ppp;
                    let (plan, tail) = frost_plans(&op.material, scale);
                    out.blur_passes += blur_passes(plan) + tail.map_or(0, blur_passes);
                }
                self.kept.insert(
                    item.node,
                    held.unwrap_or_else(|| KeptPicture {
                        op: Arc::clone(op),
                        device,
                        ppp,
                        beneath,
                        captured,
                    }),
                );
            }
        }
        out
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
const HEAD_VEC4S: usize = 23;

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
/// binding 0, the blurred picture at 1, its sampler at 2,
/// [`quad_uniforms`] at 3, the sharp picture at 4 (read only where
/// [`Material::clarity`] is above 0) and the frost's wider gaussian at 5
/// (read only where [`Material::tail`] is above 0; the blurred picture
/// serves otherwise). Blend premultiplied source-over.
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
    let (shadow_off, shadow_blur, shadow_sides, shadow_c) = match &op.shadow {
        Some(s) => (s.offset, s.blur, s.sides, s.color),
        None => (Vec2::ZERO, 0.0, 1.0, Rgba::TRANSPARENT),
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
    // params2: lensing (device px, signed), edge (device px), dispersion,
    // rim.
    v.extend([
        m.lensing * scale,
        m.edge.max(0.0) * scale,
        m.dispersion.clamp(0.0, 1.0),
        m.rim.clamp(0.0, 1.0),
    ]);
    // params3: light direction, highlight, opacity.
    v.extend([lx, ly, m.highlight.clamp(0.0, 1.0), place.opacity]);
    // params4: rim width (device px), the rim's opposite side, the tone's
    // knee and slope.
    v.extend([
        m.rim_width.max(0.0) * scale,
        m.rim_opposite.clamp(0.0, 1.0),
        m.tone_knee.clamp(0.0, 1.0),
        m.tone_slope.clamp(0.0, 1.0),
    ]);
    // params5: the spill, its width (device px), the clarity, the tone's
    // width.
    v.extend([
        m.spill.clamp(0.0, 1.0),
        m.spill_width.max(0.0) * scale,
        m.clarity.clamp(0.0, 1.0),
        tone_width(m.tone_width),
    ]);
    // params6: the rim's spike, its width (device px), the sharp
    // picture's tap spread (device px), the lens's fall-off.
    v.extend([
        m.rim_spike.max(0.0),
        m.rim_spike_width.max(0.0) * scale,
        sharp_spread(scale),
        m.lens_falloff.max(0.0),
    ]);
    // params7: the chroma's share of the tone curve's scale.
    v.extend([m.tone_chroma.clamp(0.0, 1.0), 0.0, 0.0, 0.0]);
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
    v.extend(premul(m.contrast_fill));
    v.extend(premul(opaque(m.opaque)));
    v.extend(premul(border_c));
    // shadow: offset (item units), blur (item units), its sides' share,
    // then its colour.
    v.extend([
        shadow_off.x as f32,
        shadow_off.y as f32,
        shadow_blur.max(0.0),
        shadow_sides.clamp(0.0, 1.0),
    ]);
    v.extend(premul(shadow_c));
    // frost: the wider gaussian's share, the lens profile's knot count,
    // and the saturation luma's red and blue (green is what is left); then
    // the profile's knots.
    let [wr, _, wb] = m.saturation_luma.weights();
    v.extend([m.tail(), f32::from(m.lens_profile.len), wr, wb]);
    v.extend(m.lens_profile.knots);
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

/// What [`Tier::Opaque`] draws inside the shapes, beneath the border:
/// [`Material::opaque`] with [`Material::fill`] laid over it, as the
/// reference's `shade` and the shader draw it. A mesh that stands in for
/// them draws this colour so the three agree.
// Only B0's opaque mesh draws it; a build without B0 has no caller.
#[cfg(feature = "b0")]
pub fn opaque_colour(m: &Material) -> Rgba {
    let o = opaque(m.opaque);
    let [r, g, b, a] = over([o.r, o.g, o.b, 1.0], m.fill);
    Rgba::from_premul(r, g, b, a)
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

/// How soft the sharp picture is, in logical pixels: the sigma of the
/// blur Apple's glass leaves on the backdrop it shows as it is. On macOS 27
/// at 2x one device pixel on each side of an edge moves a quarter of the
/// way, [¼, ½, ¼], a sigma of 0.707 device pixels
/// (docs/research/liquid-glass.md §10.15). Not a material's number: every
/// glass shows it.
pub const SHARP_SOFTNESS: f32 = std::f32::consts::FRAC_1_SQRT_2 * 0.5;

/// How far, in device pixels on each axis, the four bilinear taps that read
/// the sharp picture sit from the point, at `scale` device pixels per
/// logical one. Taps at (±o, ±o) move the pixel beside an edge o / 2 of
/// the way to the other side. What a blur moves a whole pixel by grows
/// with its sigma in that pixel's units, not with the sigma's square: a
/// pixel at 1x covers two at 2x, one moved a quarter and one not at all,
/// so it moves an eighth. So o is [`SHARP_SOFTNESS`] in device pixels
/// over √2: 0.5 at 2x, 0.25 at 1x (Mac round 5: at 0.125, 1x stripes
/// under small Clear glass read 201 light and 96 dark against Apple's
/// 198 to 201 and 98 to 100). Past a pixel the taps would skip one, so it
/// stops there.
pub fn sharp_spread(scale: f32) -> f32 {
    (SHARP_SOFTNESS * scale * std::f32::consts::FRAC_1_SQRT_2).min(1.0)
}

/// The blurred picture and the scale it was shrunk by, and the sharp one
/// when the material shows some of it.
struct Blurred {
    plane: Plane,
    shrink: usize,
    /// The wider gaussian, its shrink and its share (`Material::blur_tail`).
    tail: Option<(Plane, usize, f32)>,
    sharp: Option<Plane>,
    /// [`sharp_spread`], device pixels.
    spread: f64,
    /// The captured picture's corner, in device pixels.
    x: f64,
    y: f64,
}

impl Blurred {
    fn new(
        c: &Captured<'_>,
        sigma_px: f32,
        (tail, tail_scale): (f32, f32),
        keep_sharp: bool,
        spread: f32,
    ) -> Self {
        let full = Plane::from_captured(c);
        // A blur this wide loses nothing to a smaller picture, and the
        // passes over it cost the square of the shrink less.
        // A box of `shrink` alone lets a pattern near its size through as
        // a slow beat the blur keeps: 4-point stripes at 2x, shrunk by 3,
        // rippled 2 levels under `.clear` Tinted glass where Apple's and
        // the 1x picture are flat (Mac round 10). A gaussian of half a
        // block first stops it, and the blur after takes only the rest.
        let frost = |sigma: f32| {
            let shrink = ((sigma / 3.0).floor() as usize).clamp(1, 8);
            let pre = if shrink > 1 { 0.5 * shrink as f32 } else { 0.0 };
            let rest = (sigma * sigma - pre * pre).max(0.0).sqrt();
            (
                full.blurred(pre)
                    .shrink(shrink)
                    .blurred(rest / shrink as f32),
                shrink,
            )
        };
        let (plane, shrink) = frost(sigma_px);
        let tail = (tail > 0.0).then(|| {
            let (p, s) = frost(sigma_px * tail_scale);
            (p, s, tail)
        });
        Self {
            plane,
            shrink,
            tail,
            sharp: keep_sharp.then_some(full),
            spread: f64::from(spread),
            x: f64::from(c.x),
            y: f64::from(c.y),
        }
    }

    /// The frosted colour at device point `p`.
    fn at(&self, p: Point) -> [f32; 4] {
        let read = |plane: &Plane, shrink: usize| {
            let s = shrink as f64;
            plane.sample((p.x - self.x) / s, (p.y - self.y) / s)
        };
        let near = read(&self.plane, self.shrink);
        match &self.tail {
            Some((plane, shrink, share)) => {
                let far = read(plane, *shrink);
                std::array::from_fn(|i| near[i] + (far[i] - near[i]) * share)
            }
            None => near,
        }
    }

    /// The sharp colour at device point `p`, softened by
    /// [`SHARP_SOFTNESS`], or the frosted one when the sharp picture was
    /// not kept.
    fn sharp_at(&self, p: Point) -> [f32; 4] {
        match &self.sharp {
            Some(plane) => {
                let (x, y, o) = (p.x - self.x, p.y - self.y, self.spread);
                let taps = [
                    plane.sample(x - o, y - o),
                    plane.sample(x + o, y - o),
                    plane.sample(x - o, y + o),
                    plane.sample(x + o, y + o),
                ];
                std::array::from_fn(|i| taps.iter().map(|t| t[i]).sum::<f32>() * 0.25)
            }
            None => self.at(p),
        }
    }

    /// What the material reads at `p`: the sharp picture `clarity` of the
    /// way, and how much the two differ there, 0..1, the contrast fill's
    /// share.
    fn mixed(&self, p: Point, clarity: f32) -> ([f32; 3], f32) {
        let frosted = straight(self.at(p));
        if clarity <= 0.0 {
            return (frosted, 0.0);
        }
        let sharp = straight(self.sharp_at(p));
        let c = std::array::from_fn(|i| frosted[i] + (sharp[i] - frosted[i]) * clarity);
        (c, contrast(sharp, frosted))
    }
}

/// Rec. 601 luma on gamma-encoded channels, as MultiEffect's saturation.
pub fn luma(c: [f32; 3]) -> f32 {
    SaturationLuma::REC_601.of(c)
}

/// The luma a saturation turns colours about: weights of red, green and
/// blue on gamma-encoded channels, kept summing to 1 so a grey stays put.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SaturationLuma([f32; 3]);

impl SaturationLuma {
    /// Rec. 601's, MultiEffect's.
    pub const REC_601: Self = Self([0.299, 0.587, 0.114]);

    /// Weights `w` scaled to sum to 1, or Rec. 601's when they are not
    /// three finite, non-negative numbers with a positive sum.
    pub fn new(w: [f32; 3]) -> Self {
        let sum: f32 = w.iter().sum();
        if w.iter().any(|v| !v.is_finite() || *v < 0.0) || sum <= 0.0 || !sum.is_finite() {
            return Self::REC_601;
        }
        Self(w.map(|v| v / sum))
    }

    pub fn weights(self) -> [f32; 3] {
        self.0
    }

    /// The luma of `c`.
    pub fn of(self, c: [f32; 3]) -> f32 {
        self.0[0] * c[0] + self.0[1] * c[1] + self.0[2] * c[2]
    }
}

impl Default for SaturationLuma {
    fn default() -> Self {
        Self::REC_601
    }
}

/// A small, fixed hash of a pixel's position to -0.5..0.5, the grain.
fn grain(x: i64, y: i64) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0 - 0.5
}

/// How much the sharp picture differs from the frosted one at a pixel,
/// 0..1: twice the difference of their lumas, so a pixel half a step off
/// the blur's average counts fully. Stripes under a blur differ by about
/// half everywhere; a flat colour does not at all.
pub fn contrast(sharp: [f32; 3], frosted: [f32; 3]) -> f32 {
    (2.0 * (luma(sharp) - luma(frosted)).abs()).clamp(0.0, 1.0)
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

/// [`Material::lens_falloff`] by default: the lens fades as the square
/// of the way across its band.
pub const LENS_FALLOFF: f32 = 2.0;

/// The most knots a [`LensProfile`] has.
pub const LENS_KNOTS: usize = 8;

/// A factor on the lens's bend at each depth across its band: knots at
/// even steps from the outline (the first) to the band's inner side (the
/// last), joined by a Catmull-Rom spline, so a profile measured at a few
/// depths bends smoothly between them. Fewer than 2 knots is a factor of
/// 1 everywhere.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LensProfile {
    pub knots: [f32; LENS_KNOTS],
    pub len: u8,
}

impl LensProfile {
    /// The profile of the first [`LENS_KNOTS`] of `knots`.
    pub fn new(knots: &[f32]) -> Self {
        let mut p = Self::default();
        for (k, v) in p.knots.iter_mut().zip(knots) {
            *k = *v;
        }
        p.len = knots.len().min(LENS_KNOTS) as u8;
        p
    }

    /// The factor at `u`, 0 at the outline to 1 at the band's inner side.
    pub fn at(&self, u: f32) -> f32 {
        let n = usize::from(self.len);
        if n < 2 {
            return 1.0;
        }
        let t = u.clamp(0.0, 1.0) * (n - 1) as f32;
        let i = (t.floor() as usize).min(n - 2);
        let f = t - i as f32;
        let k = |j: isize| self.knots[j.clamp(0, n as isize - 1) as usize];
        let i = i as isize;
        catmull_rom(k(i - 1), k(i), k(i + 1), k(i + 2), f)
    }
}

/// The uniform Catmull-Rom spline from `b` to `c` at `f`, 0..1.
fn catmull_rom(a: f32, b: f32, c: f32, d: f32, f: f32) -> f32 {
    let f2 = f * f;
    0.5 * (2.0 * b
        + (c - a) * f
        + (2.0 * a - 5.0 * b + 4.0 * c - d) * f2
        + (3.0 * (b - c) + d - a) * f2 * f)
}

/// [`Material::tone_width`] by default: the curve bends from slope 1 to
/// [`Material::tone_slope`] over this much of the luma, centred on
/// [`Material::tone_knee`].
pub const TONE_WIDTH: f32 = 0.2;

/// The knee's width as the curve takes it: never so narrow that the
/// parabola divides by nothing.
pub fn tone_width(w: f32) -> f32 {
    w.clamp(0.001, 2.0)
}

/// A luma through the tone curve: unchanged up to `knee - width/2`, a
/// line of slope `slope` through `(knee, knee)` past `knee + width/2`,
/// and a parabola between that meets both with their slopes. A slope of 1
/// is the identity.
pub fn tone(v: f32, knee: f32, slope: f32, width: f32) -> f32 {
    if slope >= 1.0 {
        return v;
    }
    let width = tone_width(width);
    let lo = knee - width / 2.0;
    let hi = knee + width / 2.0;
    if v <= lo {
        v
    } else if v >= hi {
        knee + (v - knee) * slope
    } else {
        let x = v - lo;
        v + (slope - 1.0) * x * x / (2.0 * width)
    }
}

/// How wide the rim's spike is, in logical pixels: on a 2x display the
/// outline's device pixel and 0.28 of the next, 0.64 of the edge pixel at
/// 1x. Apple's on macOS 27 at 2x, on the sides, where the rim line is
/// dark: the first device pixel as bright as Ljós's at a width of one,
/// the second +19 over the body in light and +15 in dark against a spike
/// of +63 and +62, 0.30 and 0.25 of it (docs/research/liquid-glass.md
/// §10.4). DECISION: one width for both, 0.28. It is the default, and
/// the dark glass's; round 5 measured light's spike reaching 0.38 into
/// the second pixel, and the Liquid Glass style sets that one through
/// `BackdropEffect.rimSpikeWidth`.
pub const RIM_SPIKE_WIDTH: f32 = 0.64;

/// How much of a pixel at depth `depth` (device pixels in from the edge
/// to its centre) the spike `width` device pixels wide covers.
pub fn spike_cover(depth: f32, width: f32) -> f32 {
    let lo = (depth - 0.5).max(0.0);
    let hi = (depth + 0.5).min(width);
    (hi - lo).clamp(0.0, 1.0)
}

/// The rim line's light at a depth `t` inside the shape, counted in
/// [`Material::rim_width`]s, as a share of [`Material::rim`]: a core that
/// fades over the first 1.4 widths and a faint tail out to
/// [`RIM_REACH`] widths, 0.75 to 0.25 at the edge, where it is 1.
///
/// Fitted to Apple's glass on macOS 27 at 2x (docs/research/liquid-glass.md
/// §10.4): its top edge reads +57 over light glass and +59 over dark at the
/// edge pixel, +11 a pixel in and a few levels to 3 points in; its sides
/// read nothing.
pub fn rim_profile(t: f32) -> f32 {
    // Outside the shape, where only the antialiased edge is drawn, the
    // line is as bright as at the edge.
    let t = t.max(0.0);
    if t >= RIM_REACH {
        return 0.0;
    }
    let x = (t / 1.4).min(1.0);
    let core = 1.0 - x * x * (3.0 - 2.0 * x);
    let tail = 1.0 - t / RIM_REACH;
    0.75 * core + 0.25 * tail * tail
}

/// How deep the rim line reaches, in [`Material::rim_width`]s.
pub const RIM_REACH: f32 = 7.0;

/// The radius, in lens band widths, every corner is rounded to at least
/// for the direction the lens bends along ([`Field::normal_rounded`]).
/// Where the band is wider than a corner (`.clear`'s), the bend still
/// leans sideways a little past where the outline's arc ends, as
/// Apple's does: 1.05 brings `.clear`'s fold over stripes along its top
/// edge from an rms of 14.3 levels to 4.7 (Mac round 10,
/// docs/research/liquid-glass.md §10.2). Mirrored in the glass shader.
pub const LENS_ROUNDING: f32 = 1.05;

/// What the material makes of the colour `c` (straight) read from
/// beneath, before the rim, glow, border and coverage.
pub fn colour(m: &Material, c: [f32; 3]) -> [f32; 3] {
    let l = m.saturation_luma.of(c);
    let mut c = c.map(|v| l + (v - l) * m.saturation);
    c = c.map(|v| (v + m.brightness).max(0.0));
    let (knee, slope) = (m.tone_knee.clamp(0.0, 1.0), m.tone_slope.clamp(0.0, 1.0));
    if slope < 1.0 {
        // The curve bends the luma, and every channel is scaled by what
        // it did to it: a colour keeps its hue and its chroma, where a
        // curve on each channel would pull a vivid channel down to its
        // duller ones. Apple's dark glass, measured on macOS 27, keeps
        // a blue bar blue (docs/research/liquid-glass.md §10.6). A grey's
        // luma is the grey, so the ramp is as a curve on each channel
        // makes it, past white too.
        let l = luma(c);
        if l > 0.0 {
            let k = tone(l, knee, slope, m.tone_width) / l;
            // The chroma, what a channel is beyond the luma, is scaled by
            // k^tone_chroma: at 1 the channels are all scaled by k. A curve
            // with knee and slope near 0 can take a near-black's luma below
            // 0; a fractional power of that ratio is NaN, so it scales the
            // chroma by k as every channel is, and the colour stays black.
            let kc = if k > 0.0 {
                k.powf(m.tone_chroma.clamp(0.0, 1.0))
            } else {
                k
            };
            c = c.map(|v| l * k + (v - l) * kc);
        }
    }
    // DECISION: no clamp to white here. Apple's dark glass keeps what
    // goes past white until its fill: the #6666cc bar's blue under dark
    // Clear reads 212, a pre-fill 1.07, where a clamp here left 199 (Mac
    // round 6). `shade` clamps after the fill. The tint blends the
    // colour as it is; its own hue stays clamped.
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
    let blurred = m.samples().then(|| {
        Blurred::new(
            beneath,
            m.blur.max(0.0) * scale as f32,
            (m.tail(), m.blur_tail_scale),
            m.clarity > 0.0,
            sharp_spread(scale as f32),
        )
    });
    let (lx, ly) = light_direction(m.light_angle);
    let lens_px = f64::from(m.lensing) * scale;
    let edge_px = f64::from(m.edge.max(0.0)) * scale;
    let rim_px = f64::from(m.rim_width.max(0.0)) * scale;
    let spill_px = f64::from(m.spill_width.max(0.0)) * scale;
    let full = m.tier == Tier::Full;
    let hl_r = f64::from(highlight_radius(op.shape_bounds()));
    let shading = Shading {
        linear,
        lens_px,
        edge_px,
        lens_falloff: f64::from(m.lens_falloff.max(0.0)),
        lens_profile: m.lens_profile,
        rim_px,
        spill_px,
        light: (lx, ly),
        full,
        hl_r,
        scale,
        d_aa: 0.0,
    };
    let (x0, y0, w, h) = area;
    let mut out = vec![0u8; w as usize * h as usize * 4];
    for row in 0..h {
        for col in 0..w {
            let dev = Point::new(
                f64::from(x0) + f64::from(col) + 0.5,
                f64::from(y0) + f64::from(row) + 0.5,
            );
            let local = to_local * dev;
            let d = field.distance(local);
            let d_px = d * scale;
            // The slope is at most 1, so a value of half a pixel or more
            // is outside either way, and only nearer ones pay for it.
            let d_aa = if d_px < 0.5 {
                field.edge_distance(local, d) * scale
            } else {
                d_px
            };
            let coverage = (0.5 - d_aa).clamp(0.0, 1.0) as f32;
            let mut px = [0.0f32; 4];
            if coverage > 0.0 {
                let glass = shade(
                    m,
                    &field,
                    blurred.as_ref(),
                    local,
                    dev,
                    d_px,
                    Shading { d_aa, ..shading },
                );
                px = glass.map(|v| v * coverage * place.opacity);
            }
            if coverage < 1.0
                && let Some(s) = &op.shadow
            {
                let a = shadow_alpha(&field, local - s.offset, s) * (1.0 - coverage);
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
    lens_falloff: f64,
    lens_profile: LensProfile,
    rim_px: f64,
    spill_px: f64,
    light: (f32, f32),
    full: bool,
    hl_r: f64,
    scale: f64,
    /// The pixel's distance from the outline ([`Field::edge_distance`]),
    /// device pixels: what the pixel-wide parts (the rim line, the
    /// spike, the border) are measured from. The wide bands (the lens,
    /// the spill) keep the field's value, which inside a merged neck
    /// stays near the outline where the distance runs far off.
    d_aa: f64,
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
    // How deep in the rim line, in its widths.
    let depth = if s.rim_px > 0.0 {
        (-s.d_aa / s.rim_px) as f32
    } else {
        RIM_REACH
    };
    let rim_on = s.full && m.rim > 0.0 && depth < RIM_REACH;
    let spike_w = m.rim_spike_width.max(0.0) * s.scale as f32;
    let spike = if s.full && m.rim_spike > 0.0 {
        m.rim_spike * spike_cover((-s.d_aa) as f32, spike_w)
    } else {
        0.0
    };
    // Where two shapes blend into a neck the outline's light fades.
    let neck = if (rim_on || spike > 0.0) && field.blends() {
        neck_light(field.gradient(local).hypot())
    } else {
        1.0
    };
    let spike = spike * neck;
    // How much of the edge spills in here: its share at the edge, fading
    // to none `spill_px` in.
    let spill = if s.full && s.spill_px > 0.0 {
        let k = (1.0 + d_px / s.spill_px).clamp(0.0, 1.0) as f32;
        m.spill.clamp(0.0, 1.0) * k * k
    } else {
        0.0
    };
    let normal = if s.full && (e > 0.0 || rim_on || spill > 0.0 || spike > 0.0) {
        let n = s.linear * field.normal(local).to_point();
        let n = n.to_vec2();
        let len = n.hypot();
        if len > 1e-9 { n / len } else { Vec2::ZERO }
    } else {
        Vec2::ZERO
    };
    let clarity = if m.tier == Tier::Opaque {
        0.0
    } else {
        m.clarity.clamp(0.0, 1.0)
    };
    let mut busy = 0.0;
    let mut c: [f32; 3] = match (m.tier, blurred) {
        (Tier::Opaque, _) | (_, None) => {
            let o = opaque(m.opaque);
            [o.r, o.g, o.b]
        }
        (_, Some(b)) => {
            // `e` is 0 beyond the band, where any power must give 0.
            let bend = if e > 0.0 {
                s.lens_px * e.powf(s.lens_falloff) * f64::from(s.lens_profile.at((1.0 - e) as f32))
            } else {
                0.0
            };
            // The bend's direction: the normal of the outline rounded by
            // at least [`LENS_ROUNDING`] of the band's width
            // (`Field::normal_rounded`); none where the tier draws no lens.
            let along = if s.full && bend != 0.0 {
                let min_radius = (s.edge_px / s.scale) as f32 * LENS_ROUNDING;
                let n = s.linear * field.normal_rounded(local, min_radius).to_point();
                let n = n.to_vec2();
                let len = n.hypot();
                if len > 1e-9 { n / len } else { Vec2::ZERO }
            } else {
                normal
            };
            let (mut c, contrast) = if bend != 0.0 && m.dispersion > 0.0 {
                let spread = f64::from(m.dispersion.clamp(0.0, 1.0)) * DISPERSION;
                let (r, _) = b.mixed(dev + along * (bend * (1.0 + spread)), clarity);
                let (g, contrast) = b.mixed(dev + along * bend, clarity);
                let (bl, _) = b.mixed(dev + along * (bend * (1.0 - spread)), clarity);
                ([r[0], g[1], bl[2]], contrast)
            } else {
                b.mixed(dev + along * bend, clarity)
            };
            busy = contrast;
            if spill > 0.0 {
                // The edge nearest this pixel: `-d_px` along the outward
                // normal, outward from inside and inward from the
                // antialiased fringe.
                // Its light, not its hue: beside an orange bar Apple's
                // yellow stays as green of red as it is (round 9).
                let (at, _) = b.mixed(dev - normal * d_px, clarity);
                let lift = (luma(at) - luma(c)) * spill;
                c = c.map(|v| v + lift);
            }
            c
        }
    };
    if m.tier != Tier::Opaque {
        c = colour(m, c);
    }
    let mut p = [c[0], c[1], c[2], 1.0];
    p = over(p, m.fill);
    if clarity > 0.0 && m.contrast_fill.a > 0.0 && busy > 0.0 {
        p = over(p, m.contrast_fill.with_opacity(busy));
    }
    // What `colour` carried past white stops at white once the fills
    // have darkened it: a premultiplied colour never passes its alpha.
    for v in &mut p[..3] {
        *v = v.min(1.0);
    }
    if m.noise > 0.0 && m.tier != Tier::Opaque {
        let n = grain(dev.x.floor() as i64, dev.y.floor() as i64) * m.noise;
        for v in &mut p[..3] {
            *v = (*v + n).clamp(0.0, 1.0);
        }
    }
    if rim_on {
        let facing = (normal.x as f32) * s.light.0 + (normal.y as f32) * s.light.1;
        let opposite = m.rim_opposite.clamp(0.0, 1.0);
        let lit = facing.max(0.0).powi(2) + opposite * (-facing).max(0.0).powi(2);
        // DECISION: the line adds light rather than screening it: Apple's
        // reads +57 over light glass and +59 over dark, one lift on two
        // bases, where a screen would lift the dark one twice as much.
        let lift = m.rim.clamp(0.0, 1.0) * rim_profile(depth) * lit * neck;
        for v in &mut p[..3] {
            *v = (*v + lift).min(1.0);
        }
    }
    if spike > 0.0
        && let Some(b) = blurred
    {
        // The frosted picture a band's width beyond the edge: the light
        // the outline catches, whatever the light's direction.
        let beyond = straight(b.at(dev - normal * (d_px - s.edge_px)));
        for (v, l) in p[..3].iter_mut().zip(beyond) {
            *v = (*v + spike * l).min(1.0);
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
            let inner = (s.d_aa + w + 0.5).clamp(0.0, 1.0) as f32;
            p = over(p, color.with_opacity(inner));
        }
    }
    p
}

/// The shadow's strength at `p` (item coordinates, already moved back by
/// its offset): an error-function-like falloff from the shape's edge over
/// `blur`, half at the edge.
fn shadow_alpha(field: &Field<'_>, p: Point, s: &BackdropShadow) -> f32 {
    let d = field.distance(p);
    let blur = f64::from(s.blur);
    let a = if blur <= 0.0 {
        (0.5 - d).clamp(0.0, 1.0) as f32
    } else {
        // A smoothstep over ±blur is within a few hundredths of the
        // gaussian's integral for a deviation of blur / 2.
        let t = ((d + blur) / (2.0 * blur)).clamp(0.0, 1.0);
        (1.0 - t * t * (3.0 - 2.0 * t)) as f32
    };
    a * shadow_sides(field, p, s)
}

/// What [`BackdropShadow::sides`] leaves of the shadow at `p`: the
/// field's slope along the offset is the outline's outward direction's
/// share of it, 1 beyond the side the offset points to and −1 beyond
/// the far one.
fn shadow_sides(field: &Field<'_>, p: Point, s: &BackdropShadow) -> f32 {
    let len = s.offset.hypot();
    if s.sides >= 1.0 || len <= 1e-9 {
        return 1.0;
    }
    const H: f64 = 0.5;
    let o = s.offset / len;
    let along = ((field.distance(p + o * H) - field.distance(p - o * H)) / (2.0 * H))
        .clamp(-1.0, 1.0) as f32;
    // Floored above 0 as the shader's `pow` must be.
    s.sides.max(1e-6).powf(1.0 - along)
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
                    c = lay(c, op, local, item.opacity, image_mean);
                }
            }
            sum += lightness(straight(c));
        }
    }
    sum / (PROBES * PROBES) as f32
}

const MID_GREY: Rgba = Rgba::from_premul(0.5, 0.5, 0.5, 1.0);

/// `c` with what `op` paints at `p` (its own coordinates) laid over it,
/// faded by `opacity`; a blend group's ops are laid over nothing first and
/// then mixed with `c` by its mode.
fn lay(
    c: [f32; 4],
    op: &DrawOp,
    p: Point,
    opacity: f32,
    image_mean: &mut dyn FnMut(&crate::image::ImageHandle) -> Option<Rgba>,
) -> [f32; 4] {
    if let DrawOp::Blend { mode, ops, .. } = op {
        let mut layer = [0.0; 4];
        for op in ops.iter() {
            layer = lay(layer, op, p, opacity, image_mean);
        }
        let [r, g, b, a] = c;
        let [sr, sg, sb, sa] = layer;
        let out = mode.composite(
            Rgba::from_premul(r, g, b, a),
            Rgba::from_premul(sr, sg, sb, sa),
        );
        return [out.r, out.g, out.b, out.a];
    }
    match op_colour_at(op, p, image_mean) {
        Some(src) => over(c, src.with_opacity(opacity)),
        None => c,
    }
}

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
        // As faded and tinted as it is drawn: a particle at a tenth of its
        // opacity hides a tenth of what lies behind it, not all of it.
        DrawOp::Image {
            image,
            dst,
            opacity,
            tint,
            ..
        } => dst.contains(p).then(|| {
            let c = image_mean(image).unwrap_or(MID_GREY);
            let c = tint.map_or(c, |t| {
                Rgba::from_premul(c.r * t.r, c.g * t.g, c.b * t.b, c.a * t.a)
            });
            c.with_opacity(*opacity)
        }),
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
        // Laid by `lay`, which mixes the group by its mode.
        DrawOp::Shadow { .. } | DrawOp::Blend { .. } => None,
        // Drawn by T alone, which draws no glass: nothing a glass painter
        // draws lies beneath it.
        DrawOp::Coverage { .. } => None,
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
    fn the_sharp_pictures_spread_grows_with_the_scale_not_its_square() {
        // Apple's 2x picture moves the device pixel beside an edge a
        // quarter of the way (o / 2 = 0.25); read at 1x the pixel covers
        // that one and one that does not move, an eighth (o = 0.25).
        for (scale, spread) in [(1.0, 0.25), (2.0, 0.5), (3.0, 0.75), (8.0, 1.0)] {
            let o = sharp_spread(scale);
            assert!((o - spread).abs() < 1e-6, "{scale}: {o}");
        }
    }

    #[test]
    fn a_smooth_union_bridges_a_gap_smaller_than_its_smoothness() {
        let a = BackdropShape::rounded(Rect::new(0.0, 0.0, 40.0, 40.0), 20.0);
        let b = BackdropShape::rounded(Rect::new(50.0, 0.0, 90.0, 40.0), 20.0);
        let mut op = BackdropOp::single(a, Material::default());
        op.shapes.push(b);
        // A spacing of 30 bridges a gap of 10: at its middle the union
        // reaches 5 - 30 / 4 inside; 4 does not.
        op.smooth = 30.0;
        assert!(op.field().distance(Point::new(45.0, 20.0)) < 0.0);
        op.smooth = 4.0;
        assert!(op.field().distance(Point::new(45.0, 20.0)) > 0.0);
    }

    #[test]
    fn a_gap_of_half_the_smoothness_touches_at_most_at_a_point() {
        let a = BackdropShape::rounded(Rect::new(0.0, 0.0, 40.0, 40.0), 20.0);
        let b = BackdropShape::rounded(Rect::new(50.0, 0.0, 90.0, 40.0), 20.0);
        let mut op = BackdropOp::single(a, Material::default());
        op.shapes.push(b);
        op.smooth = 20.0;
        // At the gap's middle the union only reaches the gap's middle...
        assert!(op.field().distance(Point::new(45.0, 20.0)).abs() < 1e-9);
        // ...and above it, where the caps curve away, stays open: each cap
        // is 6.9 away, the union pulls in 5.
        assert!(op.field().distance(Point::new(45.0, 10.0)) > 1.5);
        // Twice the smoothness, the old reading of a spacing, closes it.
        op.smooth = 40.0;
        assert!(op.field().distance(Point::new(45.0, 10.0)) < -2.5);
    }

    #[test]
    fn two_capsules_half_their_spacing_apart_meet_tip_to_tip() {
        // The reference kit's container scene: 100 x 44 capsules 10 apart
        // in a group of spacing 20. Apple's (round 4) reach into the gap
        // and meet at its middle; two points above the middle the gap is
        // one or two points open, six above about eight.
        let a = BackdropShape::rounded(Rect::new(0.0, 0.0, 100.0, 44.0), 22.0);
        let b = BackdropShape::rounded(Rect::new(110.0, 0.0, 210.0, 44.0), 22.0);
        let mut op = BackdropOp::single(a, Material::default());
        op.shapes.push(b);
        op.smooth = 20.0;
        let at = |x: f64, y: f64| op.field().distance(Point::new(x, y));
        assert!(at(105.0, 22.0).abs() < 1e-9);
        // Two above the middle: open from 103.8 to 106.2.
        assert!(at(105.0, 20.0) > 0.0);
        assert!(at(103.4, 20.0) < 0.0 && at(106.6, 20.0) < 0.0);
        // Six above: open from 101.3 to 108.7, where each cap alone
        // leaves 99.2 to 110.8 open.
        assert!(at(101.8, 16.0) > 0.0 && at(108.2, 16.0) > 0.0);
        assert!(at(100.8, 16.0) < 0.0 && at(109.2, 16.0) < 0.0);
    }

    #[test]
    fn a_neck_is_antialiased_by_its_distance_not_its_value() {
        // The container scene again, one and a half points from the
        // gap's middle on the centre row: the union reads -0.11, sloping
        // by 0.15, so the outline is 0.75 away.
        let a = BackdropShape::rounded(Rect::new(0.0, 0.0, 100.0, 44.0), 22.0);
        let b = BackdropShape::rounded(Rect::new(110.0, 0.0, 210.0, 44.0), 22.0);
        let mut op = BackdropOp::single(a, Material::default());
        op.shapes.push(b);
        op.smooth = 20.0;
        let field = op.field();
        let p = Point::new(103.5, 22.0);
        let d = field.distance(p);
        assert!((d + 0.1125).abs() < 0.005, "{d}");
        assert!((field.gradient(p).hypot() - 0.15).abs() < 0.01);
        let e = field.edge_distance(p, d);
        assert!((e + 0.75).abs() < 0.03, "{e}");
        // Away from the neck the slope is 1 and the two agree.
        let q = Point::new(-0.5, 22.0);
        assert!((field.edge_distance(q, field.distance(q)) - 0.5).abs() < 1e-6);
        // A lone shape, or no smoothing, is never divided.
        op.smooth = 0.0;
        assert!(!op.field().blends());
        assert_eq!(op.field().edge_distance(p, 0.25), 0.25);
    }

    #[test]
    fn a_necks_outline_keeps_less_of_its_light_the_flatter_the_field() {
        assert_eq!(neck_light(1.0), 1.0);
        assert_eq!(neck_light(NECK_LIT), 1.0);
        assert_eq!(neck_light(NECK_DARK), 0.0);
        assert_eq!(neck_light(0.05), 0.0);
        // A pixel in from the container's seam: Apple's is lifted about a
        // tenth as much, and half way up the neck about three quarters.
        assert!((neck_light(0.15) - 0.1).abs() < 1e-6);
        assert!((neck_light(0.49) - 0.78).abs() < 1e-6);
    }

    #[test]
    fn a_necks_spike_fades_and_a_lone_shapes_does_not() {
        // Grey glass over white, its spike half the white beside it, the
        // container's capsules at a spacing of 20.
        let grey = Rgba::from_premul(0.5, 0.5, 0.5, 1.0);
        let m = Material {
            fill: grey,
            rim_spike: 0.5,
            rim_spike_width: 2.0,
            ..Material::default()
        };
        let a = BackdropShape::rounded(Rect::new(0.0, 0.0, 100.0, 44.0), 22.0);
        let b = BackdropShape::rounded(Rect::new(110.0, 0.0, 210.0, 44.0), 22.0);
        let mut op = BackdropOp::single(a, m);
        op.shapes.push(b);
        op.smooth = 20.0;
        let pixels = vec![0xffu8; 220 * 44 * 4];
        let beneath = Captured {
            pixels: &pixels,
            width: 220,
            height: 44,
            x: 0,
            y: 0,
        };
        let place = Placement {
            to_device: Affine::IDENTITY,
            captured: Rect::new(0.0, 0.0, 220.0, 44.0),
            opacity: 1.0,
        };
        let out = glass_cpu(&op, &place, &beneath, (0, 0, 220, 44));
        let red = |x: usize, y: usize| out[(y * 220 + x) * 4];
        // The left end slopes by 1: all of the spike.
        assert!(red(0, 22) > 250, "{}", red(0, 22));
        // 1.5 from the seam on the centre row, sloping by 0.15: a tenth.
        assert!(
            (i32::from(red(103, 22)) - 141).abs() <= 4,
            "{}",
            red(103, 22)
        );
    }

    #[test]
    fn the_tone_curve_keeps_the_shadows_and_compresses_past_its_knee() {
        for v in [0.0, 0.2, 0.47] {
            assert_eq!(tone(v, 0.58, 0.3, TONE_WIDTH), v);
        }
        // Past the knee's width, a line of the slope through the knee.
        assert!((tone(0.9, 0.58, 0.3, TONE_WIDTH) - (0.58 + 0.32 * 0.3)).abs() < 1e-6);
        // It meets both sides without a step.
        for edge in [0.48, 0.68] {
            let below = tone(edge - 1e-4, 0.58, 0.3, TONE_WIDTH);
            let above = tone(edge + 1e-4, 0.58, 0.3, TONE_WIDTH);
            assert!((below - above).abs() < 1e-3, "{edge}: {below} {above}");
        }
        // A slope of 1 changes nothing, wherever the knee.
        for v in [0.0, 0.5, 0.58, 0.7, 1.0] {
            assert_eq!(tone(v, 0.58, 1.0, TONE_WIDTH), v);
        }
    }

    #[test]
    fn a_tone_curve_that_takes_the_luma_below_zero_leaves_a_colour_not_nan() {
        // knee 0 and slope 0 take a near-black's luma below 0 within the
        // knee's width, so the tone ratio is negative, and a fractional
        // power of it is NaN, which `shade` would have made white.
        let m = Material {
            tone_knee: 0.0,
            tone_slope: 0.0,
            tone_chroma: 0.5,
            ..Material::default()
        };
        let c = colour(&m, [3.0 / 255.0; 3]);
        assert!(c.iter().all(|v| v.is_finite() && *v <= 0.0), "{c:?}");
    }

    #[test]
    fn apples_dark_small_glass_comes_out_of_the_tone_curve() {
        // docs/research/liquid-glass.md §10.6: beneath 0, 128 and 190,
        // Apple's dark small glass reads 33, 122 and 137.
        let m = Material {
            brightness: 0.14,
            tone_knee: 0.58,
            tone_slope: 0.3,
            fill: Rgba::from_straight(28.0 / 255.0, 28.0 / 255.0, 30.0 / 255.0, 0.24),
            ..Material::default()
        };
        for (beneath, apple) in [(0.0f32, 33.0f32), (128.0, 122.0), (190.0, 137.0)] {
            let c = colour(&m, [beneath / 255.0; 3])[1];
            let out = (c * (1.0 - m.fill.a) + m.fill.g) * 255.0;
            assert!((out - apple).abs() < 1.5, "{beneath}: {out}");
        }
    }

    #[test]
    fn dark_glass_keeps_a_colours_hue_and_chroma() {
        // tools/liquid-glass-reference's colors scene, dark: Apple's large
        // glass reads (105, 106, 211) over the bar #6666cc and (148, 150,
        // 66) over #cccc66. A curve on each channel pulled the blue down
        // to (100, 100, 135); on the luma it keeps the blue's chroma, and
        // saturation 1.4 puts the yellow's blue channel where Apple's is.
        // The blue goes past white before the fill and is kept: a clamp
        // there read 187.5 (Mac round 6).
        let m = Material {
            saturation: 1.4,
            brightness: 0.14,
            tone_knee: 0.58,
            tone_slope: 0.3,
            fill: Rgba::from_straight(28.0 / 255.0, 28.0 / 255.0, 30.0 / 255.0, 0.30),
            ..Material::default()
        };
        let through = |c: [f32; 3]| -> [f32; 3] {
            let c = colour(&m, c.map(|v| v / 255.0));
            let f = [m.fill.r, m.fill.g, m.fill.b];
            std::array::from_fn(|i| (c[i] * (1.0 - m.fill.a) + f[i]) * 255.0)
        };
        for (bar, want) in [
            ([102.0, 102.0, 204.0], [98.4, 98.4, 195.7]),
            ([204.0, 204.0, 102.0], [137.4, 137.4, 62.6]),
        ] {
            let got = through(bar);
            for i in 0..3 {
                assert!((got[i] - want[i]).abs() < 1.5, "{bar:?}: {got:?}");
            }
        }
        // The blue stays blue: its chroma is most of the bar's own.
        let blue = through([102.0, 102.0, 204.0]);
        assert!(blue[2] - blue[0] > 80.0, "{blue:?}");
    }

    /// A 60 × 40 picture, `white` where it holds, black elsewhere.
    fn picture(white: impl Fn(usize) -> bool) -> Vec<u8> {
        let mut px = Vec::with_capacity(60 * 40 * 4);
        for _y in 0..40 {
            for x in 0..60 {
                let v = if white(x) { 0xff } else { 0 };
                px.extend([v, v, v, 0xff]);
            }
        }
        px
    }

    /// `m` drawn as a square from x 10 to 50 over `pixels` (60 × 40, at
    /// 1x), the red of its row 20.
    fn row_through(m: Material, pixels: &[u8]) -> Vec<u8> {
        let op = BackdropOp::single(
            BackdropShape::rounded(Rect::new(10.0, 0.0, 50.0, 40.0), 0.0),
            m,
        );
        let beneath = Captured {
            pixels,
            width: 60,
            height: 40,
            x: 0,
            y: 0,
        };
        let place = Placement {
            to_device: Affine::IDENTITY,
            captured: Rect::new(0.0, 0.0, 60.0, 40.0),
            opacity: 1.0,
        };
        let out = glass_cpu(&op, &place, &beneath, (0, 0, 60, 40));
        (0..60).map(|x| out[(20 * 60 + x) * 4]).collect()
    }

    #[test]
    fn a_negative_lens_reads_inward_and_magnifies() {
        // Black under the first 6 pixels of the shape, white past them.
        let pixels = picture(|x| x >= 16);
        let lens = |lensing| Material {
            lensing,
            edge: 8.0,
            ..Material::default()
        };
        // Without a lens the edge pixel shows the black beneath it.
        assert_eq!(row_through(lens(0.0), &pixels)[10], 0);
        // Reading inward, it shows the white 7 pixels in: what lies
        // under the rim is spread over a wider band.
        let inward = row_through(lens(-8.0), &pixels);
        assert!(inward[10] > 240, "{}", inward[10]);
        // Past the band the lens leaves it as it is.
        assert_eq!(inward[19], 0xff);
        assert_eq!(inward[25], 0xff);
        // Reading outward, it shows the black outside the shape.
        assert_eq!(row_through(lens(8.0), &pixels)[10], 0);
    }

    #[test]
    fn a_steep_fall_off_folds_the_picture_at_the_rim() {
        // A white stripe 10 to 12 pixels inside the shape's left edge.
        let pixels = picture(|x| (20..22).contains(&x));
        let lens = |lens_falloff| Material {
            lensing: -20.0,
            edge: 20.0,
            lens_falloff,
            ..Material::default()
        };
        // 5.5 in, a fall-off of 2 reads 5.5 + 20 × 0.725² = 16.0 in,
        // past the stripe.
        assert_eq!(row_through(lens(2.0), &pixels)[15], 0);
        // One of 4 keeps the bend at the outline: 5.5 + 20 × 0.725⁴ =
        // 11.0, the stripe, which also shows where it lies.
        let folded = row_through(lens(4.0), &pixels);
        assert!(folded[15] > 240, "{folded:?}");
        assert!(folded[0] < 15 && folded[10] < 15, "{folded:?}");
    }

    #[test]
    fn a_lens_profile_passes_through_its_knots_and_scales_the_bend() {
        let p = LensProfile::new(&[1.0, 0.5, 2.0]);
        for (u, want) in [(0.0, 1.0), (0.5, 0.5), (1.0, 2.0)] {
            assert!((p.at(u) - want).abs() < 1e-6, "{u}: {}", p.at(u));
        }
        assert_eq!(LensProfile::new(&[3.0]).at(0.3), 1.0);
        assert_eq!(LensProfile::default().at(0.3), 1.0);
        // A white stripe 10 to 12 pixels inside the shape's left edge;
        // 5.5 in, a fall-off of 2 reads 16.0 in, past it. A profile of
        // a half there reads 5.5 + 10.5 / 2 = 10.75 in, the stripe.
        let pixels = picture(|x| (20..22).contains(&x));
        let lens = |lens_profile| Material {
            lensing: -20.0,
            edge: 20.0,
            lens_profile,
            ..Material::default()
        };
        assert_eq!(row_through(lens(LensProfile::default()), &pixels)[15], 0);
        let halved = row_through(lens(LensProfile::new(&[0.5, 0.5])), &pixels);
        assert!(halved[15] > 240, "{halved:?}");
    }

    #[test]
    fn a_frost_with_a_tail_carries_a_step_further() {
        // White left of x 30, the shape all of x 10 to 50.
        let pixels = picture(|x| x < 30);
        let frost = |blur_tail| Material {
            blur: 3.0,
            blur_tail,
            lensing: 0.0,
            spill: 0.0,
            rim: 0.0,
            ..Material::default()
        };
        let one = row_through(frost(0.0), &pixels);
        let tailed = row_through(frost(0.3), &pixels);
        // Ten pixels past the step one gaussian of 3 has let go; its 2.5
        // times wider tail still carries some white there, and as much
        // less of it just before the step.
        assert!(tailed[40] > one[40] + 5, "{one:?} {tailed:?}");
        assert!(tailed[27] < one[27], "{one:?} {tailed:?}");
    }

    #[test]
    fn the_lens_bends_along_the_outline_rounded_by_its_band() {
        let op = BackdropOp::single(
            BackdropShape::rounded(Rect::new(0.0, 0.0, 100.0, 100.0), 0.0),
            Material::default(),
        );
        let field = op.field();
        let p = Point::new(10.5, 20.5);
        // Nearer the left side: the outline's own normal is straight out.
        let n = field.normal(p);
        assert!((n.x + 1.0).abs() < 1e-9 && n.y.abs() < 1e-9, "{n:?}");
        assert_eq!(field.normal_rounded(p, 0.0), n);
        // Rounded by 40, from the corner's centre (40, 40).
        let r = field.normal_rounded(p, 40.0);
        assert!(
            (r.x + 0.834).abs() < 0.002 && (r.y + 0.551).abs() < 0.002,
            "{r:?}"
        );
        // Mid-way down the side the corner does not reach.
        let m = field.normal_rounded(Point::new(10.5, 50.5), 40.0);
        assert!((m.x + 1.0).abs() < 1e-9 && m.y.abs() < 1e-9, "{m:?}");
    }

    #[test]
    fn light_from_beyond_the_edge_spills_in() {
        // White up to 2 pixels inside the shape's left edge, black past.
        let pixels = picture(|x| x < 12);
        let spill = |spill, spill_width| Material {
            spill,
            spill_width,
            ..Material::default()
        };
        // Without a spill, black 10 pixels in.
        assert_eq!(row_through(spill(0.0, 0.0), &pixels)[20], 0);
        let row = row_through(spill(0.5, 21.0), &pixels);
        // 10.5 in, of 21: a quarter of the half the edge gives.
        assert!((i32::from(row[20]) - 32).abs() <= 1, "{}", row[20]);
        // It fades as it goes in, and is gone at its width.
        assert!(row[15] > row[20] && row[20] > row[25], "{row:?}");
        assert_eq!(row[31], 0);
    }

    #[test]
    fn the_spill_brings_the_edges_light_not_its_hue() {
        // Red up to 2 pixels inside the shape's left edge, grey past.
        let mut pixels = Vec::with_capacity(60 * 40 * 4);
        for _y in 0..40 {
            for x in 0..60 {
                pixels.extend(if x < 12 {
                    [0xff, 0, 0, 0xff]
                } else {
                    [0x80, 0x80, 0x80, 0xff]
                });
            }
        }
        let op = BackdropOp::single(
            BackdropShape::rounded(Rect::new(10.0, 0.0, 50.0, 40.0), 0.0),
            Material {
                spill: 0.5,
                spill_width: 21.0,
                ..Material::default()
            },
        );
        let beneath = Captured {
            pixels: &pixels,
            width: 60,
            height: 40,
            x: 0,
            y: 0,
        };
        let place = Placement {
            to_device: Affine::IDENTITY,
            captured: Rect::new(0.0, 0.0, 60.0, 40.0),
            opacity: 1.0,
        };
        let out = glass_cpu(&op, &place, &beneath, (0, 0, 60, 40));
        let at = |x: usize| &out[(20 * 60 + x) * 4..][..3];
        // 10 in, the red edge's luma (76) pulls the grey down evenly.
        let [r, g, b] = [at(20)[0], at(20)[1], at(20)[2]];
        assert!(r < 0x80 && r == g && g == b, "{:?}", at(20));
    }

    #[test]
    fn the_spike_lights_the_outline_pixel_and_a_little_of_the_next() {
        // At 2x, device pixel centres 0.5 and 1.5 in.
        let w = RIM_SPIKE_WIDTH * 2.0;
        assert!((spike_cover(0.5, w) - 1.0).abs() < 1e-6);
        assert!((spike_cover(1.5, w) - 0.28).abs() < 1e-4);
        assert_eq!(spike_cover(2.5, w), 0.0);
        // At 1x, the edge pixel alone, by the same share as 2x's two
        // averaged.
        assert!((spike_cover(0.5, RIM_SPIKE_WIDTH) - 0.64).abs() < 1e-6);
        assert_eq!(spike_cover(1.5, RIM_SPIKE_WIDTH), 0.0);
    }

    #[test]
    fn the_rim_line_fades_within_a_few_widths() {
        assert!((rim_profile(0.0) - 1.0).abs() < 1e-6);
        assert!(rim_profile(-0.5) == rim_profile(0.0));
        // At 1x pixel centres: 47, 10, 6 and 4 levels of a rim of 0.25.
        let levels = |t: f32| 0.25 * rim_profile(t) * 255.0;
        assert!((levels(0.5) - 47.5).abs() < 1.0);
        assert!((levels(1.5) - 9.6).abs() < 1.0);
        assert!((levels(2.5) - 6.4).abs() < 1.0);
        assert!((levels(3.5) - 3.9).abs() < 1.0);
        assert_eq!(rim_profile(RIM_REACH), 0.0);
    }

    #[test]
    fn the_rim_lights_the_edges_that_face_the_light_and_not_the_sides() {
        let op = BackdropOp::single(
            BackdropShape::rounded(Rect::new(0.0, 0.0, 40.0, 40.0), 0.0),
            Material {
                rim: 0.25,
                rim_width: 1.0,
                light_angle: -90.0,
                rim_opposite: 1.0,
                ..Material::default()
            },
        );
        let pixels: Vec<u8> = [0u8, 0, 0, 0xff].repeat(40 * 40);
        let beneath = Captured {
            pixels: &pixels,
            width: 40,
            height: 40,
            x: 0,
            y: 0,
        };
        let place = Placement {
            to_device: Affine::IDENTITY,
            captured: Rect::new(0.0, 0.0, 40.0, 40.0),
            opacity: 1.0,
        };
        let out = glass_cpu(&op, &place, &beneath, (0, 0, 40, 40));
        let red = |x: usize, y: usize| out[(y * 40 + x) * 4];
        assert!(
            (i32::from(red(20, 0)) - 48).abs() <= 1,
            "top {}",
            red(20, 0)
        );
        assert_eq!(red(20, 0), red(20, 39), "top and bottom alike");
        assert!(red(20, 1) < 12, "a pixel in {}", red(20, 1));
        assert!(red(0, 20) <= 1, "the side {}", red(0, 20));
        assert_eq!(red(20, 20), 0, "the middle");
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

    /// A luma weighing green more turns a vivid green darker and a vivid
    /// magenta lighter as they grow more vivid, and leaves a grey as it is.
    #[test]
    fn the_saturation_luma_moves_green_and_magenta_apart_and_keeps_grey() {
        let at = |w: [f32; 3], c| {
            colour(
                &Material {
                    saturation: 1.5,
                    saturation_luma: SaturationLuma::new(w),
                    ..Material::default()
                },
                c,
            )
        };
        let rec709 = [0.2126, 0.7152, 0.0722];
        let (green, magenta, grey) = ([0.4, 0.8, 0.4], [0.8, 0.4, 0.8], [0.5; 3]);
        // Green's red: 0.4 + (0.4 - luma) * 0.5 drops by half the lumas' gap.
        let drop = at(SaturationLuma::REC_601.weights(), green)[0] - at(rec709, green)[0];
        assert!((drop - 0.5 * (0.6858 - 0.6348)).abs() < 1e-3, "{drop}");
        assert!(at(rec709, magenta)[1] > at(SaturationLuma::REC_601.weights(), magenta)[1]);
        assert_eq!(
            at(rec709, grey),
            at(SaturationLuma::REC_601.weights(), grey)
        );
    }

    #[test]
    fn saturation_luma_weights_sum_to_one_or_fall_back_to_rec_601() {
        assert_eq!(
            SaturationLuma::new([2.0, 6.0, 2.0]).weights(),
            [0.2, 0.6, 0.2]
        );
        for bad in [[0.0; 3], [-0.1, 0.6, 0.5], [f32::NAN, 0.5, 0.5]] {
            assert_eq!(SaturationLuma::new(bad), SaturationLuma::REC_601);
        }
    }

    /// Stripes 8 pixels wide, a period of 16, frosted by a sigma of 9
    /// (shrunk by 3 to blur): flat, as a blur that wide leaves them.
    #[test]
    fn a_shrunk_frost_leaves_no_beat_of_the_stripes_beneath() {
        let (w, h) = (96u32, 8u32);
        let pixels: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                if (i % w) % 16 < 8 {
                    [255u8; 4]
                } else {
                    [0, 0, 0, 255]
                }
            })
            .collect();
        let c = Captured {
            pixels: &pixels,
            width: w,
            height: h,
            x: 0,
            y: 0,
        };
        let b = Blurred::new(&c, 9.0, (0.0, BLUR_TAIL_SCALE), false, 0.0);
        let row: Vec<f32> = (30..66)
            .map(|x| b.at(Point::new(f64::from(x) + 0.5, 4.5))[0])
            .collect();
        let (lo, hi) = row
            .iter()
            .fold((1.0f32, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        assert!(
            hi - lo < 0.5 / 255.0,
            "the frost ripples by {} levels",
            (hi - lo) * 255.0
        );
    }

    #[test]
    fn the_glass_shader_rounds_the_lens_as_the_reference_does() {
        assert!(GLASS_WGSL.contains(&format!("const LENS_ROUNDING: f32 = {LENS_ROUNDING};")));
    }

    #[test]
    fn a_faded_or_tinted_picture_hides_only_as_much_as_it_is_drawn() {
        let image = crate::image::ImageHandle::from_premultiplied(1, 1, vec![0, 0, 0, 255])
            .expect("a pixel");
        let picture = |opacity, tint| DrawOp::Image {
            image: image.clone(),
            src: Rect::new(0.0, 0.0, 1.0, 1.0),
            dst: Rect::new(0.0, 0.0, 10.0, 10.0),
            tint,
            mirror: [false; 2],
            smooth: true,
            opacity,
            tile: None,
        };
        let black = |_: &crate::image::ImageHandle| Some(Rgba::from_premul(0.0, 0.0, 0.0, 1.0));
        let white = [1.0; 4];
        let at = Point::new(5.0, 5.0);
        let faded = lay(white, &picture(0.1, None), at, 1.0, &mut { black });
        assert!((faded[0] - 0.9).abs() < 1e-4, "{faded:?}");
        // A tint with half its alpha hides half as much.
        let tint = Some(Rgba::from_premul(0.5, 0.5, 0.5, 0.5));
        let tinted = lay(white, &picture(1.0, tint), at, 1.0, &mut { black });
        assert!((tinted[0] - 0.5).abs() < 1e-4, "{tinted:?}");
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
        // params4 follows params3: the rim's width in device pixels, its
        // opposite side, the tone's knee and slope.
        assert_eq!(u.0[32..36], [2.0, 0.35, 1.0, 1.0]);
        // params5 follows it: the spill and its width in device pixels,
        // the clarity and the tone's width; params6 the rim's spike and
        // its width in device pixels, a device pixel and 0.28 of the next
        // at 2x, then the sharp picture's tap spread, half a device pixel
        // at 2x, and the lens's fall-off.
        assert_eq!(u.0[36..40], [0.0, 0.0, 0.0, TONE_WIDTH]);
        assert_eq!(u.0[40..42], [0.0, RIM_SPIKE_WIDTH * 2.0]);
        assert!((u.0[42] - 0.5).abs() < 1e-6, "{}", u.0[42]);
        assert_eq!(u.0[43], LENS_FALLOFF);
        // params7: the chroma takes all of the tone curve's scale.
        assert_eq!(u.0[44..48], [1.0, 0.0, 0.0, 0.0]);
        let op = BackdropOp::single(
            BackdropShape::rounded(Rect::new(0.0, 0.0, 10.0, 10.0), 2.0),
            Material {
                lensing: -3.0,
                spill: 0.5,
                spill_width: 3.0,
                ..Material::default()
            },
        );
        let u = glass_uniforms(
            &op,
            &Placement {
                to_device: Affine::scale(2.0),
                captured: Rect::new(0.0, 0.0, 40.0, 40.0),
                opacity: 1.0,
            },
        );
        // A lens that reads inward keeps its sign.
        assert_eq!(u.0[24], -6.0);
        assert_eq!(u.0[36..38], [0.5, 6.0]);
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

#[cfg(test)]
mod tally_tests {
    use super::*;
    use crate::display_list::DisplayListBuilder;
    use crate::tree::RenderTree;

    fn list(fill: Rgba) -> Arc<crate::DisplayList> {
        let mut b = DisplayListBuilder::new();
        b.fill_rect(Rect::new(0.0, 0.0, 20.0, 20.0), fill);
        b.finish_arc()
    }

    fn glass(blur: f32) -> Arc<crate::DisplayList> {
        let shape = BackdropShape::rounded(Rect::new(0.0, 0.0, 60.0, 60.0), 10.0);
        let op = BackdropOp::single(
            shape,
            Material {
                blur,
                blur_tail: 0.0,
                ..Material::default()
            },
        );
        let mut b = DisplayListBuilder::new();
        b.backdrop(Rect::new(0.0, 0.0, 60.0, 60.0), Arc::new(op));
        b.finish_arc()
    }

    /// The glass's picture is taken and blurred once; a picture in which
    /// only something away from it changed costs it no blur pass, and one
    /// that changes what lies beneath it blurs it again (#1290).
    #[test]
    fn a_kept_picture_costs_no_blur_until_what_lies_beneath_changes() {
        let mut tree = RenderTree::new();
        let root = tree.root();
        let under = tree.add_child(root);
        tree.set_size(under, kurbo_size(200.0, 200.0));
        tree.set_content(under, Some(list(Rgba::BLACK)));
        let corner = tree.add_child(root);
        tree.set_pos(corner, 180.0, 180.0);
        tree.set_content(corner, Some(list(Rgba::WHITE)));
        let pane = tree.add_child(root);
        tree.set_pos(pane, 20.0, 20.0);
        tree.set_content(pane, Some(glass(10.0)));
        let viewport = Rect::new(0.0, 0.0, 200.0, 200.0);
        let mut tally = BackdropTally::default();

        let first = tally.frame(&tree.compose(viewport, 1), 1.0);
        let plan = frost_plans(&glass_material(10.0), 1.0).0;
        assert!(plan.levels > 0);
        assert_eq!(
            first,
            BackdropFrame {
                shown: 1,
                redrawn: 1,
                blur_passes: blur_passes(plan),
            }
        );

        tree.set_content(corner, Some(list(Rgba::from_straight(1.0, 0.0, 0.0, 1.0))));
        let away = tally.frame(&tree.compose(viewport, 2), 1.0);
        assert_eq!(
            away,
            BackdropFrame {
                shown: 1,
                redrawn: 0,
                blur_passes: 0,
            }
        );

        tree.set_content(under, Some(list(Rgba::WHITE)));
        let beneath = tally.frame(&tree.compose(viewport, 3), 1.0);
        assert_eq!(beneath.redrawn, 1);
        assert_eq!(beneath.blur_passes, blur_passes(plan));

        // At twice the pixels the blur reaches twice as far.
        let sharp = tally.frame(&tree.compose(viewport, 3), 2.0);
        let at_two = frost_plans(&glass_material(10.0), 2.0).0;
        assert_eq!(sharp.blur_passes, blur_passes(at_two));

        tree.set_content(pane, None);
        assert_eq!(
            tally.frame(&tree.compose(viewport, 4), 2.0),
            BackdropFrame::default()
        );
    }

    fn glass_on(tree: &mut RenderTree, x: f64) -> crate::NodeId {
        let root = tree.root();
        let under = tree.add_child(root);
        tree.set_size(under, kurbo_size(200.0, 200.0));
        tree.set_content(under, Some(list(Rgba::BLACK)));
        let pane = tree.add_child(root);
        tree.set_pos(pane, x, 20.0);
        tree.set_content(pane, Some(glass(10.0)));
        pane
    }

    /// A window made narrower cuts what the glass reads, so the painters
    /// take its picture again; one that leaves what it reads alone keeps it.
    #[test]
    fn a_capture_cut_by_a_smaller_window_is_taken_again() {
        let mut tree = RenderTree::new();
        glass_on(&mut tree, 100.0);
        let mut tally = BackdropTally::default();
        assert_eq!(
            tally
                .frame(&tree.compose(Rect::new(0.0, 0.0, 200.0, 200.0), 1), 1.0)
                .redrawn,
            1
        );
        let wider = tally.frame(&tree.compose(Rect::new(0.0, 0.0, 200.0, 260.0), 2), 1.0);
        assert_eq!(wider.redrawn, 0, "{wider:?}");
        let narrower = tally.frame(&tree.compose(Rect::new(0.0, 0.0, 140.0, 260.0), 3), 1.0);
        assert_eq!(narrower.redrawn, 1, "{narrower:?}");
    }

    /// Glass clipped to nothing paints nothing and reads nothing; once the
    /// clip opens, its first picture is counted.
    #[test]
    fn glass_clipped_to_nothing_costs_nothing() {
        let mut tree = RenderTree::new();
        let pane = glass_on(&mut tree, 20.0);
        let none = Rect::new(0.0, 0.0, 0.0, 60.0);
        tree.set_clip(pane, Some(crate::tree::ClipSpec::rect(none)));
        let viewport = Rect::new(0.0, 0.0, 200.0, 200.0);
        let mut tally = BackdropTally::default();
        assert_eq!(
            tally.frame(&tree.compose(viewport, 1), 1.0),
            BackdropFrame::default()
        );
        tree.set_clip(
            pane,
            Some(crate::tree::ClipSpec::rect(Rect::new(0.0, 0.0, 60.0, 60.0))),
        );
        let open = tally.frame(&tree.compose(viewport, 2), 1.0);
        assert_eq!((open.shown, open.redrawn), (1, 1), "{open:?}");
    }

    /// A clip that rounds to no device pixel paints nothing, so it reads
    /// nothing: once it opens, the glass's first picture is counted.
    #[test]
    fn glass_clipped_under_a_device_pixel_costs_nothing() {
        let mut tree = RenderTree::new();
        let pane = glass_on(&mut tree, 20.0);
        let thin = Rect::new(0.1, 0.0, 0.3, 60.0);
        tree.set_clip(pane, Some(crate::tree::ClipSpec::rect(thin)));
        let viewport = Rect::new(0.0, 0.0, 200.0, 200.0);
        let mut tally = BackdropTally::default();
        assert_eq!(
            tally.frame(&tree.compose(viewport, 1), 1.0),
            BackdropFrame::default()
        );
        tree.set_clip(
            pane,
            Some(crate::tree::ClipSpec::rect(Rect::new(0.0, 0.0, 60.0, 60.0))),
        );
        let open = tally.frame(&tree.compose(viewport, 2), 1.0);
        assert_eq!((open.shown, open.redrawn), (1, 1), "{open:?}");
    }

    /// Glass wider than the window captures the whole window wherever the
    /// window looks, but a moved viewport moves the picture on the target,
    /// so it is taken again; an unmoved one keeps it.
    #[test]
    fn a_moved_viewport_takes_the_picture_again() {
        let mut tree = RenderTree::new();
        glass_on(&mut tree, 0.0);
        let mut tally = BackdropTally::default();
        let here = Rect::new(0.0, 20.0, 40.0, 60.0);
        assert_eq!(tally.frame(&tree.compose(here, 1), 1.0).redrawn, 1);
        let still = tally.frame(&tree.compose(here, 2), 1.0);
        assert_eq!(still.redrawn, 0, "{still:?}");
        let moved = tally.frame(&tree.compose(Rect::new(10.0, 20.0, 50.0, 60.0), 3), 1.0);
        assert_eq!((moved.shown, moved.redrawn), (1, 1), "{moved:?}");
    }

    /// The painters keep one picture a node, so two different glasses on
    /// one node each take theirs again every picture.
    #[test]
    fn two_glasses_on_one_node_share_its_one_kept_picture() {
        let mut tree = RenderTree::new();
        let pane = glass_on(&mut tree, 20.0);
        let mut b = DisplayListBuilder::new();
        for blur in [10.0, 20.0] {
            let shape = BackdropShape::rounded(Rect::new(0.0, 0.0, 60.0, 60.0), 10.0);
            let op = BackdropOp::single(shape, glass_material(blur));
            b.backdrop(Rect::new(0.0, 0.0, 60.0, 60.0), Arc::new(op));
        }
        tree.set_content(pane, Some(b.finish_arc()));
        let viewport = Rect::new(0.0, 0.0, 200.0, 200.0);
        let mut tally = BackdropTally::default();
        let first = tally.frame(&tree.compose(viewport, 1), 1.0);
        assert_eq!((first.shown, first.redrawn), (2, 2));
        let again = tally.frame(&tree.compose(viewport, 2), 1.0);
        assert_eq!((again.shown, again.redrawn), (2, 2), "{again:?}");
    }

    #[test]
    fn a_tail_adds_the_passes_of_its_wider_gaussian() {
        let m = Material {
            blur: 10.0,
            blur_tail: 0.5,
            blur_tail_scale: 2.5,
            ..Material::default()
        };
        let (plan, tail) = frost_plans(&m, 1.0);
        let tail = tail.expect("a tail");
        assert!(tail.levels > plan.levels);
        let none = Material {
            blur_tail: 0.0,
            ..m
        };
        assert_eq!(frost_plans(&none, 1.0).1, None);
    }

    fn glass_material(blur: f32) -> Material {
        Material {
            blur,
            blur_tail: 0.0,
            ..Material::default()
        }
    }

    fn kurbo_size(w: f64, h: f64) -> vello_cpu::kurbo::Size {
        vello_cpu::kurbo::Size::new(w, h)
    }
}
