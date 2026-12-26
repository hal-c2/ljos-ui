//! `Rectangle`.

use ljos_engine::{
    Color, Cx, Engine, EngineError, LjosObject, LogLevel, ObjectFlags, ObjectId, Value, WriteKind,
    ljos_impl,
};
use std::sync::Arc;

use ljos_render::kurbo::{self, BezPath};
use ljos_render::{
    Border as RenderBorder, Brush, DisplayListBuilder, DrawOp, FillRule, Paint, Rgba, ShapeStyle,
};

use crate::gradient::{GradientPaint, as_gradient};
use crate::item::{Item, is_unset, is_unset_tracked};

/// `Rectangle` (QtQuick): a filled, optionally rounded and bordered box.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "Rectangle", extends = Item)]
pub struct Rectangle {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify)]
    pub color: Color,
    #[ljos(notify)]
    pub radius: f64,
    // Qt 6.11: a corner's radius is final, `radius` is not.
    #[ljos(notify, sealed, reset = ljos_engine::Reset::Follow(all_radius))]
    pub top_left_radius: f64,
    #[ljos(notify, sealed, reset = ljos_engine::Reset::Follow(all_radius))]
    pub top_right_radius: f64,
    #[ljos(notify, sealed, reset = ljos_engine::Reset::Follow(all_radius))]
    pub bottom_left_radius: f64,
    #[ljos(notify, sealed, reset = ljos_engine::Reset::Follow(all_radius))]
    pub bottom_right_radius: f64,
    #[ljos(group)]
    pub border: RectangleBorder,
    /// A `Gradient` to fill the rectangle with instead of `color`, or
    /// nothing. Qt has it as a script value without a change signal: it
    /// reads `undefined` until it is assigned, and `null` after `null`.
    /// Qt's presets (`Gradient.NightFade`, `"NightFade"`) are not built.
    #[ljos(reset, write = gradient_written)]
    pub gradient: Value,
}

fn all_radius(engine: &Engine, obj: ObjectId, _corner: ljos_engine::PropIndex) -> Value {
    engine.read(obj, Rectangle::RADIUS.index)
}

impl Default for Rectangle {
    fn default() -> Self {
        Self {
            item: Item::default(),
            color: Color::WHITE,
            radius: 0.0,
            top_left_radius: 0.0,
            top_right_radius: 0.0,
            bottom_left_radius: 0.0,
            bottom_right_radius: 0.0,
            border: RectangleBorder::default(),
            gradient: Value::Undefined,
        }
    }
}

#[ljos_impl]
impl Rectangle {
    /// Qt's default for `antialiasing` is on for a rounded rectangle and
    /// off otherwise, and it follows `radius` until it is assigned.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let obj = cx.this;
        let e = cx.engine;
        follow_radius(e, obj)?;
        // What is not a gradient is refused when it is assigned, as Qt
        // does, and not each time the rectangle is painted: what was given
        // before now, here, and later writes by `gradient_written`.
        let given = cx
            .engine
            .untrack(|| cx.engine.read(obj, Rectangle::GRADIENT.index));
        refuse_what_is_no_gradient(cx.engine, obj, &given);
        Ok(())
    }
}

/// `radius` and the four corners, which `antialiasing` follows.
const RADII: [ljos_engine::PropIndex; 5] = [
    Rectangle::RADIUS.index,
    Rectangle::TOP_LEFT_RADIUS.index,
    Rectangle::TOP_RIGHT_RADIUS.index,
    Rectangle::BOTTOM_LEFT_RADIUS.index,
    Rectangle::BOTTOM_RIGHT_RADIUS.index,
];

/// Binds each corner that has no value of its own to `radius`, and
/// `antialiasing`, while it is not assigned, to whether any is rounded.
/// Each binding is made when something first reads or watches the
/// property: painting works the same out for itself, so most rectangles
/// never have them.
fn follow_radius(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    for &corner in &RADII[1..] {
        if is_unset(engine, obj, corner) {
            engine.bind_on_read(obj, corner, |e, obj, corner| {
                e.bind(obj, corner, move |e| e.read(obj, Rectangle::RADIUS.index))
            })?;
        }
    }
    if is_unset(engine, obj, Item::ANTIALIASING.index) {
        engine.bind_on_read(obj, Item::ANTIALIASING.index, |e, obj, aa| {
            e.bind(obj, aa, move |e| {
                Value::Bool(RADII.iter().any(|&r| e.read(obj, r).to_number() > 0.0))
            })
        })?;
    }
    Ok(())
}

