//! `BackdropEffect` and `BackdropGroup`: an item that draws what lies
//! beneath it as a material (Liquid Glass, Acrylic, a frosted panel), and
//! the container whose effects flow together (ARCHITECTURE.md §7.1.1).
//!
//! Sources: docs/research/liquid-glass.md (the spec this follows, itself
//! built from Apple's Human Interface Guidelines "Materials", the SwiftUI
//! documentation of `glassEffect(_:in:)` and `GlassEffectContainer`, and the
//! WWDC25 sessions 219 and 323); features/items/backdrop-effect.feature
//! (the QML API); crates/ljos_render/src/backdrop.rs (the primitive). No
//! implementation of Liquid Glass was read or copied.
//!
//! An effect paints one [`DrawOp::Backdrop`]; the renderer captures what
//! the items before it painted, so the effect costs nothing while nothing
//! beneath it, its geometry or its settings change (rule 6). A group
//! paints one op for all its effects of the same material, in its own
//! place in the paint order; those effects then paint nothing themselves.
//!
//! `contentLuminance` and `contentIsDark` are measured after compose
//! ([`measure`]), from the display lists beneath, never from pixels: only
//! when the fingerprint of what lies beneath changes, and written only
//! when the answer does, so a still window does no work.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use ljos_engine::{
    Color, Engine, LjosObject, LjosType, MetaRef, ObjectId, Point, Value, WriteKind, ljos_impl,
};
use ljos_render::kurbo::{self, Affine, Rect, Vec2};
use ljos_render::{
    BackdropOp, BackdropShadow, BackdropShape, DisplayListBuilder, DrawOp, FrameSnapshot,
    MAX_SHAPES, Material, NodeId, Rgba, Tier, beneath_fingerprint, is_dark, lightness_beneath,
    resident_mean,
};
use ljos_text::TextEngine;
use rustc_hash::FxHashMap;

use crate::enums::{EnumTable, keys};
use crate::item::{Item, is_a, local_transform, num};
use crate::paint_item::{ItemPaint, register_paint_item};
use crate::rectangle::to_rgba;

/// `BackdropEffect.quality`.
pub mod quality {
    /// Opaque while the system asks for reduced transparency, else Full.
    pub const AUTO: i32 = 0;
    pub const FULL: i32 = 1;
    pub const BLUR_ONLY: i32 = 2;
    pub const OPAQUE: i32 = 3;
}

fn backdrop_enums() -> EnumTable {
    use quality as q;
    vec![(
        "Quality",
        keys(&[
            ("Auto", q::AUTO),
            ("Full", q::FULL),
            ("BlurOnly", q::BLUR_ONLY),
            ("Opaque", q::OPAQUE),
        ]),
    )]
}

