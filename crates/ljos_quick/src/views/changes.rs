//! What a view does when the engine tells it something about its rows: a
//! delegate was allocated or is ready, rows came, went or moved.
//!
//! The view keeps what the user sees where it is. The anchor of the
//! layout is a row and a place; rows that arrive before that row push its
//! number up and leave its place alone, so the content grows upwards (the
//! origin moves) and nothing in sight jumps. qml6 does the same.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_engine::{Engine, ModelChange, ObjectId, Value, ViewHost};
use rustc_hash::{FxHashMap, FxHashSet};

use super::state::{Departed, FirstLine, OpKind, PendingOp, SharedTargets, Targets, ViewState};
use super::view_transition::run_through;
use super::{
    ItemView, Part, ViewAttached, attached_of, enrol, pass, put, stack, state_of, strike, warn,
};
use crate::animation::{Passage, Transition, transition};
use crate::flickable;
use crate::item::{Item, is_a, is_item, write_computed};
use crate::tree;

/// How many rows that arrived are remembered until the next layout tells
/// those that got a delegate: a model that grows by a million rows has
/// none of them in sight but the first few.
const MAX_ADDED: usize = 4096;

/// The views told of delegates that are ready while the scene runs its
/// creation jobs: each lays its rows out once when the jobs stop, not
/// once a delegate.
#[derive(Default)]
struct Incubating {
    open: Cell<bool>,
    due: RefCell<Vec<ObjectId>>,
}

/// The delegates of every view whose rows left the model and that wait for
/// the view's next layout, each with the view if that showed it: its
/// `remove` transition may show the delegate out. One that `delayRemove`
/// holds is not here. A row that left is never pooled, so each of them goes.
#[derive(Default)]
struct Leaving(RefCell<FxHashMap<ObjectId, Option<ObjectId>>>);

/// Whether `object` is the delegate of a row that left its view's model
/// and goes at the view's next layout. Code that would tie something to it
/// now, past its going, can ask.
///
/// One that `delayRemove` holds or a `remove` transition shows out stays
/// for as long as that takes: it is not going yet. Which it is, is worked
/// out as it is asked: until the layout, a transition can still be turned
/// on or off, or be another.
pub fn view_delegate_leaving(e: &Engine, object: ObjectId) -> bool {
    let waits = e.extension::<Leaving>().0.borrow().get(&object).copied();
    match waits {
        Some(Some(view)) => !shows_out(e, view, object),
        Some(None) => true,
        None => false,
    }
}

fn done_leaving(e: &Engine, object: ObjectId) {
    e.extension::<Leaving>().0.borrow_mut().remove(&object);
}

/// The scene starts running creation jobs.
pub(crate) fn incubation_begins(e: &Engine) {
    e.extension::<Incubating>().open.set(true);
}

/// The scene stops running creation jobs: the views whose delegates were
/// made lay their rows out, before the frame shows them.
pub(crate) fn incubation_ends(e: &Engine) {
    let inc = e.extension::<Incubating>();
    inc.open.set(false);
    let due = std::mem::take(&mut *inc.due.borrow_mut());
    for view in due {
        pass::refresh(e, view);
    }
}

/// The views that laid their rows out while the scene was laying its
/// items out, and so did not take the lengths of delegates still being
/// laid out (see `Fill::lay_row`).
#[derive(Default)]
struct Polishing(RefCell<Vec<ObjectId>>);

pub(crate) fn polished_later(e: &Engine, view: ObjectId) {
    let due = e.extension::<Polishing>();
    let mut due = due.0.borrow_mut();
    if !due.contains(&view) {
        due.push(view);
    }
}

/// Lays out the rows of a view whose model changed, unless something has
/// since: whether it did.
pub(crate) type LayOut = fn(&Engine, ObjectId) -> bool;

/// The views of every kind whose model changed since they last laid their
/// rows out.
#[derive(Default)]
struct Changed(RefCell<Vec<(ObjectId, LayOut)>>);

/// The model of `view` changed: its rows are laid out when the scene is
/// next polished, once for all that changes until then, as in qml6.
pub(crate) fn lay_out_later(e: &Engine, view: ObjectId, st: &ViewState) {
    when_polished(e, view, &st.due, |e, view| {
        let due = state_of(e, view).is_some_and(|st| st.due.get());
        if due {
            pass::refresh(e, view);
        }
        due
    });
}

