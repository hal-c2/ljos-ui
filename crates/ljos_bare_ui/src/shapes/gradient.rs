//! The gradients a `ShapePath` is filled with, as the desktop's are
//! (`ljos_quick/src/gradient.rs` and `shapes/gradient.rs`): `Gradient` and
//! `GradientStop`, and `LinearGradient`, `RadialGradient` and
//! `ConicalGradient` made from them. The rules, the desktop's:
//!
//! - the stops are painted in the order of their positions, whatever
//!   order they were written in, and of several at one position the first
//!   written is painted;
//! - a stop outside 0 to 1 is not painted and is warned about;
//! - a gradient without stops runs from black to white;
//! - the coordinates are the Shape's.
//!
//! The tile renderer paints all three kinds, and each spread, itself
//! (`Brush::Gradient`); what is here is only what QML wrote and the brush
//! it comes to. A Rectangle's `gradient` is painted from the same stops
//! ([`crate::rectangle_gradient`]).

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use ljos_engine::{
    Color, Cx, Engine, EngineError, LjosList, LjosObject, LjosType, LogLevel, ObjectId, Prop,
    QtObject, Value, ljos_impl,
};
use ljos_render::kurbo::Point;
use ljos_render::{Brush, BrushGradient, GradientGeometry, GradientStop as RenderStop, Spread};

use crate::item::num;
use crate::rectangle::to_rgba;

/// `Gradient.Vertical`, the default.
pub const VERTICAL: i32 = 2;
/// `Gradient.Horizontal`.
pub const HORIZONTAL: i32 = 1;

/// `ShapeGradient.PadSpread`, the default: the end colours go on.
pub const PAD_SPREAD: i32 = 0;
/// `ShapeGradient.ReflectSpread`: the gradient runs back and forth.
pub const REFLECT_SPREAD: i32 = 1;
/// `ShapeGradient.RepeatSpread`: the gradient starts again.
pub const REPEAT_SPREAD: i32 = 2;

fn gradient_enums() -> crate::EnumTable {
    vec![(
        "Orientation",
        crate::keys(&[("Vertical", VERTICAL), ("Horizontal", HORIZONTAL)]),
    )]
}

fn spread_enums() -> crate::EnumTable {
    vec![(
        "SpreadMode",
        crate::keys(&[
            ("PadSpread", PAD_SPREAD),
            ("ReflectSpread", REFLECT_SPREAD),
            ("RepeatSpread", REPEAT_SPREAD),
        ]),
    )]
}

/// `GradientStop` (QtQuick): a colour at a position along a gradient.
///
/// Neither property has a change signal in Qt; what changes when they do
/// is told by the gradient's `updated`.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "GradientStop", extends = QtObject)]
pub struct GradientStop {
    #[ljos(base)]
    pub object: QtObject,
    pub position: f64,
    pub color: Color,
}

impl Default for GradientStop {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            position: 0.0,
            color: Color::BLACK,
        }
    }
}

/// `Gradient` (QtQuick): a list of stops and the direction they run in.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Gradient",
    extends = QtObject,
    default = "stops",
    enums = gradient_enums
)]
pub struct Gradient {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(list, append = stop_append)]
    pub stops: LjosList,
    #[ljos(notify, enumeration = "Orientation")]
    pub orientation: i32,
}

impl Default for Gradient {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            stops: LjosList::new(),
            orientation: VERTICAL,
        }
    }
}

#[ljos_impl]
impl Gradient {
    /// What the gradient paints has changed: a stop's position or colour,
    /// the stops themselves, or the orientation.
    #[ljos(signal)]
    fn updated();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let obj = cx.this;
        // The first run only learns what to follow: a gradient that was
        // just made has not been updated.
        let mut first = true;
        cx.engine.effect_in(obj, move |e| {
            let _ = stops(e, obj);
            // A Rectangle's gradient is painted down or across by it.
            let _ = e.read(obj, Gradient::ORIENTATION.index);
            if !core::mem::take(&mut first) {
                let _ = e.emit_by_name(obj, "updated", &[]);
            }
        })?;
        Ok(())
    }
}

fn stop_append(cx: &Cx, stop: ObjectId) -> Result<(), EngineError> {
    if !cx.engine.inherits(stop, GradientStop::static_meta()) {
        return Err(EngineError::WrongType {
            ty: "Gradient.stops".into(),
            expected: "a GradientStop".into(),
        });
    }
    cx.engine.list_push(cx.this, Gradient::STOPS.index, stop)
}

/// A gradient's stops (tracked: the list, each position and colour):
/// position and colour in the order of the positions, no two at one
/// position. Empty for a gradient without stops.
pub(crate) fn stops(engine: &Engine, gradient: ObjectId) -> Vec<(f64, Color)> {
    let Value::List(list) = engine.read(gradient, Gradient::STOPS.index) else {
        return Vec::new();
    };
    let mut stops: Vec<(f64, Color)> = list
        .iter()
        .filter_map(Value::as_object)
        .filter(|s| engine.inherits(*s, GradientStop::static_meta()))
        .filter_map(|s| {
            let position = engine.read(s, GradientStop::POSITION.index).to_number();
            let color = match engine.read(s, GradientStop::COLOR.index) {
                Value::Color(c) => c,
                _ => Color::BLACK,
            };
            // A stop that is nowhere cannot be put in order.
            position.is_finite().then_some((position, color))
        })
        .collect();
    // Stable, so that the first written of several at one position stays
    // first and is the one kept.
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    stops.dedup_by(|later, kept| later.0 == kept.0);
    stops
}