/// Draws, in its rounded shape, what the items painted before it show
/// there, as a material; its children draw on top of it.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Effects",
    name = "BackdropEffect",
    extends = Item,
    enums = backdrop_enums
)]
pub struct BackdropEffect {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify)]
    pub radius: f64,
    /// -1 is `radius`, as a corner of a `Rectangle` follows it. A number
    /// rather than a binding made on read: an effect is drawn once per
    /// change, and there are few of them.
    #[ljos(notify)]
    pub top_left_radius: f64,
    #[ljos(notify)]
    pub top_right_radius: f64,
    #[ljos(notify)]
    pub bottom_left_radius: f64,
    #[ljos(notify)]
    pub bottom_right_radius: f64,
    /// The gaussian's standard deviation, in logical pixels.
    #[ljos(notify)]
    pub blur: f64,
    /// 0..1: how much of the frost is a second, wider gaussian, for a
    /// kernel with longer tails than one gaussian's.
    #[ljos(notify)]
    pub blur_tail: f64,
    /// The wider gaussian's deviation as a multiple of `blur`.
    #[ljos(notify)]
    pub blur_tail_scale: f64,
    #[ljos(notify)]
    pub saturation: f64,
    /// The weights of red, green and blue in the luma `saturation` turns
    /// each colour about, scaled to sum to 1. Empty (or anything but three
    /// non-negative numbers) is Rec. 601's, [0.299, 0.587, 0.114].
    #[ljos(notify)]
    pub saturation_luma: Vec<Value>,
    #[ljos(notify)]
    pub brightness: f64,
    #[ljos(notify)]
    pub tint: Color,
    #[ljos(notify)]
    pub fill: Color,
    /// How far the lens moves what the rim reads, in logical pixels:
    /// positive reads outward, negative inward, which magnifies.
    #[ljos(notify)]
    pub lensing: f64,
    /// How wide the band at the rim is that the lens bends.
    #[ljos(notify)]
    pub edge: f64,
    /// How fast the lens fades across `edge`: it moves what it reads by
    /// `lensing` times (1 - depth / edge) to this power. 2 bends the whole
    /// band; a steeper one keeps the bend at the outline, where the
    /// picture folds back on itself as `.clear` glass's does.
    #[ljos(notify)]
    pub lens_falloff: f64,
    /// A fitted correction to the fall-off: factors on the bend at even
    /// steps across `edge`, from the outline in, joined smoothly (up to
    /// eight). Empty, the bend is the power alone.
    #[ljos(notify)]
    pub lens_profile: Vec<Value>,
    #[ljos(notify)]
    pub dispersion: f64,
    /// 0..1: the light the rim line adds where it is brightest.
    #[ljos(notify)]
    pub rim: f64,
    /// How wide the rim line is, in logical pixels, whatever `edge` is.
    #[ljos(notify)]
    pub rim_width: f64,
    /// Degrees, clockwise from the right with y pointing down.
    #[ljos(notify)]
    pub light_angle: f64,
    /// 0..1: how brightly the rim is lit on the side facing away from the
    /// light; 1 lights both alike.
    #[ljos(notify)]
    pub rim_opposite: f64,
    /// 0..1: where the luma starts to be compressed after the
    /// brightness, to keep highlights down; the channels follow it.
    #[ljos(notify)]
    pub tone_knee: f64,
    /// 0..1: how much of a change above the knee shows; 1 keeps it all.
    #[ljos(notify)]
    pub tone_slope: f64,
    /// 0..1: how much of what lies at the edge shows inside it, at the
    /// edge: light from beyond the rim lighting a band within.
    #[ljos(notify)]
    pub spill: f64,
    /// How far in the spill reaches, in logical pixels.
    #[ljos(notify)]
    pub spill_width: f64,
    /// How wide the tone curve's knee is, on the luma.
    #[ljos(notify)]
    pub tone_width: f64,
    /// 0..1: how much of the tone curve's scale the chroma takes; 1
    /// scales the channels as the luma, less keeps a bright colour vivid.
    #[ljos(notify)]
    pub tone_chroma: f64,
    /// 0..1: how much of the sharp picture beneath shows, mixed with the
    /// blurred one; 1 shows it sharp.
    #[ljos(notify)]
    pub clarity: f64,
    /// Laid over `fill` where what lies beneath is busy, as much as the
    /// sharp picture differs from the blurred one, times `clarity`.
    #[ljos(notify)]
    pub contrast_fill: Color,
    /// The light the outline's outermost line adds, as a share of the
    /// blurred colour just beyond it, on every edge.
    #[ljos(notify)]
    pub rim_spike: f64,
    /// How wide the spike is, in logical pixels.
    #[ljos(notify)]
    pub rim_spike_width: f64,
    #[ljos(notify)]
    pub highlight: f64,
    #[ljos(notify)]
    pub highlight_at: Point,
    #[ljos(notify)]
    pub noise: f64,
    #[ljos(notify)]
    pub border_width: f64,
    #[ljos(notify)]
    pub border_color: Color,
    #[ljos(notify)]
    pub shadow_color: Color,
    #[ljos(notify)]
    pub shadow_blur: f64,
    #[ljos(notify)]
    pub shadow_offset_x: f64,
    #[ljos(notify)]
    pub shadow_offset_y: f64,
    /// How dark the shadow is beside its offset, as a share of along it:
    /// 1 all round; less keeps it beyond the side the offset points to,
    /// this share at the two beside, and its square on the far side.
    #[ljos(notify)]
    pub shadow_sides: f64,
    /// What it is filled with when it does not show what lies beneath.
    #[ljos(notify)]
    pub fallback_color: Color,
    /// [`quality`].
    #[ljos(notify, enumeration = "Quality")]
    pub quality: i32,
    /// CIE L* / 100 of what lies beneath: 0 black, 1 white.
    #[ljos(notify, readonly)]
    pub content_luminance: f64,
    /// Whether what lies beneath is dark, with hysteresis around the middle
    /// so text on glass does not flicker while it scrolls over mid greys.
    #[ljos(notify, readonly)]
    pub content_is_dark: bool,
}

