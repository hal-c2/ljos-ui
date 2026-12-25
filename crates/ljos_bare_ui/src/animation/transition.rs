//! `Transition` and the attached `ViewTransition` on a device, for what
//! arranges children: the transitions a `Row`, `Column`, `Grid` or `Flow`
//! runs for a child it places (`populate`, `add`, `move`), as the
//! desktop's (`ljos_quick/src/views/view_transition.rs`) runs them.
//!
//! A transition runs once per child it is for. Its animations move that
//! child: one of `x` or `y` that names no end of its own takes the child
//! to the place it was given, and the attached `ViewTransition` says
//! which child that is, its index and where it is going. Each child's run
//! is a timeline of its own, kept under the child, so several children
//! run the same transition at once; while it is on its way, a layout
//! pass that places the child at the same place leaves it to the run.
//!
//! A device has no states, so a `Transition` here is only ever run by
//! what arranges children: `from`, `to` and `reversible` hold what the
//! file wrote and choose nothing, and `running` stays false, as it does
//! on the desktop for an arrangement's transitions.

use alloc::string::String;
use alloc::vec::Vec;

use ljos_engine::{
    Atom, Engine, EngineError, LjosList, LjosObject, LjosType, MetaRef, ObjectId, Point, PropIndex,
    QtObject, Value, WriteKind,
};

use super::driver;
pub(crate) use super::driver::RunRef;
use super::timeline::{Change, Timed};
use super::types::is_a;
use crate::item::Item;

/// `Transition`: the animations run when what arranges children places
/// one.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Transition",
    extends = QtObject,
    default = "animations"
)]
pub struct Transition {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(list, nulls, holds = "Animation")]
    pub animations: LjosList,
    /// A transition that is not enabled places the child at once.
    #[ljos(notify)]
    pub enabled: bool,
    /// The states it leads from, as the desktop keeps them: a device has
    /// no states.
    #[ljos(notify)]
    pub from: Atom,
    #[ljos(notify)]
    pub to: Atom,
    #[ljos(notify)]
    pub reversible: bool,
    #[ljos(notify, readonly)]
    pub running: bool,
}

impl Default for Transition {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            animations: LjosList::new(),
            enabled: true,
            from: Atom::from("*"),
            to: Atom::from("*"),
            reversible: false,
            running: false,
        }
    }
}

/// `ViewTransition`, attached only: what a transition being run can ask
/// about the child it is running on.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "ViewTransition",
    attached = ViewTransitionAttached,
    uncreatable
)]
pub struct ViewTransition {}

/// What `ViewTransition.` attaches to a transition it is run as.
#[derive(Debug, LjosObject)]
#[ljos(name = "ViewTransitionAttached")]
pub struct ViewTransitionAttached {
    #[ljos(notify, readonly)]
    pub item: Option<ObjectId>,
    #[ljos(notify, readonly)]
    pub index: i32,
    #[ljos(notify, readonly)]
    pub destination: Point,
    #[ljos(notify, readonly)]
    pub target_items: Value,
    #[ljos(notify, readonly)]
    pub target_indexes: Value,
}

impl Default for ViewTransitionAttached {
    fn default() -> Self {
        Self {
            item: None,
            index: -1,
            destination: Point::default(),
            target_items: Value::list(Vec::new()),
            target_indexes: Value::list(Vec::new()),
        }
    }
}

/// The animations of `transition` that are still there.
fn animations(engine: &Engine, transition: ObjectId) -> Vec<ObjectId> {
    match engine.untrack(|| engine.read(transition, Transition::ANIMATIONS.index)) {
        Value::List(l) => l
            .iter()
            .filter_map(Value::as_object)
            .filter(|a| engine.is_alive(*a))
            .collect(),
        _ => Vec::new(),
    }
}

/// Puts on `transition` the `ViewTransition` of the run about to start on
/// `item`: the child, its index, where it goes, and (as an arrangement
/// places one child at a time) that child alone as the targets.
fn tell(e: &Engine, transition: ObjectId, item: ObjectId, index: i32, destination: [f64; 2]) {
    let Ok(att) = e.attached_object(
        transition,
        &MetaRef::Static(<ViewTransition as LjosType>::static_meta()),
    ) else {
        return;
    };
    let write = |p: PropIndex, v: Value| {
        let _ = e.write_internal(att, p, v, WriteKind::Imperative);
    };
    e.batch(|| {
        write(ViewTransitionAttached::ITEM.index, Value::Object(item));
        write(ViewTransitionAttached::INDEX.index, Value::Int(index));
        write(
            ViewTransitionAttached::DESTINATION.index,
            Value::point(destination[0], destination[1]),
        );
        write(
            ViewTransitionAttached::TARGET_ITEMS.index,
            Value::list(alloc::vec![Value::Object(item)]),
        );
        write(
            ViewTransitionAttached::TARGET_INDEXES.index,
            Value::list(alloc::vec![Value::Int(index)]),
        );
    });
}