/// `gradient` written to a complete rectangle. A filter rather than a
/// watcher, which would be a node and an effect on every rectangle.
fn gradient_written(cx: &Cx, v: Value) -> Option<Value> {
    let complete = cx
        .engine
        .flags(cx.this)
        .is_some_and(|f| f.contains(ObjectFlags::COMPLETED));
    match complete.then(|| no_gradient(cx.engine, &v)).flatten() {
        Some(why) => {
            warn_no_gradient(cx.engine, &why);
            Some(Value::Undefined)
        }
        None => Some(v),
    }
}

/// What was given before the rectangle was complete, refused as
/// [`gradient_written`] refuses a later write.
fn refuse_what_is_no_gradient(engine: &Engine, rect: ObjectId, v: &Value) {
    let Some(why) = no_gradient(engine, v) else {
        return;
    };
    warn_no_gradient(engine, &why);
    // Not an assignment: a binding that gave the value stays, as in Qt.
    let _ = engine.write_internal(
        rect,
        Rectangle::GRADIENT.index,
        Value::Undefined,
        WriteKind::Host,
    );
}

fn warn_no_gradient(engine: &Engine, why: &str) {
    engine.log(LogLevel::Warning, "qml", format!("QML Rectangle: {why}"));
}

/// Why `v` is no gradient. Qt takes a `Gradient`, the number or the name
/// of a preset, or nothing; anything else it warns about and then reads as
/// `undefined`. Ljós has no presets, so no number and no name is one.
fn no_gradient(engine: &Engine, v: &Value) -> Option<String> {
    Some(match v {
        Value::Undefined | Value::Null => return None,
        Value::Object(o) if !engine.is_alive(*o) || as_gradient(engine, v).is_some() => {
            return None;
        }
        Value::Object(o) => {
            let ty = engine.meta_of(*o).map(|m| m.name.to_string());
            format!(
                "Can't assign {} to gradient property",
                ty.as_deref().unwrap_or("object")
            )
        }
        Value::Int(n) => format!("No such gradient preset '{n}'"),
        // Qt reads a number as a whole one.
        Value::Real(n) => format!("No such gradient preset '{}'", n.trunc()),
        Value::String(name) => format!("No such gradient preset '{name}'"),
        _ => "Unknown gradient type. Expected int, string, or Gradient".to_owned(),
    })
}

/// The `border` group of [`Rectangle`].
#[derive(Debug, LjosObject)]
#[ljos(name = "RectangleBorder", uncreatable)]
pub struct RectangleBorder {
    // The scene follows `width` and `pixelAligned` by these hooks, and is
    // told by `given` of a first value that equals the default, which draws
    // a border where there was none.
    #[ljos(notify, given = crate::scene::border_changed, change = crate::scene::border_changed)]
    pub width: f64,
    #[ljos(notify, given = crate::scene::border_changed)]
    pub color: Color,
    /// Whether the border is drawn a whole number of device pixels wide
    /// ([`RenderBorder::aligned_width`]). Off, a fraction of a pixel is
    /// drawn as one: blended where the rectangle is antialiased.
    #[ljos(notify, change = alignment_changed)]
    pub pixel_aligned: bool,
    /// Dash, gap, dash, gap, each in border widths, as a ShapePath's
    /// `dashPattern` counts them. Empty, the border is solid. Ljós's own:
    /// Qt's Rectangle has no dashed border.
    #[ljos(notify)]
    pub dash: Vec<Value>,
    /// Where in `dash` the border starts, in border widths.
    #[ljos(notify)]
    pub dash_offset: f64,
}

impl Default for RectangleBorder {
    fn default() -> Self {
        Self {
            width: 1.0,
            color: Color::BLACK,
            pixel_aligned: true,
            dash: Vec::new(),
            dash_offset: 0.0,
        }
    }
}