/// Has the scene call `lay` for `view` when it is next polished. `due`
/// says that it will, and that the layout is still to come: whatever lays
/// the rows out clears it.
pub(crate) fn when_polished(e: &Engine, view: ObjectId, due: &Cell<bool>, lay: LayOut) {
    if due.replace(true) {
        return;
    }
    e.extension::<Changed>().0.borrow_mut().push((view, lay));
    e.request_wake();
}

/// Where the row `row` is once `count` rows moved `from` one place `to`
/// another, which counts the rows without those that moved.
pub(crate) fn row_after_move(row: i64, from: usize, to: usize, count: usize) -> i64 {
    let (from, to, count) = (from as i64, to as i64, count as i64);
    if (from..from + count).contains(&row) {
        return to + row - from;
    }
    let without = if row < from { row } else { row - count };
    if without < to {
        without
    } else {
        without + count
    }
}

/// The scene has laid its items out: the views that waited for that lay
/// their rows out with the lengths the delegates have now, and those whose
/// model changed lay out what it has now. Whether one did. The tables that
/// changed say so.
pub(crate) fn polish_ends(e: &Engine) -> bool {
    let changed = std::mem::take(&mut *e.extension::<Changed>().0.borrow_mut());
    let measured = std::mem::take(&mut *e.extension::<Polishing>().0.borrow_mut());
    let mut laid = false;
    for view in measured {
        if e.is_alive(view) {
            pass::refresh(e, view);
            laid = true;
        }
    }
    for (view, lay) in changed {
        // One above, or one a method laid out at once since, is not due.
        if e.is_alive(view) {
            laid |= lay(e, view);
        }
    }
    super::table::told::polish_ends(e);
    laid
}

/// What the engine's delegates call on a view.
pub(crate) struct Host(pub ObjectId);