impl Default for BackdropEffect {
    fn default() -> Self {
        Self {
            item: Item::default(),
            radius: 0.0,
            top_left_radius: -1.0,
            top_right_radius: -1.0,
            bottom_left_radius: -1.0,
            bottom_right_radius: -1.0,
            blur: 0.0,
            blur_tail: 0.0,
            blur_tail_scale: f64::from(ljos_render::BLUR_TAIL_SCALE),
            saturation: 1.0,
            saturation_luma: Vec::new(),
            brightness: 0.0,
            tint: Color::TRANSPARENT,
            fill: Color::TRANSPARENT,
            lensing: 0.0,
            edge: 0.0,
            lens_falloff: 2.0,
            lens_profile: Vec::new(),
            dispersion: 0.0,
            rim: 0.0,
            rim_width: 1.0,
            light_angle: -45.0,
            rim_opposite: 0.35,
            tone_knee: 1.0,
            tone_slope: 1.0,
            spill: 0.0,
            spill_width: 0.0,
            // ljos_render::TONE_WIDTH, written out: widened from f32 it
            // would read back in QML as 0.20000000298.
            tone_width: 0.2,
            tone_chroma: 1.0,
            clarity: 0.0,
            contrast_fill: Color::TRANSPARENT,
            rim_spike: 0.0,
            // ljos_render::RIM_SPIKE_WIDTH, written out, as tone_width is.
            rim_spike_width: 0.64,
            highlight: 0.0,
            highlight_at: Point::default(),
            noise: 0.0,
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
            shadow_color: Color::TRANSPARENT,
            shadow_blur: 0.0,
            shadow_offset_x: 0.0,
            shadow_offset_y: 0.0,
            shadow_sides: 1.0,
            fallback_color: Color::from_rgba8(0xf2, 0xf2, 0xf2, 0xff),
            quality: quality::AUTO,
            // DECISION: before the first measure it says light, what an
            // empty window is.
            content_luminance: 1.0,
            content_is_dark: false,
        }
    }
}

#[ljos_impl]
impl BackdropEffect {}

/// Makes its descendant `BackdropEffect`s of one material one shape, which
/// leans together where two come nearer than `spacing` and flows into one
/// where they come nearer than half of it, as SwiftUI's
/// `GlassEffectContainer` measures on macOS 27.
///
/// With `union` set, effects nearer each other than half the spacing are
/// instead one shape around them all, its corners the outer ones of the
/// effects at its ends: SwiftUI's `glassEffectUnion`, and the one capsule
/// a toolbar's icon buttons share on macOS 26. Runs further apart still
/// lean together as above.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick.Effects", name = "BackdropGroup", extends = Item)]
pub struct BackdropGroup {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify)]
    pub spacing: f64,
    #[ljos(notify)]
    pub union: bool,
}

#[ljos_impl]
impl BackdropGroup {}

// ---------------------------------------------------------------------------
// Reading an effect. Every read here is tracked: the paint reads that call
// them run again, and the item repaints, when one of them changes.

fn color(e: &Engine, obj: ObjectId, p: ljos_engine::PropIndex) -> Color {
    match e.read(obj, p) {
        Value::Color(c) => c,
        _ => Color::TRANSPARENT,
    }
}

fn point(e: &Engine, obj: ObjectId, p: ljos_engine::PropIndex) -> kurbo::Point {
    match e.read(obj, p) {
        Value::Point(q) => kurbo::Point::new(q.x, q.y),
        Value::IntPoint(q) => kurbo::Point::new(f64::from(q.x), f64::from(q.y)),
        _ => kurbo::Point::ZERO,
    }
}