/// `ShapeGradient` (QtQuick.Shapes): what the three gradients share.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Shapes",
    name = "ShapeGradient",
    extends = Gradient,
    uncreatable,
    enums = spread_enums
)]
pub struct ShapeGradient {
    #[ljos(base)]
    pub gradient: Gradient,
    /// What is painted outside the gradient's own extent.
    #[ljos(notify, enumeration = "SpreadMode")]
    pub spread: i32,
}

#[ljos_impl]
impl ShapeGradient {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let obj = cx.this;
        // Here and not where the gradient is painted: once for each time
        // the stops change, however often they are painted.
        cx.engine.effect_in(obj, move |e| {
            if stops(e, obj).iter().any(|s| !(0.0..=1.0).contains(&s.0)) {
                e.log(
                    LogLevel::Warning,
                    "qml",
                    "QGradient::setColorAt: Color position must be specified in the range 0 to 1",
                );
            }
        })?;
        Ok(())
    }
}

/// `LinearGradient` (QtQuick.Shapes): along the line from (`x1`, `y1`) to
/// (`x2`, `y2`).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick.Shapes", name = "LinearGradient", extends = ShapeGradient)]
pub struct LinearGradient {
    #[ljos(base)]
    pub gradient: ShapeGradient,
    #[ljos(notify)]
    pub x1: f64,
    #[ljos(notify)]
    pub y1: f64,
    #[ljos(notify)]
    pub x2: f64,
    #[ljos(notify)]
    pub y2: f64,
}

/// `RadialGradient` (QtQuick.Shapes): from the circle of `focalRadius`
/// round the focal point to the circle of `centerRadius` round the centre.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick.Shapes", name = "RadialGradient", extends = ShapeGradient)]
pub struct RadialGradient {
    #[ljos(base)]
    pub gradient: ShapeGradient,
    #[ljos(notify)]
    pub center_x: f64,
    #[ljos(notify)]
    pub center_y: f64,
    #[ljos(notify)]
    pub center_radius: f64,
    #[ljos(notify)]
    pub focal_x: f64,
    #[ljos(notify)]
    pub focal_y: f64,
    #[ljos(notify)]
    pub focal_radius: f64,
}

/// `ConicalGradient` (QtQuick.Shapes): round the centre, starting `angle`
/// degrees anticlockwise from three o'clock and going on anticlockwise.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick.Shapes", name = "ConicalGradient", extends = ShapeGradient)]
pub struct ConicalGradient {
    #[ljos(base)]
    pub gradient: ShapeGradient,
    #[ljos(notify)]
    pub center_x: f64,
    #[ljos(notify)]
    pub center_y: f64,
    #[ljos(notify)]
    pub angle: f64,
}

/// What `gradient` fills a shape with (tracked). `None` for what is not
/// one of the three gradients.
pub(crate) fn brush(engine: &Engine, gradient: ObjectId) -> Option<Brush> {
    let n = |p: Prop<f64>| num(engine, gradient, p.index);
    let is = |meta| engine.inherits(gradient, meta);
    let geometry = if is(LinearGradient::static_meta()) {
        GradientGeometry::Linear {
            start: Point::new(n(LinearGradient::X1), n(LinearGradient::Y1)),
            end: Point::new(n(LinearGradient::X2), n(LinearGradient::Y2)),
        }
    } else if is(RadialGradient::static_meta()) {
        GradientGeometry::Radial {
            focal: Point::new(n(RadialGradient::FOCAL_X), n(RadialGradient::FOCAL_Y)),
            focal_radius: n(RadialGradient::FOCAL_RADIUS),
            center: Point::new(n(RadialGradient::CENTER_X), n(RadialGradient::CENTER_Y)),
            radius: n(RadialGradient::CENTER_RADIUS),
        }
    } else if is(ConicalGradient::static_meta()) {
        GradientGeometry::Conical {
            center: Point::new(n(ConicalGradient::CENTER_X), n(ConicalGradient::CENTER_Y)),
            angle: n(ConicalGradient::ANGLE),
        }
    } else {
        return None;
    };
    let spread = match num(engine, gradient, ShapeGradient::SPREAD.index) as i32 {
        REFLECT_SPREAD => Spread::Reflect,
        REPEAT_SPREAD => Spread::Repeat,
        _ => Spread::Pad,
    };
    let stop = |(position, color): (f64, Color)| RenderStop {
        offset: position as f32,
        color: to_rgba(color),
    };
    let mut kept: Vec<RenderStop> = stops(engine, gradient)
        .into_iter()
        .filter(|(position, _)| (0.0..=1.0).contains(position))
        .map(stop)
        .collect();
    if kept.is_empty() {
        kept = vec![stop((0.0, Color::BLACK)), stop((1.0, Color::WHITE))];
    }
    Some(Brush::Gradient(Arc::new(BrushGradient::new(
        geometry, kept, spread,
    ))))
}