impl ViewHost for Host {
    fn refuses(&self, e: &Engine, object: ObjectId) -> Option<&'static str> {
        (!is_item(e, object)).then_some("Item")
    }

    fn allocated(&self, e: &Engine, _: usize, object: ObjectId) {
        let view = self.0;
        let Some(content) = flickable::content_item(e, view) else {
            return;
        };
        enrol(e, object, view, Part::Row);
        // Not drawn where it is until the view puts it somewhere.
        super::cull::unplaced(e, object, true);
        // Before the delegate's bindings run, so `parent` and
        // `ListView.view` read right in them.
        e.batch(|| {
            warn(e, "parent", tree::set_parent_item(e, object, Some(content)));
            stack(e, object, 1.0);
            // An item that was there before the view took it (a row of an
            // `ObjectModel`) may have asked for its view already.
            if let Some(att) = attached_of(e, view, object) {
                let v = Value::Object(view);
                warn(
                    e,
                    "attach",
                    write_computed(e, att, ViewAttached::VIEW.index, v),
                );
            }
        });
    }

    fn ready(&self, e: &Engine, _: usize, object: ObjectId) {
        // A row the incubator made has not been laid out either: it is
        // measured after a polish. It is not waited for, as rows after it
        // may be being made already.
        if let Some(st) = state_of(e, self.0) {
            st.fresh
                .borrow_mut()
                .insert(object, crate::scene::polishes());
        }
        let inc = e.extension::<Incubating>();
        if inc.open.get() {
            let mut due = inc.due.borrow_mut();
            if !due.contains(&self.0) {
                due.push(self.0);
            }
        } else {
            pass::refresh(e, self.0);
        }
    }

    fn again(&self, e: &Engine, _: usize) {
        // Laid out again, which asks for the rows it shows.
        let inc = e.extension::<Incubating>();
        if inc.open.get() {
            let mut due = inc.due.borrow_mut();
            if !due.contains(&self.0) {
                due.push(self.0);
            }
        } else {
            pass::refresh(e, self.0);
        }
    }

    fn destroying(&self, e: &Engine, object: ObjectId) {
        let view = self.0;
        strike(e, object);
        // Out of the tree now; the object itself goes at the next frame.
        if e.is_alive(object) && is_item(e, object) {
            let _ = tree::set_parent_item(e, object, None);
        }
        done_leaving(e, object);
        super::cull::unplaced(e, object, false);
        let Some(st) = state_of(e, view) else {
            return;
        };
        st.leaving.borrow_mut().retain(|o| *o != object);
        st.removing.borrow_mut().retain(|r| r.object != object);
        if let Some((_, told)) = st.removed.borrow_mut().as_mut() {
            told.retain(|r| r.object != object);
        }
        if st.hidden.borrow_mut().remove(&object) {
            super::cull::pool(e, object, false);
        }
        if st.current.get() == Some(object) {
            st.current.set(None);
        }
        super::view_transition::drop_run(e, &st, object);
    }

    fn changed(&self, e: &Engine, change: &ModelChange, gone: &[(usize, ObjectId)]) {
        let view = self.0;
        let Some(st) = state_of(e, view) else {
            return;
        };
        let Some(d) = st.delegates() else {
            return;
        };
        // Before the first layout there is nothing to keep in place.
        let laid_out = st.seen_index.get().is_some();
        let current = pass::current_row(e, view, &st);
        let rows = d.count() as i64;
        let (line, top) = st.anchor.get();
        let seen = seen_going(e, view, &st, gone);
        match *change {
            // Rows are about to change, or the roles did on the way to a
            // change of rows: the notice of that change is what the view
            // acts on, when its rows and the model's are the same again.
            ModelChange::RowsAboutToBeInserted { .. } => {
                return lay_out_other_change(e, view, &st, OpKind::Add);
            }
            ModelChange::RowsAboutToBeRemoved { .. } => {
                return lay_out_other_change(e, view, &st, OpKind::Remove);
            }
            ModelChange::RolesChanged => return,
            ModelChange::RowsInserted { first, count } => {
                // A row that arrives exactly where the view starts is the
                // first one shown; rows before that push the view's rows
                // on without moving them (both observed on qml6).
                if st.grid.get() {
                    follow_first_line(&st, |l| l.insert(first, count));
                } else if first < line {
                    st.anchor.set((line + count, top));
                }
                // Rows that arrive in a model with none move no current
                // row: there was none, whatever number it was given. One
                // the view would choose itself is the first of them, and
                // rows that come before it later move it (qml6).
                if laid_out && rows == count as i64 {
                    if current < 0 && !st.cleared.get() {
                        st.auto_index.set(true);
                        move_current_later(&st, 0);
                    }
                } else if laid_out && current >= first as i64 {
                    move_current_later(&st, current + count as i64);
                }
                let mut keys = Vec::new();
                let mut added = st.added.borrow_mut();
                for row in first..first.saturating_add(count) {
                    if added.len() >= MAX_ADDED {
                        break;
                    }
                    if let Some(k) = d.key_at(row) {
                        added.insert(k);
                        keys.push(k);
                    }
                }
                drop(added);
                let mut pending = st.pending.borrow_mut();
                match pending.as_mut().filter(|op| op.kind == OpKind::Add) {
                    // Rows added since the last pass are one change to it.
                    Some(op) => op.target_keys.extend(keys),
                    None => {
                        *pending = Some(PendingOp {
                            kind: OpKind::Add,
                            target_keys: keys.into_iter().collect(),
                            gone_runs: Vec::new(),
                            gone_items: Vec::new(),
                        });
                    }
                }
                drop(pending);
                st.places.borrow_mut().clear();
                stale_from(&st, first);
                untold_count(e, view, &st, rows);
            }
            ModelChange::RowsRemoved { first, count } => {
                let end = first.saturating_add(count);
                if st.grid.get() {
                    follow_first_line(&st, |l| l.remove(first, count));
                } else if line >= end {
                    st.anchor.set((line - count, top));
                } else if line >= first {
                    // The row the view started with is gone: the one
                    // that follows is there instead.
                    st.anchor.set((first, top));
                }
                if laid_out && current >= end as i64 {
                    move_current_later(&st, current - count as i64);
                } else if laid_out && current >= first as i64 {
                    move_current_later(&st, (first as i64).min(rows - 1));
                }
                let mut pending = st.pending.borrow_mut();
                if !pending.as_ref().is_some_and(|op| op.kind == OpKind::Remove) {
                    *pending = Some(PendingOp {
                        kind: OpKind::Remove,
                        target_keys: Default::default(),
                        gone_runs: Vec::new(),
                        gone_items: Vec::new(),
                    });
                }
                if let Some(op) = pending.as_mut() {
                    removed(op, first, count, gone, &seen);
                }
                drop(pending);
                st.places.borrow_mut().clear();
                stale_from(&st, first);
                untold_count(e, view, &st, rows);
            }
            ModelChange::RowsMoved { from, to, count } => {
                if st.grid.get() {
                    follow_first_line(&st, |l| {
                        l.remove(from, count);
                        l.insert(to, count);
                    });
                }
                if laid_out && current >= 0 {
                    let now = row_after_move(current, from, to, count);
                    move_current_later(&st, now);
                }
                let (to, count) = (to as i64, count as i64);
                *st.pending.borrow_mut() = Some(PendingOp {
                    kind: OpKind::Move,
                    target_keys: (to as usize..(to + count) as usize)
                        .filter_map(|row| d.key_at(row))
                        .collect(),
                    gone_runs: Vec::new(),
                    gone_items: Vec::new(),
                });
                st.places.borrow_mut().clear();
                st.slots_stale.set(true);
            }
            ModelChange::DataChanged { .. } => {
                // The delegates show the new values already. Only what
                // names the sections moves anything.
                if !pass::has_sections(e, view, &st) {
                    return;
                }
            }
            ModelChange::ModelReset => {
                forget(e, view, &st);
                st.slots_stale.set(true);
                untold_count(e, view, &st, rows);
                // The first row is the current one again, unless the author
                // said there is none.
                if laid_out && !st.cleared.get() {
                    st.auto_index.set(true);
                    move_current_later(&st, first_of(rows));
                }
            }
        }
        for &(row, object) in gone {
            let left = Departed {
                object,
                index: row as i32,
                seen: seen.contains(&object),
            };
            leave(e, view, &st, left);
        }
        // The delegates have their new numbers now. The pass that lays the
        // rows out is not the one to tell it: a current row that moved
        // with them can lay them out first, and that pass asks for none.
        if matches!(
            change,
            ModelChange::RowsInserted { .. }
                | ModelChange::RowsRemoved { .. }
                | ModelChange::RowsMoved { .. }
                | ModelChange::ModelReset
        ) {
            st.rows_changed.set(true);
            if let Some(n) = st.order.get() {
                crate::item::bump_node(e, n);
            }
            // Rows that moved without a delegate made or let go leave the
            // content's children as they were: they are read in their new
            // order only if read again, whatever role the rows have.
            if let Some(content) = flickable::content_item(e, view) {
                crate::scene::reordered(e, content);
            }
        }
        lay_out_later(e, view, &st);
    }
}