fn tier(e: &Engine, obj: ObjectId) -> Tier {
    match num(e, obj, BackdropEffect::QUALITY.index) as i32 {
        quality::FULL => Tier::Full,
        quality::BLUR_ONLY => Tier::BlurOnly,
        quality::OPAQUE => Tier::Opaque,
        // Tracked, so an effect left on Auto turns opaque, and back, when
        // the user changes the setting (the OS notifies; nothing polls).
        _ if crate::system_prefs::reduced_transparency(e) => Tier::Opaque,
        _ => Tier::Full,
    }
}

/// `lensProfile`'s knots, as the material takes them.
fn lens_profile(e: &Engine, obj: ObjectId) -> ljos_render::LensProfile {
    let knots: Vec<f32> = match e.plain(&e.read(obj, BackdropEffect::LENS_PROFILE.index)) {
        Value::List(l) => l
            .iter()
            .map(|v| v.to_number() as f32)
            .filter(|v| v.is_finite())
            .collect(),
        _ => Vec::new(),
    };
    ljos_render::LensProfile::new(&knots)
}

/// `saturationLuma`'s weights, as the material takes them.
fn saturation_luma(e: &Engine, obj: ObjectId) -> ljos_render::SaturationLuma {
    match e.plain(&e.read(obj, BackdropEffect::SATURATION_LUMA.index)) {
        Value::List(l) if l.len() == 3 => {
            ljos_render::SaturationLuma::new(std::array::from_fn(|i| l[i].to_number() as f32))
        }
        _ => ljos_render::SaturationLuma::REC_601,
    }
}

/// The effect's material, with its highlight point in its own coordinates.
fn material(e: &Engine, obj: ObjectId) -> Material {
    type B = BackdropEffect;
    let n = |p| num(e, obj, p) as f32;
    let border_width = n(B::BORDER_WIDTH.index);
    let border_color = to_rgba(color(e, obj, B::BORDER_COLOR.index));
    Material {
        blur: n(B::BLUR.index).max(0.0),
        blur_tail: n(B::BLUR_TAIL.index).clamp(0.0, 1.0),
        blur_tail_scale: n(B::BLUR_TAIL_SCALE.index).max(1.0),
        saturation: n(B::SATURATION.index).max(0.0),
        saturation_luma: saturation_luma(e, obj),
        brightness: n(B::BRIGHTNESS.index).clamp(-1.0, 1.0),
        tint: to_rgba(color(e, obj, B::TINT.index)),
        fill: to_rgba(color(e, obj, B::FILL.index)),
        lensing: n(B::LENSING.index),
        edge: n(B::EDGE.index).max(0.0),
        lens_falloff: n(B::LENS_FALLOFF.index).max(0.0),
        lens_profile: lens_profile(e, obj),
        dispersion: n(B::DISPERSION.index).clamp(0.0, 1.0),
        rim: n(B::RIM.index).clamp(0.0, 1.0),
        rim_width: n(B::RIM_WIDTH.index).max(0.0),
        light_angle: n(B::LIGHT_ANGLE.index),
        rim_opposite: n(B::RIM_OPPOSITE.index).clamp(0.0, 1.0),
        tone_knee: n(B::TONE_KNEE.index).clamp(0.0, 1.0),
        tone_slope: n(B::TONE_SLOPE.index).clamp(0.0, 1.0),
        spill: n(B::SPILL.index).clamp(0.0, 1.0),
        spill_width: n(B::SPILL_WIDTH.index).max(0.0),
        tone_width: n(B::TONE_WIDTH.index).max(0.0),
        tone_chroma: n(B::TONE_CHROMA.index).clamp(0.0, 1.0),
        clarity: n(B::CLARITY.index).clamp(0.0, 1.0),
        contrast_fill: to_rgba(color(e, obj, B::CONTRAST_FILL.index)),
        rim_spike: n(B::RIM_SPIKE.index).clamp(0.0, 1.0),
        rim_spike_width: n(B::RIM_SPIKE_WIDTH.index).max(0.0),
        highlight: n(B::HIGHLIGHT.index).clamp(0.0, 1.0),
        highlight_at: point(e, obj, B::HIGHLIGHT_AT.index),
        noise: n(B::NOISE.index).clamp(0.0, 1.0),
        tier: tier(e, obj),
        opaque: to_rgba(color(e, obj, B::FALLBACK_COLOR.index)),
        border: (border_width > 0.0 && border_color.a > 0.0)
            .then_some((border_width, border_color)),
    }
}

