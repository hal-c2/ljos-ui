//! What every arrangement of children shares on a device, as the
//! desktop's positioners (`ljos_quick/src/positioners.rs`) have it: the
//! `populate`, `add` and `move` transitions it runs for a child it places,
//! and the attached `Positioner` a `Flow` tells each child its place by.
//!
//! - `populate` runs for each child the first pass places, `add` for one a
//!   later pass places that the one before did not (made, or made
//!   visible), and `move` for one it places somewhere else. A child whose
//!   run is still taking it to the same place is left to it.
//! - The index a transition reads counts the children placed, in order.
//! - `Positioner.index` is the child's place among those a `Flow` placed,
//!   -1 for one it did not; `isFirstItem` and `isLastItem` say whether it
//!   is the first or the last. A child that asks after the pass is told
//!   where it stood then. A `Row`, `Column` or `Grid` of `Ljos.Layout` is an
//!   arrangement, not a positioner, and tells none, as on the desktop.
//!
//! What an arrangement remembers of its last pass is kept here, under it,
//! so that a pass knows which children arrived and which moved; it goes
//! when the arrangement does.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_engine::{
    Engine, EngineError, LjosObject, LjosType, MetaRef, ObjectId, PropIndex, Value, WriteKind,
};

use crate::FxHashMap;
use crate::animation::transition;
use crate::item::Item;

/// `Positioner` (QtQuick), attached only.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Positioner",
    attached = PositionerAttached,
    uncreatable
)]
pub struct Positioner {}

/// What `Positioner.` attaches to a child.
#[derive(Debug, LjosObject)]
#[ljos(name = "PositionerAttached")]
pub struct PositionerAttached {
    /// The child's place among the children placed; -1 when it is not.
    #[ljos(notify, readonly)]
    pub index: i32,
    #[ljos(notify, readonly)]
    pub is_first_item: bool,
    #[ljos(notify, readonly)]
    pub is_last_item: bool,
}

impl Default for PositionerAttached {
    fn default() -> Self {
        Self {
            index: -1,
            is_first_item: false,
            is_last_item: false,
        }
    }
}

/// Where the children of an arrangement were put, so that a pass knows
/// which arrived and which moved.
#[derive(Debug, Default)]
pub(crate) struct Moves {
    /// Where each child was put, as the pass last placed it.
    at: FxHashMap<ObjectId, [f64; 2]>,
    /// The first pass was done.
    populated: bool,
    /// Children a transition is moving, the place it takes them to, and
    /// the run, which ends when the child leaves.
    going: FxHashMap<ObjectId, ([f64; 2], transition::RunRef)>,
}

impl Moves {
    /// A pass of `obj` placed `kept` and nothing else: the first is done,
    /// and a child that left is new when it comes back. The run of one
    /// that left for another parent ends where it is, so that it writes
    /// nothing over where the new parent puts it; a run that parent began
    /// since is its own, and goes on.
    pub(crate) fn placed(&mut self, e: &Engine, obj: ObjectId, kept: impl Fn(ObjectId) -> bool) {
        self.populated = true;
        self.at.retain(|id, _| kept(*id));
        self.going.retain(|id, (_, run)| {
            let keep = kept(*id);
            if !keep && e.untrack(|| e.visual_parent(*id)) != Some(obj) {
                run.forget();
            }
            keep
        });
    }
}

/// `[populate, add, move]` as an arrangement has them.
pub(crate) type Transitions = [Option<ObjectId>; 3];

/// What each arrangement remembers (an engine extension): its moves and
/// the children its last pass placed.
#[derive(Default)]
struct Memory {
    of: RefCell<FxHashMap<ObjectId, Kept>>,
}

#[derive(Default)]
struct Kept {
    moves: Moves,
    placed: Vec<ObjectId>,
}

fn memory(e: &Engine) -> Rc<Memory> {
    e.extension::<Memory>()
}

