//! `ViewTransition` and the transitions a view runs for its rows: those
//! that come and go, move or are pushed aside
//! (doc.qt.io/qt-6/qml-qtquick-viewtransition.html).
//!
//! A view transition runs once per item it is for. Its animations move
//! that item: an animation of `x` or `y` that names no end of its own
//! takes the item to where the view has put its row, and the attached
//! `ViewTransition` of the transition says which item that is, where it
//! is going, and which rows the change that brought this about was
//! about. Each item's run is a timeline of its own, started under the
//! item, so a hundred displaced items run the same transition at once;
//! while a run is on its way the layout pass leaves the item to it.
//! When nothing runs, nothing asks for a frame.

use ljos_engine::{Engine, LjosObject, MetaRef, ObjectId, Point, PropIndex, QtObject, Value};

use super::state::{OnWay, SharedTargets, ViewState};
use super::{ItemView, pass, state_of, warn};
use crate::animation::driver;
use crate::animation::timeline::{Change, ChangeKind, Changes, Timed};
use crate::animation::transition::{self, Passage, Transition};
use crate::flickable::{X, Y};
use crate::item::{Item, is_a, write_computed, write_placed};
use crate::named::Named;
use crate::states::place::{Place, place_of};

/// `ViewTransition` (QtQuick), attached only: what a transition a view
/// runs can ask about the item it is running on.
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
    #[ljos(base)]
    pub object: QtObject,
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
            object: QtObject::default(),
            item: None,
            index: -1,
            destination: Point::default(),
            target_items: Value::list(Vec::new()),
            target_indexes: Value::list(Vec::new()),
        }
    }
}

/// Puts on `transition` the `ViewTransition` of the run of it that is
/// about to start on `item`.
pub(crate) fn tell(
    e: &Engine,
    transition: ObjectId,
    item: ObjectId,
    index: i32,
    destination: [f64; 2],
    targets: &SharedTargets,
) {
    let Ok(att) = e.attached_object(
        transition,
        &MetaRef::Static(<ViewTransition as ljos_engine::LjosType>::static_meta()),
    ) else {
        return;
    };
    let write = |p: PropIndex, v: Value| warn(e, "ViewTransition", write_computed(e, att, p, v));
    e.batch(|| {
        write(ViewTransitionAttached::ITEM.index, Value::Object(item));
        write(ViewTransitionAttached::INDEX.index, Value::Int(index));
        write(
            ViewTransitionAttached::DESTINATION.index,
            Value::point(destination[X], destination[Y]),
        );
        write(
            ViewTransitionAttached::TARGET_ITEMS.index,
            Value::list(targets.items.iter().copied().map(Value::Object).collect()),
        );
        write(
            ViewTransitionAttached::TARGET_INDEXES.index,
            Value::list(targets.indexes.iter().copied().map(Value::Int).collect()),
        );
    });
}

/// The properties the animations in `anims` name, in the order first
/// named: a transition may name the same one in every animation it holds.
fn named_properties(e: &Engine, anims: &[ObjectId], out: &mut Vec<String>) {
    for anim in anims {
        for field in ["property", "properties"] {
            let said = e.read_by_name(*anim, field).to_js_string();
            for name in said.split(',') {
                let name = name.trim();
                if !name.is_empty() && !out.iter().any(|n| n == name) {
                    out.push(name.to_owned());
                }
            }
        }
        let children: Vec<ObjectId> = match e.read_by_name(*anim, "animations") {
            Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
            _ => Vec::new(),
        };
        named_properties(e, &children, out);
    }
}

fn axis_prop(axis: usize) -> PropIndex {
    if axis == X {
        Item::X.index
    } else {
        Item::Y.index
    }
}

fn place(e: &Engine, item: ObjectId, axis: usize, at: f64) {
    warn(
        e,
        "place",
        write_placed(e, item, axis_prop(axis), Value::Real(at)),
    );
}