/// Whether two effects draw as one: the same material, wherever and
/// however brightly each is touched. A press lights one item of a group,
/// and must not take it out of the group's shape.
fn same_material(a: &Material, b: &Material) -> bool {
    let at = |m: &Material| Material {
        highlight: 0.0,
        highlight_at: kurbo::Point::ZERO,
        ..*m
    };
    at(a) == at(b)
}

fn shadow(e: &Engine, obj: ObjectId) -> Option<BackdropShadow> {
    type B = BackdropEffect;
    let c = to_rgba(color(e, obj, B::SHADOW_COLOR.index));
    (c.a > 0.0).then(|| BackdropShadow {
        offset: Vec2::new(
            num(e, obj, B::SHADOW_OFFSET_X.index),
            num(e, obj, B::SHADOW_OFFSET_Y.index),
        ),
        blur: (num(e, obj, B::SHADOW_BLUR.index) as f32).max(0.0),
        color: c,
        sides: (num(e, obj, B::SHADOW_SIDES.index) as f32).clamp(0.0, 1.0),
    })
}

/// The effect's shape, placed by `at` (its coordinates to the painter's).
/// DECISION: a rotated or scaled effect in a group is drawn as the box
/// around it, corners unscaled; the shaders' shapes are axis-aligned.
fn shape(e: &Engine, obj: ObjectId, at: Affine) -> BackdropShape {
    type B = BackdropEffect;
    let w = num(e, obj, Item::WIDTH.index).max(0.0);
    let h = num(e, obj, Item::HEIGHT.index).max(0.0);
    let radius = num(e, obj, B::RADIUS.index).max(0.0) as f32;
    let corner = |p| {
        let r = num(e, obj, p) as f32;
        if r < 0.0 { radius } else { r }
    };
    BackdropShape {
        rect: at.transform_rect_bbox(Rect::new(0.0, 0.0, w, h)),
        radii: [
            corner(B::TOP_LEFT_RADIUS.index),
            corner(B::TOP_RIGHT_RADIUS.index),
            corner(B::BOTTOM_RIGHT_RADIUS.index),
            corner(B::BOTTOM_LEFT_RADIUS.index),
        ],
    }
}

// ---------------------------------------------------------------------------
// Groups.

/// The nearest `BackdropGroup` the effect is in.
fn group_of(e: &Engine, obj: ObjectId) -> Option<ObjectId> {
    let mut at = e.visual_parent(obj);
    while let Some(p) = at {
        if is_a::<BackdropGroup>(e, p) {
            return Some(p);
        }
        at = e.visual_parent(p);
    }
    None
}

/// The shown effects of a group, in paint order, each with the transform
/// from its coordinates to the group's. A group inside it keeps its own.
fn members(e: &Engine, group: ObjectId) -> Vec<(ObjectId, Affine)> {
    fn walk(e: &Engine, parent: ObjectId, at: Affine, out: &mut Vec<(ObjectId, Affine)>) {
        for child in crate::tree::child_items(e, parent) {
            if !e.read(child, Item::VISIBLE.index).to_boolean() || is_a::<BackdropGroup>(e, child) {
                continue;
            }
            let here = at * local_transform(e, child);
            if is_a::<BackdropEffect>(e, child) {
                out.push((child, here));
            }
            walk(e, child, here, out);
        }
    }
    let mut out = Vec::new();
    walk(e, group, Affine::IDENTITY, &mut out);
    out
}

/// What a group draws: the effects of its first one's material (at most
/// [`MAX_SHAPES`]; more draw alone), and that material.
struct Merged {
    effects: Vec<(ObjectId, Affine)>,
    material: Material,
}

fn merged(e: &Engine, group: ObjectId) -> Option<Merged> {
    let all = members(e, group);
    let (first, _) = *all.first()?;
    let shared = material(e, first);
    let effects = all
        .into_iter()
        .filter(|&(obj, _)| obj == first || same_material(&material(e, obj), &shared))
        .take(MAX_SHAPES)
        .collect();
    Some(Merged {
        effects,
        material: shared,
    })
}

