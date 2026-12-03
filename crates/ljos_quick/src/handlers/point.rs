//! `PointHandler`: follows one pointer that presses its item, without
//! taking it from anything.
//!
//! What it tells and in which order was read on qml6 (`features/input/
//! point-handler.feature`): at the press it grabs, becomes active, says
//! its translation (zero, said all the same) and then its point; at the
//! release it lets go and empties its point but keeps the translation.

use ljos_engine::{Cx, Engine, EngineError, LjosObject, ObjectId, Vector2d, ljos_impl};
use ljos_render::kurbo;

use super::{
    PointValues, PointerHandler, emit, put, put_point, set_active, vector_value, write_point,
};
use crate::input::{HandlerPoint, PointerEvent};

/// `PointHandler` (QtQuick).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "PointHandler", extends = PointerHandler)]
pub struct PointHandler {
    #[ljos(base)]
    pub handler: PointerHandler,
    /// The pointer that presses the handler; empty, `id` -1, without one.
    #[ljos(group)]
    pub point: HandlerPoint,
    /// How far the pointer moved since the press. Says so with
    /// `translationChanged`, also when it stays the same.
    #[ljos(readonly)]
    pub translation: Vector2d,
}

#[ljos_impl]
impl PointHandler {
    #[ljos(signal, name = "pointChanged")]
    fn point_changed();
    #[ljos(signal, name = "translationChanged")]
    fn translation_changed();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        super::completed(cx)
    }
}

fn translate(engine: &Engine, h: ObjectId, d: kurbo::Vec2) {
    put(engine, h, PointHandler::TRANSLATION.index, vector_value(d));
    emit(engine, h, "translationChanged", &[]);
}

pub(super) fn pressed(engine: &Engine, h: ObjectId, ev: &PointerEvent) {
    // The point is the press's by the time it becomes active, as in Qt,
    // though it says so after.
    let changed = write_point(engine, h, "point", &PointValues::of(engine, h, ev, ev.pos));
    set_active(engine, h, true);
    translate(engine, h, kurbo::Vec2::ZERO);
    if changed {
        emit(engine, h, "pointChanged", &[]);
    }
}

pub(super) fn moved(engine: &Engine, h: ObjectId, ev: &PointerEvent, press: kurbo::Point) {
    translate(engine, h, ev.pos - press);
    put_point(engine, h, "point", &PointValues::of(engine, h, ev, press));
}

pub(super) fn released(engine: &Engine, h: ObjectId, ev: &PointerEvent) {
    set_active(engine, h, false);
    let press = super::grabs(engine).press.get();
    translate(engine, h, ev.pos - press);
    put_point(engine, h, "point", &PointValues::empty());
}

pub(super) fn canceled(engine: &Engine, h: ObjectId) {
    set_active(engine, h, false);
    put_point(engine, h, "point", &PointValues::empty());
}
