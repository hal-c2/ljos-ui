//! `Ljos.Layout`'s `Flow` on a device: the desktop's positioner
//! (`ljos_quick/src/positioners.rs`, `wrap`) with the same rules and the
//! same numbers.
//!
//! - Children sit side by side along the `flow`, and a child that does not
//!   fit in what is left of the line starts the next one, `spacing` past
//!   the thickest child of the line before. The first child of a line
//!   always stays on it.
//! - A Flow given no size along its flow (its width, or its height when it
//!   runs top to bottom, follows its implicit size) is one line.
//! - Right to left, each child is placed from the right edge of the Flow's
//!   width, as if the line ran from the left.
//! - A child whose own `visible` is false, or with no width or height,
//!   takes no room. A positioner never sizes a child; it takes its implicit
//!   size from what it placed.
//! - `populate`, `add` and `move` run for the children it places, and the
//!   attached `Positioner` tells each child where it stands
//!   ([`crate::positioner`]). `QtQuick` has the same `Flow`, as on the
//!   desktop, so a file that asks for `Positioner` finds both.
//!
//! The desktop lays a positioner out in its scene's polish pass; the
//! device's scene has none, so a Flow follows its inputs with an effect of
//! its own, as a `Row` does ([`crate::layout`]).
//!
//! Left out, as for the device's `Row` and `Column`: `LayoutMirroring`,
//! and the warning (and giving up) for a child anchored inside a Flow.

use alloc::vec::Vec;

use ljos_engine::{
    Cx, Engine, EngineError, LjosObject, LjosType, LogLevel, ObjectFlags, ObjectId, PropIndex,
    Value, WriteKind, ljos_impl,
};

use crate::EnumTable;
use crate::item::{Item, is_unset, num, size_follows_implicit};
use crate::layout::flow;
use crate::positioner;

/// `Qt.RightToLeft`.
const RIGHT_TO_LEFT: i32 = 1;

/// `Flow` (Ljos.Layout): children side by side, on a new line when the
/// next one does not fit.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Layout", name = "Flow", extends = Item, enums = flow_enums)]
pub struct Flow {
    #[ljos(base)]
    pub item: Item,
    /// [`flow`]: along a row first, or down a column.
    #[ljos(notify, enumeration = "Flow")]
    pub flow: i32,
    #[ljos(notify, enumeration = "Qt.LayoutDirection")]
    pub layout_direction: i32,
    /// `layoutDirection`: a device mirrors no layout.
    #[ljos(notify, readonly, enumeration = "Qt.LayoutDirection")]
    pub effective_layout_direction: i32,
    #[ljos(notify)]
    pub spacing: f64,
    #[ljos(notify, reset)]
    pub padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub left_padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub right_padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub top_padding: f64,
    #[ljos(notify, reset = ljos_engine::Reset::Follow(all_padding))]
    pub bottom_padding: f64,
    /// The transitions it runs for its children: `populate` for those it
    /// has when it is first laid out, `add` for one that joins later (made,
    /// or made visible), `move` for one it places somewhere else.
    #[ljos(notify)]
    pub populate: Option<ObjectId>,
    #[ljos(notify)]
    pub add: Option<ObjectId>,
    #[ljos(notify, rename = "move")]
    pub move_transition: Option<ObjectId>,
}

fn flow_enums() -> EnumTable {
    alloc::vec![(
        "Flow",
        alloc::vec![
            ("LeftToRight", i64::from(flow::LEFT_TO_RIGHT)),
            ("TopToBottom", i64::from(flow::TOP_TO_BOTTOM)),
        ],
    )]
}

fn all_padding(engine: &Engine, obj: ObjectId, _side: PropIndex) -> Value {
    engine.read(obj, Flow::PADDING.index)
}

#[ljos_impl]
impl Flow {
    /// Placed now, and again whenever an input changes.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let obj = cx.this;
        cx.engine.effect_in(obj, move |e| {
            track(e, obj);
            if let Err(err) = e.untrack(|| run(e, obj)) {
                e.log(
                    LogLevel::Warning,
                    "qml",
                    alloc::format!("a Flow is not laid out: {err}"),
                );
            }
        })?;
        Ok(())
    }

    /// `forceLayout()`: the children are placed now, so the script that
    /// asked reads the new places on its next line, with the sizes a change
    /// made just before gave them (#1628). When no input changed since they
    /// were placed there is nothing to do, and one a script moved stays
    /// where it is (#1648).
    #[ljos(invokable, name = "forceLayout")]
    fn force_layout(cx: &Cx) -> Result<(), EngineError> {
        let (e, obj) = (cx.engine, cx.this);
        crate::layout::up_to_date_within(e, obj);
        let followed = e
            .flags(obj)
            .is_some_and(|f| f.contains(ObjectFlags::COMPLETED));
        if followed && !e.is_frozen(obj) {
            // The effect made as it was completed places them, when due.
            e.run_due_effects(obj);
            return Ok(());
        }
        e.untrack(|| run(e, obj))
    }
}