/// The change hook of `border.pixelAligned`.
///
/// Qt 6.12: turning it off draws the default border, one pixel of black, on
/// a rectangle given no width and no colour, and turning it on again leaves
/// that border. So the width is given its own value, which is what draws a
/// border (see [`RectanglePaint`]).
fn alignment_changed(cx: &Cx, aligned: ljos_engine::PropIndex) {
    let (e, rect) = (cx.engine, cx.this);
    let [width, ..] = border_props();
    if !e.read(rect, aligned).to_boolean() && is_unset(e, rect, width) {
        let _ = e.write(rect, width, e.read(rect, width), WriteKind::Host);
    }
    crate::scene::border_changed(cx, aligned);
}

/// What a Rectangle paints. Built by the scene's content effect, which is
/// the only place its bindings are pulled.
#[derive(Clone, Debug, PartialEq)]
pub struct RectanglePaint {
    pub color: Color,
    /// Corner radii in `(top-left, top-right, bottom-right, bottom-left)`
    /// order, each `radius` unless the corner has its own. `radius` itself
    /// is not kept: every item's record holds a paint, so what is not
    /// painted from costs every item.
    pub radii: [f64; 4],
    /// As given: what is drawn also follows `border_aligned` and the scale
    /// of the display it is painted for.
    pub border_width: f64,
    pub border_color: Color,
    /// The border's dashes in pixels and where in them it starts, or
    /// `None` for a solid border (see [`RectangleBorder::dash`]). Boxed:
    /// every item's record holds a paint, and few borders are dashed.
    pub border_dash: Option<Box<(Vec<f64>, f64)>>,
    pub border_aligned: bool,
    pub antialiasing: bool,
    /// The gradient that is painted instead of `color`, when there is one
    /// and it has stops.
    pub gradient: Option<GradientPaint>,
}

/// `border.width`, `border.color`, `border.pixelAligned`, `border.dash` and
/// `border.dashOffset` of a Rectangle: leaves of a group, at an index that
/// holds on every type made from it.
fn border_props() -> [ljos_engine::PropIndex; 5] {
    use ljos_engine::LjosType;
    use std::sync::OnceLock;
    static PROPS: OnceLock<[ljos_engine::PropIndex; 5]> = OnceLock::new();
    *PROPS.get_or_init(|| {
        let m = <Rectangle as LjosType>::static_meta();
        let leaf = |name| {
            m.property_index(name)
                .expect("Rectangle has a border group")
        };
        [
            leaf("border.width"),
            leaf("border.color"),
            leaf("border.pixelAligned"),
            leaf("border.dash"),
            leaf("border.dashOffset"),
        ]
    })
}

impl RectanglePaint {
    /// Reads the paint properties (tracked).
    pub fn read(engine: &Engine, obj: ObjectId) -> Self {
        Self::read_with(engine, obj, true)
    }

    /// As [`RectanglePaint::read`], for the scene, which the hooks of
    /// [`RectangleBorder`] tell of its width and alignment: a tracked read
    /// of them costs each bordered rectangle a graph value.
    pub(crate) fn read_in_scene(engine: &Engine, obj: ObjectId) -> Self {
        Self::read_with(engine, obj, false)
    }