/// Takes out what `obj` remembers of its moves, for a pass to work with
/// while its transitions run; [`put_moves`] puts it back.
fn take_moves(e: &Engine, obj: ObjectId) -> Moves {
    let m = memory(e);
    let mut of = m.of.borrow_mut();
    of.get_mut(&obj)
        .map(|k| core::mem::take(&mut k.moves))
        .unwrap_or_default()
}

/// Puts back the moves [`take_moves`] took out, after the pass.
fn put_moves(e: &Engine, obj: ObjectId, moves: Moves) {
    with_kept(e, obj, |k| k.moves = moves);
}

/// Keeps `placed` as the children `obj`'s last pass placed, in order. A
/// child placed before that left for a parent that is no positioner (as
/// `is_positioner` says) is told it is not placed; one that left for a
/// positioner is told by that one.
pub(crate) fn set_placed(
    e: &Engine,
    obj: ObjectId,
    placed: &[ObjectId],
    is_positioner: fn(&Engine, ObjectId) -> bool,
) -> Result<(), EngineError> {
    let mut left = Vec::new();
    with_kept(e, obj, |k| {
        left.extend(
            k.placed
                .iter()
                .copied()
                .filter(|c| e.untrack(|| e.visual_parent(*c)) != Some(obj)),
        );
        k.placed.clear();
        k.placed.extend_from_slice(placed);
    });
    let att = attacher();
    for c in left {
        if !e.is_alive(c) {
            continue;
        }
        if e.untrack(|| e.visual_parent(c))
            .is_some_and(|p| is_positioner(e, p))
        {
            continue;
        }
        if let Some(a) = e.existing_attached_object(c, &att) {
            tell_one(e, a, None, 0)?;
        }
    }
    Ok(())
}

fn with_kept(e: &Engine, obj: ObjectId, f: impl FnOnce(&mut Kept)) {
    let m = memory(e);
    let mut of = m.of.borrow_mut();
    if !of.contains_key(&obj) {
        // An arrangement that is gone remembers nothing: what it left is
        // let go when another one first remembers something.
        of.retain(|id, _| e.is_alive(*id));
    }
    f(of.entry(obj).or_default());
}

/// Sees to a child of an arrangement that is placed at `dest`, the
/// `index`th it places: `populate` on the first pass, `add` for one it
/// did not place before, `move` for one placed elsewhere (as `differs`
/// from where it was). True when the child is the transition's: the axes
/// it does not move were given to `place`. False when no transition is
/// for it, and the pass places it itself.
#[allow(clippy::too_many_arguments)]
fn arrive_at(
    e: &Engine,
    mem: &mut Moves,
    [populate, add, moved]: &Transitions,
    item: ObjectId,
    index: usize,
    dest: [f64; 2],
    differs: impl Fn([f64; 2]) -> bool,
    place: &dyn Fn(PropIndex, f64) -> Result<(), EngineError>,
) -> Result<bool, EngineError> {
    let before = mem.at.insert(item, dest);
    if transition::is_moving(e, item) {
        if mem.going.get(&item).is_some_and(|(to, _)| *to == dest) {
            return Ok(true);
        }
        transition::forget(e, item);
        mem.going.remove(&item);
    }
    let t = if !mem.populated {
        *populate
    } else {
        match before {
            None => *add,
            Some(b) if differs(b) => *moved,
            Some(_) => None,
        }
    };
    let Some(t) = t else { return Ok(false) };
    let index = i32::try_from(index).unwrap_or(i32::MAX);
    transition::start(e, Some(t), item, index, dest, place)?;
    // A run that moves neither axis (an `add` that fades in) is left to
    // finish too, by a pass that places the child where it was.
    if let Some(run) = transition::run_of(e, item) {
        mem.going.insert(item, (dest, run));
    }
    Ok(true)
}

/// A pass of `obj` that has `transitions`: what it remembers, taken out
/// for the pass ([`end_pass`] puts it back). `None` for one without
/// transitions, which places its children without keeping where.
pub(crate) fn begin_pass(
    e: &Engine,
    obj: ObjectId,
    transitions: Option<Transitions>,
) -> Option<(Moves, Transitions)> {
    transitions.map(|ts| (take_moves(e, obj), ts))
}