// ---------------------------------------------------------------------------
// Painting.

#[derive(Debug)]
struct Nothing;

impl ItemPaint for Nothing {
    fn paint(&self, _: kurbo::Size, _: &mut TextEngine, _: &mut DisplayListBuilder) {}
}

/// One effect drawn alone. The shape comes from the size painted at, so a
/// resize needs no new read.
#[derive(Debug)]
struct EffectPaint {
    radii: [f32; 4],
    radius: f32,
    material: Material,
    shadow: Option<BackdropShadow>,
}

impl ItemPaint for EffectPaint {
    fn paint(&self, size: kurbo::Size, _: &mut TextEngine, out: &mut DisplayListBuilder) {
        if size.width <= 0.0 || size.height <= 0.0 {
            return;
        }
        let rect = Rect::from_origin_size(kurbo::Point::ZERO, size);
        let radii = self.radii.map(|r| if r < 0.0 { self.radius } else { r });
        let op = BackdropOp {
            shapes: vec![BackdropShape { rect, radii }],
            smooth: 0.0,
            material: self.material,
            shadow: self.shadow,
        };
        out.backdrop(op.bounds(), Arc::new(op));
    }
}

/// A group's effects, drawn as one op in the group's coordinates.
#[derive(Debug)]
struct GroupPaint(Option<Arc<BackdropOp>>);

impl ItemPaint for GroupPaint {
    fn paint(&self, _: kurbo::Size, _: &mut TextEngine, out: &mut DisplayListBuilder) {
        if let Some(op) = &self.0 {
            out.backdrop(op.bounds(), Arc::clone(op));
        }
    }
}

fn read_effect(e: &Engine, obj: ObjectId) -> Rc<dyn ItemPaint> {
    if let Some(g) = group_of(e, obj)
        && merged(e, g).is_some_and(|m| m.effects.iter().any(|&(o, _)| o == obj))
    {
        // The group draws it, and measures for it.
        forget_painter(e, obj);
        return Rc::new(Nothing);
    }
    type B = BackdropEffect;
    let radius = num(e, obj, B::RADIUS.index).max(0.0) as f32;
    let corner = |p| num(e, obj, p) as f32;
    set_painter(e, obj, vec![obj]);
    Rc::new(EffectPaint {
        radii: [
            corner(B::TOP_LEFT_RADIUS.index),
            corner(B::TOP_RIGHT_RADIUS.index),
            corner(B::BOTTOM_RIGHT_RADIUS.index),
            corner(B::BOTTOM_LEFT_RADIUS.index),
        ],
        radius,
        material: material(e, obj),
        shadow: shadow(e, obj),
    })
}

/// How brightly an effect is touched, and where in its own coordinates.
fn touch(e: &Engine, obj: ObjectId) -> (f32, kurbo::Point) {
    type B = BackdropEffect;
    (
        num(e, obj, B::HIGHLIGHT.index).clamp(0.0, 1.0) as f32,
        point(e, obj, B::HIGHLIGHT_AT.index),
    )
}

/// The gap between two boxes: how far apart they are along the axis they
/// are furthest apart on, negative where they overlap.
fn gap(a: Rect, b: Rect) -> f64 {
    (a.x0 - b.x1)
        .max(b.x0 - a.x1)
        .max(a.y0 - b.y1)
        .max(b.y0 - a.y1)
}

/// Shapes nearer each other than `reach`, made one shape around them: the
/// box around them all, each corner rounded as the shape whose own corner
/// is nearest it. Repeated until no two are near, as a box grown by one
/// join can reach a third.
fn unite(mut shapes: Vec<BackdropShape>, reach: f64) -> Vec<BackdropShape> {
    'join: loop {
        for i in 0..shapes.len() {
            for j in i + 1..shapes.len() {
                if gap(shapes[i].rect, shapes[j].rect) < reach {
                    let b = shapes.swap_remove(j);
                    let a = shapes[i];
                    shapes[i] = around(a, b);
                    continue 'join;
                }
            }
        }
        return shapes;
    }
}