fn children(e: &Engine, obj: ObjectId) -> Vec<ObjectId> {
    match e.read(obj, Item::CHILDREN.index) {
        Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
        _ => Vec::new(),
    }
}

fn top_to_bottom(e: &Engine, obj: ObjectId) -> bool {
    num(e, obj, Flow::FLOW.index) as i32 == flow::TOP_TO_BOTTOM
}

fn rtl(e: &Engine, obj: ObjectId) -> bool {
    num(e, obj, Flow::LAYOUT_DIRECTION.index) as i32 == RIGHT_TO_LEFT
}

/// Reads every input, as the desktop's polish effect does: inside the
/// Flow's effect this is the list of what places its children again.
fn track(e: &Engine, obj: ObjectId) {
    for p in [
        Flow::SPACING.index,
        Flow::PADDING.index,
        Flow::LEFT_PADDING.index,
        Flow::RIGHT_PADDING.index,
        Flow::TOP_PADDING.index,
        Flow::BOTTOM_PADDING.index,
        Flow::LAYOUT_DIRECTION.index,
    ] {
        e.read(obj, p);
    }
    // Its own size matters only where children wrap at it or are placed
    // from its far edge.
    let vertical = top_to_bottom(e, obj);
    size_follows_implicit(e, obj, !vertical);
    if vertical {
        e.read(obj, Item::HEIGHT.index);
    }
    if !vertical || rtl(e, obj) {
        e.read(obj, Item::WIDTH.index);
    }
    for c in children(e, obj) {
        e.read(c, Item::VISIBLE.index);
        e.read(c, Item::WIDTH.index);
        e.read(c, Item::HEIGHT.index);
    }
}

/// A side's padding: its own value once set, else `padding`.
fn side(e: &Engine, obj: ObjectId, p: PropIndex) -> f64 {
    if is_unset(e, obj, p) {
        num(e, obj, Flow::PADDING.index)
    } else {
        num(e, obj, p)
    }
}

/// Where a child goes, from the content's left and top edges as if the
/// Flow ran left to right, and its width.
struct Placed {
    id: ObjectId,
    x: f64,
    y: f64,
    w: f64,
}

/// The lines `kids` (each with its width and height) wrap into within
/// `limit` along the flow: the content's size, and each child's place.
fn wrap(
    kids: &[(ObjectId, f64, f64)],
    spacing: f64,
    limit: f64,
    top_to_bottom: bool,
) -> ((f64, f64), Vec<Placed>) {
    // `along` runs in the flow direction, `across` counts the lines.
    let (mut along, mut across) = (0.0f64, 0.0f64);
    let (mut thick, mut longest) = (0.0f64, 0.0f64);
    let mut first = true;
    let mut placed = Vec::with_capacity(kids.len());
    for &(id, w, h) in kids {
        let (len, breadth) = if top_to_bottom { (h, w) } else { (w, h) };
        if !first && along + len > limit {
            across += thick + spacing;
            along = 0.0;
            thick = 0.0;
        }
        first = false;
        let (x, y) = if top_to_bottom {
            (across, along)
        } else {
            (along, across)
        };
        placed.push(Placed { id, x, y, w });
        longest = longest.max(along + len);
        along += len + spacing;
        thick = thick.max(breadth);
    }
    let content = if top_to_bottom {
        (across + thick, longest)
    } else {
        (longest, across + thick)
    };
    (content, placed)
}

/// Writes a place or a size the Flow works out, unless it is there.
fn write(
    e: &Engine,
    obj: ObjectId,
    p: PropIndex,
    v: f64,
    how: WriteKind,
) -> Result<(), EngineError> {
    let v = Value::Real(v);
    // Reading first also runs a binding that was due, so that it does not
    // run after the write and take the place back.
    if e.untrack(|| e.read(obj, p)).change_equals(&v) {
        return Ok(());
    }
    e.write_internal(obj, p, v, how)
}

