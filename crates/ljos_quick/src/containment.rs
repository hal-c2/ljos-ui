//! Whether a point is in an item: the one answer behind `Item.contains`
//! and `childAt`, the pointer, hover, drops and what a control counts as
//! pressed on it.
//!
//! An item without a `containmentMask` is its rectangle, or a `Shape` with
//! `Shape.FillContains` its paths. One with a mask is where its mask says,
//! inside its bounds or beyond them. What an item clips to is its
//! rectangle whatever its mask ([`in_bounds`]).

use ljos_engine::{Cx, Engine, LogLevel, MethodIndex, ObjectId, Value};
use ljos_render::kurbo::{Point, Vec2};

use crate::item::{Item, is_item, num};

/// How many masks of masks are followed: two items can be made each
/// other's mask, which never ends in a shape.
const MASKS: usize = 32;

/// Whether `point`, in `item`'s coordinates, is in `item`. Tracked.
pub(crate) fn contains(engine: &Engine, item: ObjectId, point: Point) -> bool {
    let (mut at, mut p) = (item, point);
    for _ in 0..MASKS {
        let Some(mask) = mask_of(engine, at) else {
            return own_shape(engine, at, p);
        };
        if !is_item(engine, mask) {
            return ask(engine, mask, p);
        }
        // Qt 6.11: a mask item is taken to lie in the masked item's
        // coordinates, moved by its `x` and `y` alone, wherever its parent
        // is and however it is turned or scaled.
        p -= Vec2::new(
            num(engine, mask, Item::X.index),
            num(engine, mask, Item::Y.index),
        );
        at = mask;
    }
    own_shape(engine, item, point)
}

/// [`contains`], untracked.
pub fn contains_point(engine: &Engine, item: ObjectId, local: Point) -> bool {
    engine.untrack(|| contains(engine, item, local))
}

/// Whether the pointer is over `item`, which it is `inside` the bounds of
/// or, for a masked item, may be beyond. `local` is where, in its
/// coordinates, asked for only when it matters: nearly every item is its
/// rectangle.
pub(crate) fn takes_pointer(
    engine: &Engine,
    item: ObjectId,
    inside: bool,
    local: impl FnOnce() -> Point,
) -> bool {
    engine.untrack(|| {
        if mask_of(engine, item).is_some() {
            return contains(engine, item, local());
        }
        inside && crate::shapes::takes_pointer(engine, item, local)
    })
}

/// Whether `p` is in the rectangle of an item: its left and top edges are,
/// its right and bottom ones are not.
pub(crate) fn in_bounds(engine: &Engine, item: ObjectId, p: Point) -> bool {
    let w = num(engine, item, Item::WIDTH.index);
    let h = num(engine, item, Item::HEIGHT.index);
    p.x >= 0.0 && p.y >= 0.0 && p.x < w && p.y < h
}

/// Whether the clips of the items `item` is in let the pointer through to
/// it at `pos`, in the scene: for who finds an item by itself, not from the
/// top down or in the frame, where the clips have been seen to. Untracked.
pub(crate) fn clips_let_through(engine: &Engine, item: ObjectId, pos: Point) -> bool {
    engine.untrack(|| {
        let mut cur = engine.visual_parent(item);
        // Bounded so a corrupt parent cycle cannot hang.
        for _ in 0..4096 {
            let Some(o) = cur.filter(|o| is_item(engine, *o)) else {
                return true;
            };
            if engine.read(o, Item::CLIP.index).to_boolean()
                && !in_bounds(engine, o, crate::scene::local_point(engine, o, pos))
            {
                return false;
            }
            cur = engine.visual_parent(o);
        }
        true
    })
}

/// What decides for `item`, none for itself. A mask that was destroyed is
/// none.
fn mask_of(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    engine
        .read(item, Item::CONTAINMENT_MASK.index)
        .as_object()
        .filter(|m| engine.is_alive(*m))
}

fn own_shape(engine: &Engine, item: ObjectId, p: Point) -> bool {
    crate::shapes::fill_contains(engine, item, p).unwrap_or_else(|| in_bounds(engine, item, p))
}

/// What the `contains` of a mask that is no item answers. One that throws
/// has said so and holds nothing.
fn ask(engine: &Engine, mask: ObjectId, p: Point) -> bool {
    let Some(method) = contains_method(engine, mask) else {
        return false;
    };
    match engine.invoke(mask, method, &[Value::point(p.x, p.y)]) {
        Ok(v) => v.to_boolean(),
        Err(err) => {
            engine.log(LogLevel::Warning, "qml", format!("containmentMask: {err}"));
            false
        }
    }
}

/// The function a mask is asked by: a `contains` of one parameter.
// Qt 6.11: only one declared to take a `point` will do, and only one
// declared to return a `bool` is believed. What a function declares is not
// kept until run time here, so one that declares neither works too.
fn contains_method(engine: &Engine, mask: ObjectId) -> Option<MethodIndex> {
    let meta = engine.meta_of(mask)?;
    let method = meta.method_index("contains")?;
    (meta.method(method)?.params.len() == 1).then_some(method)
}

/// `containmentMask` assigned: the item itself and an object that cannot be
/// asked are not taken, and leave the mask there was.
pub(crate) fn mask_written(cx: &Cx, mask: Option<ObjectId>) -> Option<Option<ObjectId>> {
    let (engine, item) = (cx.engine, cx.this);
    let Some(m) = mask.filter(|m| engine.is_alive(*m)) else {
        return Some(None);
    };
    if m == item {
        return None;
    }
    if is_item(engine, m) || contains_method(engine, m).is_some() {
        return Some(mask);
    }
    let at = engine.declared_at(item).unwrap_or_default();
    let ty = engine.warning_type_name(item, &crate::grab::native_name(engine, item));
    engine.log(
        LogLevel::Warning,
        "qml",
        format!(
            "{at}QML {ty}: QQuickItem: Object set as mask does not have an \
             invokable contains method, ignoring it."
        ),
    );
    None
}