fn around(a: BackdropShape, b: BackdropShape) -> BackdropShape {
    let rect = a.rect.union(b.rect);
    let corners = |r: Rect| {
        [
            kurbo::Point::new(r.x0, r.y0),
            kurbo::Point::new(r.x1, r.y0),
            kurbo::Point::new(r.x1, r.y1),
            kurbo::Point::new(r.x0, r.y1),
        ]
    };
    let (ours, ta, tb) = (corners(rect), corners(a.rect), corners(b.rect));
    let radii = std::array::from_fn(|k| {
        if ours[k].distance(ta[k]) <= ours[k].distance(tb[k]) {
            a.radii[k]
        } else {
            b.radii[k]
        }
    });
    BackdropShape { rect, radii }
}

fn read_group(e: &Engine, group: ObjectId) -> Rc<dyn ItemPaint> {
    let Some(m) = merged(e, group) else {
        forget_painter(e, group);
        return Rc::new(GroupPaint(None));
    };
    let (first, _) = m.effects[0];
    let spacing = num(e, group, BackdropGroup::SPACING.index).max(0.0) as f32;
    let mut material = m.material;
    // The touch glow is the brightest effect's, where it says, in the
    // group's place: the item pressed, not the first.
    let lit = m
        .effects
        .iter()
        .map(|&(o, at)| (touch(e, o), at))
        .max_by(|a, b| a.0.0.total_cmp(&b.0.0));
    if let Some(((highlight, here), at)) = lit {
        material.highlight = highlight;
        material.highlight_at = at * here;
    }
    // DECISION: the group's shadow is its first effect's, around the whole
    // merged shape: a shadow per piece would darken the bridges.
    let shadow = shadow(e, first);
    let mut shapes: Vec<BackdropShape> = m.effects.iter().map(|&(o, at)| shape(e, o, at)).collect();
    if e.read(group, BackdropGroup::UNION.index).to_boolean() {
        shapes = unite(shapes, f64::from(spacing) / 2.0);
    }
    let op = BackdropOp {
        shapes,
        // Two shapes a gap `g` apart bridge when `g < smooth / 2`: Apple's
        // GlassEffectContainer, measured on macOS 27, draws two capsules
        // half its spacing apart into the gap until they meet tip to tip.
        smooth: spacing,
        material,
        shadow,
    };
    set_painter(e, group, m.effects.iter().map(|&(o, _)| o).collect());
    Rc::new(GroupPaint(Some(Arc::new(op))))
}

pub(crate) fn register_paint(engine: &Engine) {
    register_paint_item(
        engine,
        MetaRef::Static(BackdropEffect::static_meta()),
        read_effect,
    );
    register_paint_item(
        engine,
        MetaRef::Static(BackdropGroup::static_meta()),
        read_group,
    );
}

// ---------------------------------------------------------------------------
// What lies beneath: measured after compose.

/// An item that paints a backdrop op: the effects it reports to, and what
/// it last measured.
#[derive(Default)]
struct Painter {
    reports: Vec<ObjectId>,
    fingerprint: Option<u64>,
    dark: Option<bool>,
}

/// Per engine: the items that paint backdrops. Empty in an application
/// without one, which then pays one check per new frame.
#[derive(Default)]
struct Painters(RefCell<FxHashMap<ObjectId, Painter>>);

fn set_painter(e: &Engine, obj: ObjectId, reports: Vec<ObjectId>) {
    let all = e.extension::<Painters>();
    let mut all = all.0.borrow_mut();
    let p = all.entry(obj).or_default();
    if p.reports != reports {
        // Effects that joined have no answer yet: measure again.
        p.reports = reports;
        p.fingerprint = None;
    }
}

fn forget_painter(e: &Engine, obj: ObjectId) {
    e.extension::<Painters>().0.borrow_mut().remove(&obj);
}

/// What an uncovered window shows beneath everything. DECISION: the
/// scene does not know the colour the host clears to, so it is the
/// colour scheme's window: white, or Apple's dark window grey (#1e1e1e).
fn background(e: &Engine) -> Rgba {
    match crate::system_prefs::color_scheme(e) {
        ljos_a11y::ColorScheme::Dark => Rgba::from_straight_u8(0x1e, 0x1e, 0x1e, 0xff),
        _ => Rgba::from_straight_u8(0xff, 0xff, 0xff, 0xff),
    }
}