/// One pass: places the children and gives the Flow its implicit size.
fn run(e: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    let pad = [
        side(e, obj, Flow::LEFT_PADDING.index),
        side(e, obj, Flow::TOP_PADDING.index),
        side(e, obj, Flow::RIGHT_PADDING.index),
        side(e, obj, Flow::BOTTOM_PADDING.index),
    ];
    let spacing = num(e, obj, Flow::SPACING.index);
    let rtl = rtl(e, obj);
    let vertical = top_to_bottom(e, obj);
    let kids: Vec<(ObjectId, f64, f64)> = children(e, obj)
        .into_iter()
        .filter(|c| {
            e.is_alive(*c)
                && !e.inherits(*c, crate::repeater::Repeater::static_meta())
                && e.read(*c, Item::VISIBLE.index).to_boolean()
        })
        .map(|c| {
            (
                c,
                num(e, c, Item::WIDTH.index),
                num(e, c, Item::HEIGHT.index),
            )
        })
        .filter(|(_, w, h)| *w != 0.0 && *h != 0.0)
        .collect();
    let limit = if size_follows_implicit(e, obj, !vertical) {
        f64::INFINITY
    } else if vertical {
        num(e, obj, Item::HEIGHT.index) - pad[1] - pad[3]
    } else {
        num(e, obj, Item::WIDTH.index) - pad[0] - pad[2]
    };
    let (content, placed) = wrap(&kids, spacing, limit, vertical);
    let direction = if rtl { RIGHT_TO_LEFT } else { 0 };
    e.batch(|| -> Result<(), EngineError> {
        let effective = Flow::EFFECTIVE_LAYOUT_DIRECTION.index;
        if !e
            .untrack(|| e.read(obj, effective))
            .change_equals(&Value::Int(direction))
        {
            e.write_internal(obj, effective, Value::Int(direction), WriteKind::Imperative)?;
        }
        let implicit = [
            (Item::IMPLICIT_WIDTH.index, pad[0] + content.0 + pad[2]),
            (Item::IMPLICIT_HEIGHT.index, pad[1] + content.1 + pad[3]),
        ];
        for (p, v) in implicit {
            write(e, obj, p, v, WriteKind::Imperative)?;
        }
        // Right to left the children are placed from the right edge of the
        // Flow's width, which may follow the implicit width just set.
        let width = if rtl {
            num(e, obj, Item::WIDTH.index)
        } else {
            0.0
        };
        let transitions = positioner::transitions(
            e,
            obj,
            [
                Flow::POPULATE.index,
                Flow::ADD.index,
                Flow::MOVE_TRANSITION.index,
            ],
        );
        // A Flow keeps where it put each child, transitions or not, as the
        // desktop's does: one given a `move` later moves what it had placed.
        let mut pass = positioner::begin_pass(e, obj, Some(transitions.unwrap_or_default()));
        let done = placed.iter().enumerate().try_for_each(|(i, k)| {
            let x = if rtl {
                width - pad[2] - k.x - k.w
            } else {
                pad[0] + k.x
            };
            positioner::place_at(e, pass.as_mut(), k.id, i, [x, pad[1] + k.y], &|p, v| {
                write(e, k.id, p, v, WriteKind::Layout)
            })
        });
        positioner::end_pass(e, obj, pass, |id| placed.iter().any(|k| k.id == id));
        done?;
        let ids: Vec<ObjectId> = placed.iter().map(|k| k.id).collect();
        positioner::set_placed(e, obj, &ids);
        positioner::tell(e, &children(e, obj), &ids)
    })
}

/// Whether `obj` is a `Flow`, whose children the attached `Positioner`
/// tells.
pub(crate) fn is_flow(e: &Engine, obj: ObjectId) -> bool {
    e.inherits(obj, Flow::static_meta())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kid(w: f64, h: f64) -> (ObjectId, f64, f64) {
        (ObjectId::default(), w, h)
    }

    #[test]
    fn a_child_that_does_not_fit_starts_the_next_line_past_the_thickest() {
        let kids = [kid(30.0, 20.0), kid(26.0, 14.0), kid(24.0, 22.0)];
        let (content, placed) = wrap(&kids, 4.0, 70.0, false);
        let at: Vec<(f64, f64)> = placed.iter().map(|p| (p.x, p.y)).collect();
        assert_eq!(at, [(0.0, 0.0), (34.0, 0.0), (0.0, 24.0)]);
        assert_eq!(content, (60.0, 46.0));
    }

    #[test]
    fn the_first_child_of_a_line_stays_on_it_however_long() {
        let kids = [kid(90.0, 10.0), kid(10.0, 10.0)];
        let (_, placed) = wrap(&kids, 0.0, 50.0, false);
        let at: Vec<(f64, f64)> = placed.iter().map(|p| (p.x, p.y)).collect();
        assert_eq!(at, [(0.0, 0.0), (0.0, 10.0)]);
    }
}