    fn read_with(engine: &Engine, obj: ObjectId, tracked: bool) -> Self {
        let [
            border_width,
            border_color,
            border_aligned,
            border_dash,
            border_dash_offset,
        ] = border_props();
        let hooked = |p: ljos_engine::PropIndex| {
            if tracked {
                engine.read(obj, p)
            } else {
                engine.untrack(|| engine.read(obj, p))
            }
        };
        let radius = engine.read(obj, Rectangle::RADIUS.index).to_number();
        let assigned = |p: ljos_engine::PropIndex| {
            !matches!(
                engine.provenance(obj, p),
                Some(ljos_engine::Provenance::Default) | None
            )
        };
        let corner = |p: ljos_engine::PropIndex| match engine.read_unless_bound_on_read(obj, p) {
            Some(v) if assigned(p) => v.to_number(),
            _ => radius,
        };
        let radii = [
            corner(Rectangle::TOP_LEFT_RADIUS.index),
            corner(Rectangle::TOP_RIGHT_RADIUS.index),
            corner(Rectangle::BOTTOM_RIGHT_RADIUS.index),
            corner(Rectangle::BOTTOM_LEFT_RADIUS.index),
        ];
        // Qt reads `border.width` as 1 by default but draws no border until
        // the author assigns its width or colour (checked on qml6).
        let unset = |p| {
            if tracked {
                is_unset_tracked(engine, obj, p)
            } else {
                is_unset(engine, obj, p)
            }
        };
        let has_border = !unset(border_width) || !unset(border_color);
        // A rectangle painted before it completes has no binding yet.
        let antialiasing = if assigned(Item::ANTIALIASING.index) {
            engine.read(obj, Item::ANTIALIASING.index).to_boolean()
        } else {
            radius > 0.0 || radii.iter().any(|r| *r > 0.0)
        };
        let width = if has_border {
            hooked(border_width).to_number()
        } else {
            0.0
        };
        // Most borders are solid and never given a pattern: reading the
        // default would make an empty list for every rectangle each time
        // it is painted, so only whether it was given is read until it is.
        let dash_given = !matches!(
            engine.provenance_tracked(obj, border_dash),
            Some(ljos_engine::Provenance::Default) | None
        );
        let pattern: Vec<f64> = if dash_given {
            match engine.plain(&engine.read(obj, border_dash)) {
                Value::List(l) => l.iter().map(Value::to_number).collect(),
                _ => Vec::new(),
            }
        } else {
            Vec::new()
        };
        let border_dash = if pattern.is_empty() {
            None
        } else {
            // Read for a border of no width too: a width given later paints
            // it by `border_changed`, which follows nothing, so the offset
            // is followed from here or not at all.
            let offset = engine.read(obj, border_dash_offset).to_number();
            (width > 0.0)
                .then(|| crate::shapes::dashes(&pattern, offset, width))
                .flatten()
                .map(Box::new)
        };
        RectanglePaint {
            color: match engine.read(obj, Rectangle::COLOR.index) {
                ljos_engine::Value::Color(c) => c,
                _ => Color::TRANSPARENT,
            },
            radii,
            border_width: width,
            border_color: match engine.read(obj, border_color) {
                ljos_engine::Value::Color(c) => c,
                _ => Color::TRANSPARENT,
            },
            border_dash,
            border_aligned: !has_border || hooked(border_aligned).to_boolean(),
            antialiasing,
            gradient: as_gradient(engine, &engine.read(obj, Rectangle::GRADIENT.index))
                .and_then(|g| GradientPaint::of(engine, g)),
        }
    }

    /// The corners as drawn at `size`, in the render tree's order: Qt
    /// clamps the radius to half the shorter side.
    pub fn corner_radii(&self, size: kurbo::Size) -> [f32; 4] {
        let half = size.width.min(size.height) / 2.0;
        self.radii.map(|r| r.clamp(0.0, half) as f32)
    }

    /// Whether what it paints depends on the display's scale: a border that
    /// is drawn a whole number of device pixels wide does.
    pub(crate) fn follows_scale(&self) -> bool {
        self.border_aligned && self.border_width > 0.0 && self.border_color.a > 0
    }

    /// Paints the rectangle at `size` for a display `scale` device pixels
    /// to the logical one.
    pub fn paint(&self, size: kurbo::Size, scale: f64, out: &mut DisplayListBuilder) {
        let rect = kurbo::Rect::from_origin_size((0.0, 0.0), size);
        let radii = self.corner_radii(size);
        let width = if self.border_aligned {
            RenderBorder::aligned_width(self.border_width, scale)
        } else {
            self.border_width
        };
        let visible = width > 0.0 && self.border_color.a > 0;
        // A border too wide to leave a line to dash fills the rectangle,
        // as a solid one does.
        let dashed = self
            .border_dash
            .as_ref()
            .filter(|_| visible)
            .and_then(|dash| {
                // Counted in widths of the border as it is drawn.
                let drawn = width / self.border_width;
                let lengths: Vec<f64> = dash.0.iter().map(|l| l * drawn).collect();
                dashed_border(rect, radii, width, &lengths, dash.1 * drawn)
            });
        let border = (visible && dashed.is_none()).then(|| RenderBorder {
            width: width as f32,
            paint: Paint::Solid(to_rgba(self.border_color)),
        });
        let fill = match &self.gradient {
            // Over the whole rectangle, border included (checked on qml6).
            Some(g) => g.paint(rect),
            None => Paint::Solid(to_rgba(self.color)),
        };
        // A dashed border is drawn over the fill, which shows between
        // its dashes, as a CSS dashed border shows the background.
        if border.is_some() || !fill.is_invisible() {
            out.push(DrawOp::Rect {
                rect,
                radii,
                fill,
                border,
                aa: self.antialiasing,
            });
        }
        // A pattern of dashes of no length draws nothing.
        if let Some(path) = dashed.filter(|p| !p.is_empty()) {
            out.shape(
                path,
                ShapeStyle::Fill(FillRule::NonZero),
                Brush::Solid(to_rgba(self.border_color)),
            );
        }
    }
}