/// Measures what lies beneath each backdrop in `snap`, a picture just
/// composed, and writes `contentLuminance` and `contentIsDark` where they
/// changed. Those writes mark what reads them, which asks for the next
/// frame; a picture that changes nothing beneath writes nothing.
pub(crate) fn measure(
    engine: &Engine,
    snap: &FrameSnapshot,
    object_of: impl Fn(NodeId) -> Option<ObjectId>,
) {
    let all = engine.extension::<Painters>();
    let mut writes: Vec<(ObjectId, f64, bool)> = Vec::new();
    {
        let mut painters = all.0.borrow_mut();
        if painters.is_empty() {
            return;
        }
        painters.retain(|o, _| engine.is_alive(*o));
        let back = background(engine);
        for (index, item) in snap.items.iter().enumerate() {
            let Some(list) = &item.list else { continue };
            let Some(p) = object_of(item.node).and_then(|o| painters.get_mut(&o)) else {
                continue;
            };
            let Some(op) = list.ops().iter().find_map(|d| match d {
                DrawOp::Backdrop { op, .. } => Some(op),
                _ => None,
            }) else {
                continue;
            };
            let region = item.world.transform_rect_bbox(op.shape_bounds());
            let fingerprint = beneath_fingerprint(snap, index, region, back);
            if p.fingerprint == Some(fingerprint) {
                continue;
            }
            p.fingerprint = Some(fingerprint);
            let l = lightness_beneath(snap, index, region, back, &mut |i| resident_mean(i));
            let dark = is_dark(l, p.dark);
            p.dark = Some(dark);
            // DECISION: to the hundredth, so a scroll over a gradient does
            // not run every binding on it each frame for a change no one
            // sees.
            let l = (f64::from(l) * 100.0).round() / 100.0;
            writes.extend(p.reports.iter().map(|&o| (o, l, dark)));
        }
    }
    // Unborrowed: a write runs what binds to it, which may read paint.
    for (obj, l, dark) in writes {
        if !engine.is_alive(obj) {
            continue;
        }
        let was = engine.untrack(|| {
            (
                engine
                    .read(obj, BackdropEffect::CONTENT_LUMINANCE.index)
                    .to_number(),
                engine
                    .read(obj, BackdropEffect::CONTENT_IS_DARK.index)
                    .to_boolean(),
            )
        });
        if was.0 != l {
            let _ = engine.write_internal(
                obj,
                BackdropEffect::CONTENT_LUMINANCE.index,
                Value::Real(l),
                WriteKind::Imperative,
            );
        }
        if was.1 != dark {
            let _ = engine.write_internal(
                obj,
                BackdropEffect::CONTENT_IS_DARK.index,
                Value::Bool(dark),
                WriteKind::Imperative,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capsule(x: f64, w: f64) -> BackdropShape {
        BackdropShape {
            rect: Rect::new(x, 0.0, x + w, 24.0),
            radii: [12.0; 4],
        }
    }

    #[test]
    fn a_run_of_near_shapes_is_one_shape_around_them() {
        let one = unite(
            vec![capsule(0.0, 28.0), capsule(30.0, 28.0), capsule(60.0, 28.0)],
            12.0,
        );
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].rect, Rect::new(0.0, 0.0, 88.0, 24.0));
        assert_eq!(one[0].radii, [12.0; 4]);
    }

    #[test]
    fn a_gap_of_the_reach_parts_two_runs() {
        let two = unite(
            vec![capsule(0.0, 28.0), capsule(30.0, 28.0), capsule(70.0, 28.0)],
            12.0,
        );
        assert_eq!(two.len(), 2);
    }

    #[test]
    fn each_corner_is_rounded_as_the_shape_at_that_end() {
        let square = BackdropShape {
            rect: Rect::new(30.0, 0.0, 58.0, 24.0),
            radii: [2.0; 4],
        };
        let one = unite(vec![capsule(0.0, 28.0), square], 12.0);
        assert_eq!(one[0].radii, [12.0, 2.0, 2.0, 12.0]);
    }
}