/// Rows `first..first + count` left the model, `gone` their delegates,
/// numbered as the model had them just before. Rows removed since the
/// last pass are one change to it, as in qml6. Only what is gone is noted
/// here, once for every row of a model that goes row by row: what the
/// transitions are told of it, which is of the rows `seen`, is worked out
/// once ([`removal_targets`]).
fn removed(
    op: &mut PendingOp,
    first: usize,
    count: usize,
    gone: &[(usize, ObjectId)],
    seen: &FxHashSet<ObjectId>,
) {
    let (runs, items) = (&mut op.gone_runs, &mut op.gone_items);
    // The row the model numbers `row` now, as it numbered it before
    // the first of these removals.
    let before = |runs: &[(usize, usize)], row: usize| {
        let mut at = row;
        for &(start, n) in runs {
            if start > at {
                break;
            }
            at += n;
        }
        at
    };
    for &(row, object) in gone.iter().filter(|(_, o)| seen.contains(o)) {
        items.push((before(runs, row), object));
    }
    // The rows gone now lie between runs gone before.
    let mut at = before(runs, first);
    let mut left = count;
    let mut more = Vec::new();
    for &(start, n) in runs.iter() {
        if left == 0 {
            break;
        }
        if start < at {
            continue;
        }
        let here = left.min(start - at);
        more.push((at, here));
        left -= here;
        at = start + n;
    }
    if left > 0 {
        more.push((at, left));
    }
    for (start, n) in more {
        if n == 0 {
            continue;
        }
        let i = runs.partition_point(|run| run.0 < start);
        let follows = i > 0 && runs[i - 1].0 + runs[i - 1].1 == start;
        let leads = runs.get(i).is_some_and(|next| next.0 == start + n);
        match (follows, leads) {
            (true, true) => {
                runs[i - 1].1 += n + runs[i].1;
                runs.remove(i);
            }
            (true, false) => runs[i - 1].1 += n,
            (false, true) => runs[i] = (start, n + runs[i].1),
            (false, false) => runs.insert(i, (start, n)),
        }
    }
}