/// The dashes of a border `width` wide inside `rect`, as one outline to
/// fill (empty when every dash has no length), or `None` when the border
/// leaves no line to dash (it fills the rectangle).
///
/// The dashes are laid along the line through the middle of the border,
/// from where the top edge leaves the top-left corner, clockwise. The
/// pattern is stretched or shrunk, by at most half a period over the whole
/// line, so that a whole number of periods goes around it and the last gap
/// meets the first dash. Each dash is the part of the border across from
/// it: a quadrilateral along an edge, a ring sector around a rounded
/// corner. A corner whose radius is less than half the border width has
/// no length on the line; a dash going through it fills it, and its outer
/// edge keeps the radius, as a solid border's does. A stroke cannot: its
/// outer corner is at least half its width round, or square.
fn dashed_border(
    rect: kurbo::Rect,
    radii: [f32; 4],
    width: f64,
    lengths: &[f64],
    offset: f64,
) -> Option<Arc<BezPath>> {
    let half = width / 2.0;
    let line = rect.inflate(-half, -half);
    if line.width() <= 0.0 || line.height() <= 0.0 {
        return None;
    }
    // `radii` are the outer ones, at most half the shorter side of `rect`,
    // so the line's are at most half its shorter side.
    let [tl, tr, br, bl] = radii.map(|r| f64::from(r).max(0.0));
    let on = |r: f64| (r - half).max(0.0);
    use Piece::{Corner, Edge};
    let pieces = [
        Edge((line.x0 + on(tl), line.y0), (line.x1 - on(tr), line.y0)),
        Corner((line.x1 - on(tr), line.y0 + on(tr)), tr, -90.0),
        Edge((line.x1, line.y0 + on(tr)), (line.x1, line.y1 - on(br))),
        Corner((line.x1 - on(br), line.y1 - on(br)), br, 0.0),
        Edge((line.x1 - on(br), line.y1), (line.x0 + on(bl), line.y1)),
        Corner((line.x0 + on(bl), line.y1 - on(bl)), bl, 90.0),
        Edge((line.x0, line.y1 - on(bl)), (line.x0, line.y0 + on(tl))),
        Corner((line.x0 + on(tl), line.y0 + on(tl)), tl, 180.0),
    ];
    let length = |p: &Piece| match *p {
        Edge(a, b) => kurbo::Point::from(a).distance(b.into()),
        Corner(_, r, _) => on(r) * std::f64::consts::FRAC_PI_2,
    };
    let around: f64 = pieces.iter().map(length).sum();
    let period: f64 = lengths.iter().sum();
    let times = (around / period).round().max(1.0);
    let stretch = around / (times * period);
    // The dashes along the line, as where each starts and ends; the first
    // may start up to a period before 0 and the last end after `around`,
    // which is at least a period long.
    let mut dashes = Vec::new();
    let mut at = -(offset * stretch).rem_euclid(period * stretch);
    'out: loop {
        for pair in lengths.chunks(2) {
            let (dash, gap) = (pair[0] * stretch, pair.get(1).map_or(0.0, |g| g * stretch));
            if at >= around {
                break 'out;
            }
            if dash > 0.0 {
                dashes.push((at, at + dash));
            }
            at += dash + gap;
        }
    }
    // Whether a dash goes on past `s`, a point of no length.
    let through = |s: f64| {
        [s - around, s, s + around]
            .iter()
            .any(|&s| dashes.iter().any(|&(a, b)| a < s && s < b))
    };
    let mut path = BezPath::new();
    let mut from = 0.0;
    for piece in &pieces {
        let to = from + length(piece);
        match *piece {
            Edge(a, b) if to > from => {
                let (a, b) = (kurbo::Point::from(a), kurbo::Point::from(b));
                let d = (b - a) / (to - from);
                // Outward: the line goes clockwise, so the outside is on
                // its left.
                let out = kurbo::Vec2::new(d.y, -d.x) * half;
                for (s0, s1) in clip(&dashes, around, from, to) {
                    let p0 = a + d * (s0 - from);
                    let p1 = a + d * (s1 - from);
                    path.move_to(p0 + out);
                    path.line_to(p1 + out);
                    path.line_to(p1 - out);
                    path.line_to(p0 - out);
                    path.close_path();
                }
            }
            Corner(c, r, start) if to > from => {
                let c = kurbo::Point::from(c);
                let mid = on(r);
                for (s0, s1) in clip(&dashes, around, from, to) {
                    let a0 = start.to_radians() + (s0 - from) / mid;
                    let a1 = start.to_radians() + (s1 - from) / mid;
                    arc(&mut path, c, mid + half, a0, a1 - a0, true);
                    let inner = mid - half;
                    if inner > 0.0 {
                        arc(&mut path, c, inner, a1, a0 - a1, false);
                    } else {
                        path.line_to(c);
                    }
                    path.close_path();
                }
            }
            Corner(c, r, start) if through(from) => {
                // The square the two edges' dashes leave out, its outer
                // corner rounded by `r`, which is at most `half`.
                let c = kurbo::Point::from(c);
                let start = start.to_radians();
                let u0 = kurbo::Vec2::from_angle(start);
                let u1 = kurbo::Vec2::from_angle(start + std::f64::consts::FRAC_PI_2);
                path.move_to(c + u0 * half);
                path.line_to(c + u0 * half + u1 * (half - r));
                let q = c + (u0 + u1) * (half - r);
                arc(&mut path, q, r, start, std::f64::consts::FRAC_PI_2, false);
                path.line_to(c + u1 * half);
                path.line_to(c);
                path.close_path();
            }
            _ => {}
        }
        from = to;
    }
    Some(Arc::new(path))
}