/// Ends a pass [`begin_pass`] began, which placed what `kept` says.
pub(crate) fn end_pass(
    e: &Engine,
    obj: ObjectId,
    pass: Option<(Moves, Transitions)>,
    kept: impl Fn(ObjectId) -> bool,
) {
    if let Some((mut moves, _)) = pass {
        moves.placed(e, obj, kept);
        put_moves(e, obj, moves);
    }
}

/// Puts `c`, the `index`th child a pass places, at `at`: through the
/// transition that is for it, if there is one, and else as `place` does.
pub(crate) fn place_at(
    e: &Engine,
    pass: Option<&mut (Moves, Transitions)>,
    c: ObjectId,
    index: usize,
    at: [f64; 2],
    place: &dyn Fn(PropIndex, f64) -> Result<(), EngineError>,
) -> Result<(), EngineError> {
    if let Some((mem, ts)) = pass
        && arrive_at(e, mem, ts, c, index, at, |was| was != at, place)?
    {
        return Ok(());
    }
    place(Item::X.index, at[0])?;
    place(Item::Y.index, at[1])
}

/// `[populate, add, move]` as `obj` has them at `props`, or `None` when it
/// has none: most have none.
pub(crate) fn transitions(e: &Engine, obj: ObjectId, props: [PropIndex; 3]) -> Option<Transitions> {
    let all = props.map(|p| e.untrack(|| e.read(obj, p)).as_object());
    all.iter().any(Option::is_some).then_some(all)
}

fn attacher() -> MetaRef {
    MetaRef::Static(Positioner::static_meta())
}

/// Tells every child of `children` that asked (`Positioner.index`) where
/// it stands among `placed`.
pub(crate) fn tell(
    e: &Engine,
    children: &[ObjectId],
    placed: &[ObjectId],
) -> Result<(), EngineError> {
    let att = attacher();
    for c in children {
        let Some(a) = e.existing_attached_object(*c, &att) else {
            continue;
        };
        let at = placed.iter().position(|p| p == c);
        tell_one(e, a, at, placed.len())?;
    }
    Ok(())
}

fn write_computed(e: &Engine, obj: ObjectId, p: PropIndex, v: Value) -> Result<(), EngineError> {
    if e.untrack(|| e.read(obj, p)).change_equals(&v) {
        return Ok(());
    }
    e.write_internal(obj, p, v, WriteKind::Imperative)
}

/// Writes the place `at` of `count` into the `Positioner` object `a`.
fn tell_one(e: &Engine, a: ObjectId, at: Option<usize>, count: usize) -> Result<(), EngineError> {
    let index = at.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1);
    write_computed(e, a, PositionerAttached::INDEX.index, Value::Int(index))?;
    write_computed(
        e,
        a,
        PositionerAttached::IS_FIRST_ITEM.index,
        Value::Bool(at == Some(0)),
    )?;
    write_computed(
        e,
        a,
        PositionerAttached::IS_LAST_ITEM.index,
        Value::Bool(at.is_some_and(|i| i + 1 == count)),
    )
}

/// Registers `Positioner` under `QtQuick`, as the desktop has it, and
/// tells a child that gets its `Positioner` object after its positioner
/// ran where it stood then. `is_positioner` says which parents tell.
pub(crate) fn register(e: &Engine, is_positioner: fn(&Engine, ObjectId) -> bool) {
    // `module!` expands to `vec![…]`.
    use alloc::vec;
    e.register_module(ljos_engine::module!("QtQuick" 2.0 => [Positioner]));
    e.on_attached_created_of::<PositionerAttached>(move |e, item, att| {
        if let Some(parent) = e.untrack(|| e.visual_parent(item))
            && is_positioner(e, parent)
        {
            let place = {
                let m = memory(e);
                let of = m.of.borrow();
                of.get(&parent)
                    .map(|k| (k.placed.iter().position(|c| *c == item), k.placed.len()))
            };
            if let Some((at, count)) = place {
                // The values stay the defaults, which say "not
                // positioned", if this fails.
                let _ = e.untrack(|| tell_one(e, att, at, count));
            }
        }
        true
    });
}