/// Runs `transition` on `item` towards the place the view has for its
/// row, `destination` in content coordinates, in place of the run it is
/// on. The axes the transition does not move are written at once and the
/// item is where it belongs on them before this returns; the ones it does
/// move are left where they are for the animation to take from there.
/// With nothing to run every axis is written.
pub(crate) fn start(
    e: &Engine,
    view: ObjectId,
    transition: Option<ObjectId>,
    item: ObjectId,
    index: i32,
    destination: [f64; 2],
    targets: SharedTargets,
) {
    forget(e, view, item);
    let transition = transition.filter(|t| e.is_alive(*t) && is_a::<Transition>(e, *t));
    let anims = transition.map_or_else(Vec::new, |t| transition::to_run(e, t));
    let Some(t) = transition.filter(|_| !anims.is_empty()) else {
        place(e, item, X, destination[X]);
        place(e, item, Y, destination[Y]);
        return;
    };
    tell(e, t, item, index, destination, &targets);
    let mut list: Vec<Change> = [X, Y]
        .into_iter()
        .map(|axis| Change {
            at: Place::of(item, axis_prop(axis)),
            to: Value::Real(destination[axis]),
            kind: ChangeKind::Property,
        })
        .collect();
    // The other properties a transition animates (an opacity it fades
    // displaced items with) are changes to the values they have: the
    // timeline then takes an animation that names one to the end the
    // animation itself says.
    let mut names = Vec::new();
    named_properties(e, &anims, &mut names);
    for name in names {
        if name == "x" || name == "y" {
            continue;
        }
        if let Some(at) = place_of(e, &Named::on(e, item, item, &name))
            && let Some(to) = at.shown(e)
        {
            let kind = ChangeKind::Property;
            list.push(Change { at, to, kind });
        }
    }
    let changes = Changes {
        list,
        reversed: false,
        ..Changes::default()
    };
    let timeline = Timed::of_transition(e, &anims, &changes);
    let going = axes_of(&timeline, item);
    for axis in [X, Y] {
        if !going[axis] {
            place(e, item, axis, destination[axis]);
        }
    }
    take(e, view, item, going, destination, false);
    transition::run_beside(e, t, item, timeline.into(), move |e| {
        arrived(e, view, item);
    });
}

/// Runs `transition` on `item`, a delegate of `view` that is where the
/// view has it: a row that arrives, or one that left on its way out. It
/// is told `index` and `targets`, and `done` is called at the end of the
/// run, whatever ends it but the end of `item`. False, and `done` is not
/// called, when there is nothing to run.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_through(
    e: &Engine,
    view: ObjectId,
    transition: Option<ObjectId>,
    item: ObjectId,
    index: i32,
    passage: Passage,
    targets: &SharedTargets,
    done: impl Fn(&Engine) + 'static,
) -> bool {
    let Some(t) = transition.filter(|t| e.is_alive(*t) && is_a::<Transition>(e, *t)) else {
        return false;
    };
    let anims = transition::to_run(e, t);
    if anims.is_empty() {
        return false;
    }
    forget(e, view, item);
    let at = [Item::X.index, Item::Y.index].map(|p| pass::rd(e, item, p));
    tell(e, t, item, index, at, targets);
    let ready = transition::passage_to(e, &anims, item, passage, Some(at));
    if matches!(passage, Passage::Enter) {
        take(e, view, item, axes_of(&ready.timeline, item), at, true);
    }
    transition::run_beside(e, t, item, ready, move |e| {
        arrived(e, view, item);
        done(e);
    });
    true
}

/// The axes `timeline` moves `item` on.
fn axes_of(timeline: &Timed, item: ObjectId) -> [bool; 2] {
    let mut moved: Vec<Place> = Vec::new();
    timeline.moved(&mut moved);
    [X, Y].map(|axis| moved.contains(&Place::of(item, axis_prop(axis))))
}

/// Leaves `item` to the run that begins on it, on the axes it moves.
fn take(
    e: &Engine,
    view: ObjectId,
    item: ObjectId,
    going: [bool; 2],
    destination: [f64; 2],
    arriving: bool,
) {
    if going == [false; 2] {
        return;
    }
    if let Some(st) = state_of(e, view) {
        let way = OnWay {
            to: [X, Y].map(|axis| going[axis].then_some(destination[axis])),
            arriving,
            elsewhere: [false; 2],
        };
        st.vt_places.borrow_mut().insert(item, way);
    }
}

/// The run on `item` is over: the view puts it again, and does so now on
/// an axis where its place changed on the way.
fn arrived(e: &Engine, view: ObjectId, item: ObjectId) {
    let Some(st) = state_of(e, view) else {
        return;
    };
    let way = st.vt_places.borrow_mut().remove(&item);
    let Some(way) = way.filter(|_| e.is_alive(item)) else {
        return;
    };
    for axis in [X, Y] {
        if let Some(to) = way.to[axis].filter(|_| way.elsewhere[axis]) {
            place(e, item, axis, to);
        }
    }
}