/// The properties the animations in `anims` name, in the order first
/// named.
fn named_properties(e: &Engine, anims: &[ObjectId], out: &mut Vec<String>) {
    for anim in anims {
        for field in ["property", "properties"] {
            let said = e.untrack(|| e.read_by_name(*anim, field)).to_js_string();
            for name in said.as_str().split(',') {
                let name = name.trim();
                if !name.is_empty() && !out.iter().any(|n| n == name) {
                    out.push(String::from(name));
                }
            }
        }
        let children: Vec<ObjectId> = match e.untrack(|| e.read_by_name(*anim, "animations")) {
            Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
            _ => Vec::new(),
        };
        named_properties(e, &children, out);
    }
}

fn axis_prop(axis: usize) -> PropIndex {
    if axis == 0 {
        Item::X.index
    } else {
        Item::Y.index
    }
}

/// Runs `transition` on `item`, the `index`th child placed, towards
/// `destination`. The axes it does not move are given to `place` at once;
/// the ones it does move are left where they are for the run to take
/// from there. Returns which axes the run is moving: none when there was
/// nothing to run, and every axis has been placed then.
pub(crate) fn start(
    e: &Engine,
    transition: Option<ObjectId>,
    item: ObjectId,
    index: i32,
    destination: [f64; 2],
    place: &dyn Fn(PropIndex, f64) -> Result<(), EngineError>,
) -> Result<[bool; 2], EngineError> {
    let place_all = || -> Result<[bool; 2], EngineError> {
        place(Item::X.index, destination[0])?;
        place(Item::Y.index, destination[1])?;
        Ok([false; 2])
    };
    let Some(t) = transition.filter(|t| e.is_alive(*t) && is_a::<Transition>(e, *t)) else {
        return place_all();
    };
    let enabled = e
        .untrack(|| e.read(t, Transition::ENABLED.index))
        .to_boolean();
    let anims = if enabled {
        animations(e, t)
    } else {
        Vec::new()
    };
    if anims.is_empty() {
        return place_all();
    }
    tell(e, t, item, index, destination);
    let mut list: Vec<Change> = [0, 1]
        .into_iter()
        .map(|axis| Change {
            obj: item,
            prop: axis_prop(axis),
            to: Value::Real(destination[axis]),
        })
        .collect();
    // The other properties it animates (an opacity it fades a child in
    // with) change to the values they have: an animation that names one
    // takes it to the end the animation itself says.
    let mut names = Vec::new();
    named_properties(e, &anims, &mut names);
    for name in names {
        if name == "x" || name == "y" {
            continue;
        }
        if let Ok(prop) = e.property_index(item, &name) {
            list.push(Change {
                obj: item,
                prop,
                to: e.untrack(|| e.read(item, prop)),
            });
        }
    }
    let timeline = Timed::of_transition(e, &anims, list.into(), driver::reduced_motion(e));
    let mut moved: Vec<(ObjectId, PropIndex)> = Vec::new();
    timeline.moved(e, &mut moved);
    let going = [
        moved.contains(&(item, Item::X.index)),
        moved.contains(&(item, Item::Y.index)),
    ];
    for axis in [0, 1] {
        if !going[axis] {
            place(axis_prop(axis), destination[axis])?;
        }
    }
    driver::start_timeline(e, item, timeline, None);
    Ok(going)
}

/// Ends the run a transition has on `item`, where it is.
pub(crate) fn forget(e: &Engine, item: ObjectId) {
    driver::forget_driven(e, item);
}

/// The transition's run under way on `item`, for what started it to end
/// it later and leave alone one started since.
pub(crate) fn run_of(e: &Engine, item: ObjectId) -> Option<RunRef> {
    driver::run_of(e, item)
}

/// Whether a transition's run is under way on `item`.
pub(crate) fn is_moving(e: &Engine, item: ObjectId) -> bool {
    driver::has_run(e, item)
}