/// Of the delegates `gone` with their rows, the ones in view: the view's
/// transitions are for those. None are looked for in a view that has no
/// transition to run for them.
fn seen_going(
    e: &Engine,
    view: ObjectId,
    st: &ViewState,
    gone: &[(usize, ObjectId)],
) -> FxHashSet<ObjectId> {
    let runs = || {
        st.moves_rows.get()
            || (e.untrack(|| e.get(view, ItemView::REMOVE)).ok().flatten()).is_some()
    };
    if gone.is_empty() || !runs() {
        return FxHashSet::default();
    }
    let shown = e.untrack(|| {
        let g = pass::read_geo(e, view, st);
        pass::shown(&g, pass::rd(e, view, flickable::dir(g.main).position))
    });
    let placed = st.placed.borrow();
    let shown = placed.iter().filter(|p| pass::in_span(shown, p.2, p.3));
    shown.map(|p| p.1).collect()
}

/// The number the model gives `row` of the removal `op` once the rows
/// gone before it in the model are gone: a run of rows counts on from
/// where it starts.
fn told_index(op: &PendingOp, row: usize) -> i32 {
    let earlier: usize = (op.gone_runs.iter())
        .take_while(|r| r.0 + r.1 <= row)
        .map(|r| r.1)
        .sum();
    (row - earlier).min(i32::MAX as usize) as i32
}

/// What the transitions of the removal `op` are told: the rows that were
/// in view, the last first.
pub(crate) fn removal_targets(op: &PendingOp) -> Targets {
    let mut gone = op.gone_items.clone();
    gone.sort_unstable_by_key(|gone| std::cmp::Reverse(gone.0));
    Targets {
        indexes: gone.iter().map(|&(row, _)| told_index(op, row)).collect(),
        items: gone.into_iter().map(|(_, object)| object).collect(),
    }
}

/// Rows of another kind are about to come or go while a change of rows
/// waits for the next pass: that one is laid out first, while the model
/// still has the rows it was about, so that each runs its transitions.
fn lay_out_other_change(e: &Engine, view: ObjectId, st: &ViewState, coming: OpKind) {
    let other = st
        .pending
        .borrow()
        .as_ref()
        .is_some_and(|op| op.kind != coming);
    if other && st.due.get() {
        // Rows that come after all went leave the view where it is, as rows
        // that go after some came do: only the last layout of the turn says
        // how long the content is.
        st.between.set(true);
        pass::refresh(e, view);
        st.between.set(false);
    }
}

/// Rows from `first` on are not where the last pass placed them.
fn stale_from(st: &ViewState, first: usize) {
    if st.slots.borrow().last().is_some_and(|s| s.line >= first) {
        st.slots_stale.set(true);
    }
}

/// Tells the first line a grid laid out of a change of the rows.
fn follow_first_line(st: &ViewState, change: impl FnOnce(&mut FirstLine)) {
    let now = st.first_line.get().or_else(|| {
        let slots = st.slots.borrow();
        let laid_by = st.laid_by.get()?;
        let (first, last) = (slots.first()?, slots.last()?);
        Some(FirstLine::new(laid_by.per_line, first.line, last.line))
    });
    if let Some(mut line) = now {
        change(&mut line);
        st.first_line.set(Some(line));
    }
}

/// `count` is the model's at once, as qml6 reads it, but says it changed
/// only when the rows are laid out: then the delegates are there, and
/// `countChanged` comes after their `Component.onCompleted`, as in qml6.
fn untold_count(e: &Engine, view: ObjectId, st: &ViewState, rows: i64) {
    let n = rows.clamp(0, i64::from(i32::MAX)) as i32;
    let told = e.with(view, |v: &ItemView| v.count).unwrap_or(n);
    let g = e.graph();
    // A binding that read it keeps what it read until it is told; the
    // field is what a read sees in the meantime.
    let quiet = e
        .property_node(view, ItemView::COUNT.index)
        .is_ok_and(|node| g.replace_quietly(node, Value::Int(n)).unwrap_or(false));
    if quiet {
        let _ = e.with_mut(view, |v: &mut ItemView| v.count = n);
        if st.count_told.get().is_none() {
            st.count_told.set(Some(told));
        }
    } else {
        st.count_told.set(None);
        put(e, view, ItemView::COUNT.index, Value::Int(n));
    }
}

