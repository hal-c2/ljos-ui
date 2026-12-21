//! A `Rectangle`'s `gradient`, as the desktop's is (`ljos_quick`'s
//! `rectangle.rs` and `gradient.rs`): a `Gradient` painted over the whole
//! rectangle, border included, instead of `color`, from the top down or,
//! `Gradient.Horizontal`, from the left across. The stops are a shape
//! gradient's ([`crate::shapes::gradient::stops`]); a gradient without
//! any paints `color`. What is not a gradient is refused when it is
//! assigned, with Qt's warning, and the property then reads `undefined`.
//! Qt's presets are not built, on the desktop either.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;

use ljos_engine::{
    Cx, Engine, LjosType, LogLevel, ObjectFlags, ObjectId, PropIndex, Value, WriteKind,
};
use ljos_render::kurbo::{Point, Rect};
use ljos_render::{GradientStop as RenderStop, LinearGradient, Paint};

use crate::rectangle::to_rgba;
use crate::shapes::gradient::{self, Gradient};

/// The gradient `v` names, if it is one.
fn as_gradient(engine: &Engine, v: &Value) -> Option<ObjectId> {
    v.as_object()
        .filter(|g| engine.is_alive(*g) && engine.inherits(*g, Gradient::static_meta()))
}

/// What `gradient`, a `Rectangle.gradient` value, paints over `rect`
/// (tracked: the stops, their positions and colours, the orientation).
/// `None` when it is no gradient or has no stops, and `color` is painted.
pub(crate) fn paint(engine: &Engine, gradient: &Value, rect: Rect) -> Option<Paint> {
    let g = as_gradient(engine, gradient)?;
    let stops = gradient::stops(engine, g);
    let (&first, &last) = (stops.first()?, stops.last()?);
    let span = last.0 - first.0;
    if stops.len() == 1 || span <= 0.0 {
        return Some(Paint::Solid(to_rgba(first.1)));
    }
    let horizontal =
        engine.read(g, Gradient::ORIENTATION.index).to_number() == f64::from(gradient::HORIZONTAL);
    // From the first stop to the last, wherever on or off the rectangle
    // they are; the renderer keeps the end colours going beyond them, which
    // is what Qt paints there.
    let at = |position: f64| {
        if horizontal {
            Point::new(rect.x0 + position * rect.width(), rect.y0)
        } else {
            Point::new(rect.x0, rect.y0 + position * rect.height())
        }
    };
    let render: Vec<RenderStop> = stops
        .iter()
        .map(|&(position, color)| RenderStop {
            offset: ((position - first.0) / span) as f32,
            color: to_rgba(color),
        })
        .collect();
    Some(Paint::LinearGradient(Arc::new(LinearGradient::new(
        at(first.0),
        at(last.0),
        render,
    ))))
}

/// `gradient` written to a complete rectangle. A filter rather than a
/// watcher, which would be a node and an effect on every rectangle.
pub(crate) fn written(cx: &Cx, v: Value) -> Option<Value> {
    let complete = cx
        .engine
        .flags(cx.this)
        .is_some_and(|f| f.contains(ObjectFlags::COMPLETED));
    match complete.then(|| no_gradient(cx.engine, &v)).flatten() {
        Some(why) => {
            warn(cx.engine, &why);
            Some(Value::Undefined)
        }
        None => Some(v),
    }
}

/// What was given before the rectangle was complete, refused as
/// [`written`] refuses a later write.
pub(crate) fn refuse_what_is_none(engine: &Engine, rect: ObjectId, prop: PropIndex) {
    let given = engine.untrack(|| engine.read(rect, prop));
    let Some(why) = no_gradient(engine, &given) else {
        return;
    };
    warn(engine, &why);
    // Not an assignment: a binding that gave the value stays, as in Qt.
    let _ = engine.write_internal(rect, prop, Value::Undefined, WriteKind::Host);
}

fn warn(engine: &Engine, why: &str) {
    engine.log(LogLevel::Warning, "qml", format!("QML Rectangle: {why}"));
}

/// Why `v` is no gradient. Qt takes a `Gradient`, the number or the name
/// of a preset, or nothing; anything else it warns about and then reads as
/// `undefined`. There are no presets, so no number and no name is one.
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
        Value::Real(n) => format!("No such gradient preset '{}'", libm::trunc(*n)),
        Value::String(name) => format!("No such gradient preset '{name}'"),
        _ => "Unknown gradient type. Expected int, string, or Gradient".to_string(),
    })
}