/// A part of the line through the middle of a border: an edge from one
/// point to another, or the corner around a centre whose outer radius is
/// given, a quarter turn clockwise from the angle given in degrees (0 is
/// to the right, 90 down).
enum Piece {
    Edge((f64, f64), (f64, f64)),
    Corner((f64, f64), f64, f64),
}

/// The parts of `dashes` between `from` and `to` on a line `around` long
/// that starts again where it ends.
fn clip(
    dashes: &[(f64, f64)],
    around: f64,
    from: f64,
    to: f64,
) -> impl Iterator<Item = (f64, f64)> + '_ {
    // A dash over either end goes on at the other.
    [-around, 0.0, around].into_iter().flat_map(move |shift| {
        dashes
            .iter()
            .map(move |&(a, b)| ((a + shift).max(from), (b + shift).min(to)))
            .filter(|(a, b)| b > a)
    })
}

/// An arc of radius `r` around `c` from angle `start`, turning `sweep`
/// (radians, clockwise when positive); begun with a move when `first`,
/// else joined to where the path is.
fn arc(path: &mut BezPath, c: kurbo::Point, r: f64, start: f64, sweep: f64, first: bool) {
    let p = c + kurbo::Vec2::from_angle(start) * r;
    if first {
        path.move_to(p);
    } else {
        path.line_to(p);
    }
    if r > 0.0 {
        kurbo::Arc::new(c, (r, r), start, sweep, 0.0)
            .to_cubic_beziers(0.01, |p1, p2, p| path.curve_to(p1, p2, p));
    }
}

/// Engine colour (16-bit straight channels) to render colour. An invalid
/// colour paints its channels, black unless an alpha was set, as in qml6.
pub fn to_rgba(c: Color) -> Rgba {
    let [r, g, b, a] = c.painted().to_rgba_f();
    Rgba::from_straight(r as f32, g as f32, b as f32, a as f32)
}