/// The current row is `index` now, and `currentIndex` says so when the
/// rows are next laid out.
fn move_current_later(st: &ViewState, index: i64) {
    st.current_due
        .set(Some(index.clamp(-1, i64::from(i32::MAX)) as i32));
}

/// The number of the first row, where there are any.
fn first_of(rows: i64) -> i64 {
    if rows > 0 { 0 } else { -1 }
}

/// The view was given another model and has its rows. The first of them is
/// current, and its number is told as part of the change of `model`, before
/// that is told: `onModelChanged` finds it and may choose another (qml6).
/// An index the author gave with the model stays, and so does an author's
/// -1.
pub(crate) fn of_another_model(e: &Engine, view: ObjectId, st: &ViewState) {
    st.current_due.set(None);
    let rows = st.delegates().map_or(0, |d| d.count()) as i64;
    untold_count(e, view, st, rows);
    let read = pass::rd(e, view, ItemView::CURRENT_INDEX.index) as i32;
    let own = st.seen_index.get() == Some(read) && !st.cleared.get();
    if own {
        st.auto_index.set(true);
        st.follow.set(false);
    }
    // The rows are laid out once, for the model and the index.
    e.as_change_of(view, ItemView::MODEL.index, || {
        e.batch(|| {
            if own {
                set_current(e, view, st, first_of(rows));
            }
            pass::bump(e, st);
        });
    });
}

/// Writes `currentIndex` as the view's own doing: the view does not go
/// anywhere for it.
fn set_current(e: &Engine, view: ObjectId, st: &ViewState, index: i64) {
    let index = index.clamp(-1, i64::from(i32::MAX)) as i32;
    st.current_due.set(None);
    st.seen_index.set(Some(index));
    put(e, view, ItemView::CURRENT_INDEX.index, Value::Int(index));
}

/// A new model or delegate: nothing that was known about the rows holds.
pub(crate) fn forget(e: &Engine, view: ObjectId, st: &ViewState) {
    let _ = (e, view);
    st.forget_rows();
    st.positioned.set(false);
    st.populate.set(true);
}

/// The row of `object` left the model: the delegate is told, and goes
/// when nothing holds it back.
fn leave(e: &Engine, view: ObjectId, st: &ViewState, left: Departed) {
    let object = left.object;
    let att = attached_of(e, view, object);
    if let Some(att) = att {
        warn(e, "remove", e.emit_by_name(att, "remove", &[]));
    }
    if !e.is_alive(object) {
        return;
    }
    st.leaving.borrow_mut().push(object);
    let held = att
        .filter(|a| e.is_alive(*a))
        .filter(|a| e.untrack(|| e.read(*a, ViewAttached::DELAY_REMOVE.index).to_boolean()));
    match held {
        Some(att) => {
            // `ListView.delayRemove`: the delegate stays until it is false,
            // and is shown out then wherever it is.
            let held = Departed { seen: true, ..left };
            let watching = e.watch(att, ViewAttached::DELAY_REMOVE.index, move |e, v| {
                if !v.to_boolean() {
                    finish(e, view, held, None, true);
                }
            });
            if let Err(err) = watching {
                warn(e, "delayRemove", Err(err));
                finish(e, view, held, None, false);
            }
        }
        // In the layout pass, once for every row that left with it, as
        // qml6 runs it ([`run_removals`]).
        None => {
            let shown_by = left.seen.then_some(view);
            (e.extension::<Leaving>().0.borrow_mut()).insert(object, shown_by);
            st.removing.borrow_mut().push(left);
        }
    }
}

/// Whether the view's `remove` transition, as it is now, takes time to show
/// `object` out. Without, `object` goes at the layout: at once, or after
/// what the transition does there and then.
fn shows_out(e: &Engine, view: ObjectId, object: ObjectId) -> bool {
    let remove = e.untrack(|| e.get(view, ItemView::REMOVE)).ok().flatten();
    remove
        .filter(|t| e.is_alive(*t) && is_a::<Transition>(e, *t))
        .is_some_and(|t| {
            let anims = transition::to_run(e, t);
            let place = [Item::X.index, Item::Y.index].map(|p| pass::rd(e, object, p));
            let run = transition::passage_to(e, &anims, object, Passage::Exit, Some(place));
            run.timeline.total() > 0
        })
}