/// Ends the run on `item`, where it is.
pub(crate) fn forget(e: &Engine, view: ObjectId, item: ObjectId) {
    // First, so that its end puts the item nowhere.
    if let Some(st) = state_of(e, view) {
        st.vt_places.borrow_mut().remove(&item);
    }
    if !transition::end_passage(e, item) {
        driver::forget_driven(e, item);
    }
}

/// Ends the run on an `item` that is being destroyed.
pub(crate) fn drop_run(e: &Engine, st: &ViewState, item: ObjectId) {
    st.vt_places.borrow_mut().remove(&item);
    transition::drop_passage(e, item);
    driver::forget_driven(e, item);
}

/// Whether `item`, on its `way`, is left to its transition by a pass that
/// has it at `dest`; else the pass puts it there. `rows_changed` when the
/// pass lays out a change of the rows, none of whose transitions took the
/// item.
///
/// Qt 6.11: a row that arrives and is pushed aside on its way, by a
/// change that has no transition for that, is at its place at once. What
/// else its transition does goes on (Qt drops it, and leaves a row that
/// faded in half faded). Without a change of rows, when a row before it
/// grew, it goes on and is put at its place in the end (Qt leaves it
/// where its transition ended).
pub(crate) fn stays(
    e: &Engine,
    view: ObjectId,
    st: &ViewState,
    item: ObjectId,
    way: OnWay,
    dest: [f64; 2],
    rows_changed: bool,
) -> bool {
    let other = [X, Y].map(|axis| way.to[axis].is_some_and(|to| to != dest[axis]));
    if other == [false; 2] {
        return true;
    }
    if !way.arriving {
        forget(e, view, item);
        return false;
    }
    if !rows_changed {
        if let Some(way) = st.vt_places.borrow_mut().get_mut(&item) {
            for axis in [X, Y] {
                if other[axis] {
                    way.to[axis] = Some(dest[axis]);
                    way.elsewhere[axis] = true;
                }
            }
        }
        return true;
    }
    st.vt_places.borrow_mut().remove(&item);
    let goes_on = [X, Y].map(|axis| driver::let_go(e, item, item, axis_prop(axis)));
    if goes_on != [true; 2] {
        forget(e, view, item);
    }
    false
}

/// Ends `run`, one begun on `item`, as [`forget`] does, unless
/// another began on `item` since.
pub(crate) fn forget_run(e: &Engine, item: ObjectId, run: &driver::RunRef) {
    transition::end_passage_run(e, item, run);
}

/// Whether the view has a transition that takes a row from where the
/// last pass put it ([`transition_for`]): without one, no pass needs to
/// keep where its rows were.
pub(crate) fn moves_rows(e: &Engine, view: ObjectId) -> bool {
    [
        ItemView::MOVE_TRANSITION,
        ItemView::MOVE_DISPLACED,
        ItemView::ADD_DISPLACED,
        ItemView::REMOVE_DISPLACED,
        ItemView::DISPLACED,
    ]
    .into_iter()
    .any(|p| e.get(view, p).ok().flatten().is_some())
}

/// The transition of `view` for an item pushed aside by `kind`, or that
/// moved itself: the one named for the change, the plain displaced one
/// when there is none of that name.
pub(crate) fn transition_for(
    e: &Engine,
    view: ObjectId,
    kind: super::state::OpKind,
    target: bool,
) -> Option<ObjectId> {
    use super::state::OpKind;
    let get = |p: ljos_engine::Prop<Option<ObjectId>>| e.get(view, p).ok().flatten();
    let displaced = |specific: Option<ObjectId>| specific.or_else(|| get(ItemView::DISPLACED));
    match (kind, target) {
        (OpKind::Move, true) => get(ItemView::MOVE_TRANSITION),
        (OpKind::Move, false) => displaced(get(ItemView::MOVE_DISPLACED)),
        (OpKind::Add, false) => displaced(get(ItemView::ADD_DISPLACED)),
        (OpKind::Remove, false) => displaced(get(ItemView::REMOVE_DISPLACED)),
        _ => None,
    }
}