/// The pass has taken the removal `op`, told as `targets`: each delegate
/// that left in it is told the index the change gives its row.
pub(crate) fn told_removal(st: &ViewState, op: &PendingOp, targets: &SharedTargets) {
    let rows: FxHashMap<ObjectId, usize> =
        (op.gone_items.iter()).map(|&(row, o)| (o, row)).collect();
    let mut told = Vec::new();
    st.removing.borrow_mut().retain(|&left| {
        let row = rows.get(&left.object).copied();
        let index = match row {
            Some(row) => told_index(op, row),
            // One out of view goes with them, told nothing.
            None if !left.seen => left.index,
            None => return true,
        };
        told.push((row, Departed { index, ..left }));
        false
    });
    // The last row is shown out first, in the order of the targets.
    told.sort_by_key(|&(row, _)| std::cmp::Reverse(row));
    let told: Vec<_> = told.into_iter().map(|(_, left)| left).collect();
    if !told.is_empty() {
        *st.removed.borrow_mut() = Some((Rc::clone(targets), told));
    }
}

/// Runs `remove` on the delegates whose rows left before the pass that
/// just ended, then gives them back. One whose removal no pass will take
/// (a reset or a move took its place) is told its own row alone.
pub(crate) fn run_removals(e: &Engine, view: ObjectId, st: &ViewState) {
    let told = st.removed.borrow_mut().take();
    if let Some((targets, told)) = told {
        for left in told {
            finish(e, view, left, Some(&targets), false);
        }
    }
    let waits = (st.pending.borrow().as_ref()).is_some_and(|op| op.kind == OpKind::Remove);
    if !waits {
        let untold = std::mem::take(&mut *st.removing.borrow_mut());
        for left in untold {
            finish(e, view, left, None, false);
        }
    }
}

/// Shows a delegate out the way `remove` says, then gives it back. The
/// transition is told the row it had, with the change's `targets` (that
/// row alone without them).
fn finish(
    e: &Engine,
    view: ObjectId,
    left: Departed,
    targets: Option<&SharedTargets>,
    to_owner: bool,
) {
    let Departed {
        object,
        index,
        seen,
    } = left;
    let Some(st) = state_of(e, view) else {
        return;
    };
    {
        // Once: `delayRemove` may go false, true and false again.
        let mut leaving = st.leaving.borrow_mut();
        let Some(i) = leaving.iter().position(|o| *o == object) else {
            return;
        };
        leaving.swap_remove(i);
    }
    let transition = if seen {
        e.untrack(|| e.get(view, ItemView::REMOVE)).ok().flatten()
    } else {
        None
    };
    let alone = || {
        Rc::new(Targets {
            indexes: vec![index],
            items: vec![object],
        })
    };
    let targets = targets.map_or_else(alone, Rc::clone);
    let out = Passage::Exit;
    let animated = run_through(
        e,
        view,
        transition,
        object,
        index,
        out,
        &targets,
        move |e| {
            discard(e, view, object, to_owner);
            // At the next polish, not now: a transition that ends at once
            // ends while the model is still telling the view of its rows,
            // and the rows that go together are one change to the pass.
            if let Some(st) = state_of(e, view) {
                lay_out_later(e, view, &st);
            }
        },
    );
    if !animated {
        discard(e, view, object, to_owner);
    }
    // Gone, or there for as long as its transition runs: the one it was to
    // go without can have been turned on since it left.
    done_leaving(e, object);
}

fn discard(e: &Engine, view: ObjectId, object: ObjectId, to_owner: bool) {
    if let Some(d) = state_of(e, view).and_then(|st| st.delegates()) {
        if to_owner {
            d.release_to_owner(e, object);
            e.destroy_at_turn_end(object);
        } else {
            d.release(e, object, false);
        }
    }
}

/// Runs `transition`, the view's `add` or `populate`, on the `rows` that
/// arrived and are in view, in their order: each on its own, all told of
/// the same change.
pub(crate) fn show_in(
    e: &Engine,
    view: ObjectId,
    transition: Option<ObjectId>,
    rows: &[(usize, ObjectId)],
) {
    if transition.is_none() || rows.is_empty() {
        return;
    }
    let targets = Rc::new(Targets {
        indexes: rows.iter().map(|r| r.0 as i32).collect(),
        items: rows.iter().map(|r| r.1).collect(),
    });
    for &(row, o) in rows {
        // The transition of a row before it may have run a script.
        if e.is_alive(o) {
            let into = Passage::Enter;
            run_through(e, view, transition, o, row as i32, into, &targets, |_| {});
        }
    }
}
