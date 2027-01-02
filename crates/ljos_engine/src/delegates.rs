//! One delegate per model row, kept in step with the model: what
//! `Repeater` and `Instantiator` share (and what a non-virtualised view
//! is, ARCHITECTURE.md §8.4).
//!
//! [`Delegates`] listens to an [`ItemModel`] and creates, destroys and
//! reorders delegates for exactly the rows a change names: appending a
//! row makes one delegate and touches no other. Each delegate reads its
//! row through a row object (see [`crate::model`]):
//!
//! - a delegate without required properties gets the row object as its
//!   context object, so `index`, `model`, `modelData` and the role names
//!   are in scope;
//! - a delegate that declares required properties gets nothing in scope.
//!   Each required property named like something the row has follows
//!   it, as Qt does.
//!
//! A [`RowPlan`] says which, once per delegate type and set of roles.
//! When every required property is the row's `index`, `modelData` or a
//! role, the view writes them on the delegate itself and no row object is
//! made: nothing else could read one.
//!
//! The view says what it wants done with the objects through a
//! [`DelegateHost`].

use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::string::String;
use alloc::string::ToString;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use core::time::Duration;

use ljos_runtime::{Lane, ProcId, Time, TimerId};

use crate::backoff::{Backoff, seconds};

use crate::atom::Atom;
use crate::delegate_row::DelegateRow;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{ContextId, ObjectId, PropIndex};
use crate::in_use::RowsView;
use crate::incubator::initial::Mode;
use crate::incubator::request::Request;
use crate::incubator::{CreationHandle, SharedCreation};
use crate::log::LogLevel;
use crate::meta::{MetaObject, MetaRef, PropertyFlags};
use crate::model::{
    DelegateSource, ItemModel, LetGo, ModelChange, ModelRow, RowKey, RowKind, RowObject, RowShape,
    TookFreed, column_of, member_row_shape, row_hook, row_shape,
};
use crate::value::Value;
use crate::{NodeId, Provenance, WriteKind};

/// What a view does with its delegates. Called with nothing borrowed:
/// an implementation may call back into its [`Delegates`].
pub trait DelegateHost {
    /// What `object` had to be to be shown here ("Item"), when it is not
    /// that. It stays its row's delegate, with no place in the view:
    /// [`DelegateHost::allocated`] is not called for it, and the user is
    /// told once, not for each row.
    fn refuses(&self, engine: &Engine, object: ObjectId) -> Option<&'static str> {
        let _ = (engine, object);
        None
    }

    /// The root of the delegate for row `index` exists and nothing in it
    /// has run yet: the place to give it a visual parent, so that
    /// `parent` reads right inside it. `before` is the delegate of the
    /// nearest later row that has one.
    fn allocated(&self, engine: &Engine, index: usize, object: ObjectId, before: Option<ObjectId>) {
        let _ = (engine, index, object, before);
    }

    /// The delegate for row `index` is complete.
    fn added(&self, engine: &Engine, index: usize, object: ObjectId);

    /// The delegate that was at `index` is about to be destroyed.
    fn removed(&self, engine: &Engine, index: usize, object: ObjectId);

    /// `Component.onDestruction` has run for a removed delegate and its
    /// bindings have stopped; the object goes at the next frame. The place
    /// to take it out of the tree without its handlers seeing it go.
    fn released(&self, engine: &Engine, object: ObjectId) {
        let _ = (engine, object);
    }

    /// The delegate `object` of a row the model removed may play its way
    /// out before it goes (a view's `exit`, docs/DIALECT.md §4.15). A host
    /// that plays it returns true and calls `done` when it has ended; until
    /// then the delegate is out of [`Delegates::objects`] but alive.
    fn exits(&self, engine: &Engine, object: ObjectId, done: Box<dyn FnOnce(&Engine)>) -> bool {
        let _ = (engine, object, done);
        false
    }

    /// Rows changed places; [`Delegates::objects`] has the new order.
    fn moved(&self, engine: &Engine) {
        let _ = engine;
    }

    /// The number of rows changed.
    fn count_changed(&self, engine: &Engine, count: usize);
}

/// The order delegates go in when all of them go at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemovalOrder {
    FirstToLast,
    /// What Qt's `Repeater` does.
    LastToFirst,
}

struct Row {
    /// Finds the row again after user code ran, whatever moved.
    id: u64,
    data: Option<Given>,
    object: Option<ObjectId>,
    pending: Option<CreationHandle>,
    /// When its delegate is made again after a fault that was not the
    /// delegate's own.
    again: Again,
    /// The row's own object ([`DelegateSource::Rows`]): never destroyed.
    own: bool,
    /// This view placed the object: another view's object for the row,
    /// shown there, is held and not shown.
    shown: bool,
    /// Left empty because the view was not in use when it was to get its
    /// delegate ([`Engine::put_out_of_use`]).
    refused: bool,
}

impl Row {
    /// A row with no delegate yet.
    fn empty(id: u64) -> Self {
        Row {
            id,
            data: None,
            object: None,
            pending: None,
            again: Again::default(),
            own: false,
            shown: false,
            refused: false,
        }
    }

    /// Whether `object` is the row's delegate. Also answers while the
    /// delegate is being made.
    fn is_delegate(&self, engine: &Engine, object: ObjectId) -> bool {
        match self.object {
            Some(o) => o == object,
            None => {
                let given = self.data.as_ref();
                given.is_some_and(|d| d.delegate(engine) == Some(object))
            }
        }
    }
}

/// A delegate a fault that was not its own stopped (a full heap, an
/// interrupted script, a panic in native work: [`EngineError::is_resource_fault`])
/// is made again with a [`Backoff`], never given up on. Qt has none of
/// these faults. A delegate that failed for its own code is not made again
/// until its row or the delegate changes, as in Qt.
///
/// Boxed and made at the first fault: a view keeps one for each delegate,
/// and few ever fault.
#[derive(Default)]
struct Again(Option<Box<Waiting>>);

#[derive(Default)]
struct Waiting {
    backoff: Backoff,
    /// The wait before it is made again, called off when the row goes.
    timer: Option<TimerId>,
}

impl Again {
    /// A fault at `now`: how long to wait before making it again.
    fn fault(&mut self, now: Time) -> Duration {
        self.0.get_or_insert_default().backoff.fault(now)
    }

    /// It is made again at `now`.
    fn trying(&mut self, now: Time) {
        if let Some(w) = self.0.as_mut() {
            w.backoff.trying(now);
        }
    }

    /// Its wait is over.
    fn clear_timer(&mut self) {
        if let Some(w) = self.0.as_mut() {
            w.timer = None;
        }
    }

    /// Waits on `timer`, and gives the timer it waited on before.
    fn replace_timer(&mut self, timer: TimerId) -> Option<TimerId> {
        self.0.get_or_insert_default().timer.replace(timer)
    }

    fn cancel(&mut self, engine: &Engine) {
        if let Some(t) = self.0.as_mut().and_then(|w| w.timer.take()) {
            engine.cancel_call(t);
        }
    }
}

/// `made`, unless a full heap or a panic met while it was made (`fault`,
/// from [`Engine::resource_fault_since`]) left it less than whole: then it
/// is destroyed and the fault is the result, so the delegate is made again
/// as for one that failed for it. A binding interrupted for its time is
/// not such a fault: the delegate is shown, and the binding runs again.
/// `discarded` hears of the object first, while it is still there: a view
/// was told of it when it was allocated.
fn whole(
    engine: &Engine,
    made: Result<ObjectId, EngineError>,
    fault: Option<EngineError>,
    discarded: impl FnOnce(ObjectId),
) -> Result<ObjectId, EngineError> {
    match (made, fault) {
        (Ok(obj), Some(f)) => {
            discarded(obj);
            engine.destroy(obj);
            Err(f)
        }
        (made, _) => made,
    }
}

/// What a panic said, as the incubator reports it.
pub(crate) fn panic_message(payload: &(dyn core::any::Any + Send)) -> String {
    match (
        payload.downcast_ref::<&'static str>(),
        payload.downcast_ref::<String>(),
    ) {
        (Some(s), _) => (*s).to_owned(),
        (_, Some(s)) => s.clone(),
        _ => "panic with a non-string payload".to_owned(),
    }
}

/// The delegate a view last said it cannot show ([`DelegateHost::refuses`]):
/// it says so once for each it is given, however many rows it shows with it.
#[derive(Default)]
struct Refusal(Cell<Option<ObjectId>>);

impl Refusal {
    /// The view `owner`, given `component`, cannot show `object` as it is
    /// no `wanted`.
    fn tell(
        &self,
        engine: &Engine,
        owner: ObjectId,
        model: Option<&Rc<dyn ItemModel>>,
        component: Option<ObjectId>,
        object: ObjectId,
        wanted: &str,
    ) {
        let component = match model.map(|m| m.delegate_source()) {
            Some(DelegateSource::Component(c)) => component.or(c),
            Some(DelegateSource::Rows) => None,
            Some(DelegateSource::View) | None => component,
        };
        // Objects that show themselves are told of as one.
        let told = Some(component.unwrap_or(owner));
        if self.0.replace(told) == told {
            return;
        }
        let place = |o| engine.declared_at(o);
        let (at, who) = match component {
            Some(c) => (place(c).or_else(|| place(object)), "Component".to_owned()),
            None => {
                let mut native = engine.meta_of(owner);
                while let Some(m) = native.as_ref().filter(|m| m.declared.is_some()) {
                    native = m.base.clone();
                }
                let native = native.map_or_else(String::new, |m| m.name.to_string());
                (place(owner), engine.warning_type_name(owner, &native))
            }
        };
        let at = at.unwrap_or_default();
        engine.warn(format!("{at}QML {who}: Delegate must be of {wanted} type"));
    }

    /// The view was given `new` in place of `old`.
    fn given(&self, old: Option<ObjectId>, new: Option<ObjectId>) {
        if new.is_none() || new != old {
            self.0.set(None);
        }
    }
}

/// Says that the delegate of a row is made again after `wait`.
fn again_in(engine: &Engine, component: ObjectId, err: &EngineError, wait: Duration) {
    let place = engine.declared_at(component).unwrap_or_default();
    let what = match err {
        EngineError::JsOutOfMemory(_) => "the script heap was full",
        EngineError::JsInterrupted(_) => "a script was interrupted",
        _ => "native work panicked",
    };
    let when = if wait.is_zero() {
        "now".to_owned()
    } else {
        format!("in {}", seconds(wait))
    };
    engine.warn(format!(
        "{place}QML Component: {what} while a delegate was made, making it again {when}"
    ));
}

#[derive(Default)]
struct State {
    model: Option<Rc<dyn ItemModel>>,
    subscription: u64,
    component: Option<ObjectId>,
    rows: Vec<Row>,
    next_id: u64,
    asynchronous: bool,
    created: u64,
    /// Where a row was last found. Rows are made one after the other, so
    /// the next one asked for is this one or its neighbour, and making n
    /// delegates does not look through n rows for each.
    near: Cell<usize>,
    /// What [`State::object_from`] last found.
    later: Cell<Option<Later>>,
    /// The model said rows are about to go, and what was due ran.
    announced: bool,
}

/// No row in `from..at` has a delegate and the row at `at` has one, or
/// none from `from` on has when `at` is `None`.
#[derive(Clone, Copy)]
struct Later {
    from: usize,
    at: Option<usize>,
}

/// Whether something can make the delegates of `model` in a view given
/// `component`: a model that brings them needs none.
fn has_delegate(model: &Rc<dyn ItemModel>, component: Option<ObjectId>) -> bool {
    component.is_some() || model.delegate_source() != DelegateSource::View
}

/// Whether `model` may bring delegates later: it hands on those of a model
/// that may be another by then.
fn may_get_one(model: &Rc<dyn ItemModel>) -> bool {
    model.delegates_from().is_some()
}

/// Whether `view` is in an object that shows a row of `model`, or is one.
/// Making the row there would make the view again in it, and so on; a row
/// shown elsewhere would be taken from the view that shows this one.
fn in_own_row(engine: &Engine, model: &Rc<dyn ItemModel>, view: ObjectId) -> bool {
    matches!(model.delegate_source(), DelegateSource::Component(_))
        && core::iter::successors(Some(view), |o| engine.owner(*o)).any(|o| model.shows_row_with(o))
}

/// Row `index` of `model`, as a delegate of it says it.
fn row_at(model: &Rc<dyn ItemModel>, index: usize) -> DelegateRow {
    match model.delegate_source() {
        DelegateSource::Component(_) => DelegateRow::OfModel,
        _ => DelegateRow::At(model.shown_index(index)),
    }
}

impl State {
    /// Whether there are no rows as nothing can make their delegates.
    fn lacks_delegate(&self, model: &Rc<dyn ItemModel>) -> bool {
        !has_delegate(model, self.component)
    }

    fn position(&self, id: u64) -> Option<usize> {
        self.position_where(|r| r.id == id)
    }

    fn position_where(&self, is_it: impl Fn(&Row) -> bool) -> Option<usize> {
        let near = self.near.get();
        let is = |i: usize| self.rows.get(i).is_some_and(&is_it);
        let found = if is(near) {
            near
        } else if is(near + 1) {
            near + 1
        } else {
            self.rows.iter().position(&is_it)?
        };
        self.near.set(found);
        Some(found)
    }

    /// The delegate of the nearest row from `from` on that has one.
    ///
    /// While many rows are being made, every row after the one in hand is
    /// still empty, so the answer is remembered: looking again for each
    /// row would make n delegates cost n squared.
    fn object_from(&self, from: usize) -> Option<ObjectId> {
        if let Some(l) = self.later.get()
            && from >= l.from
            && l.at.is_none_or(|at| from <= at)
        {
            // Narrowed to what was asked, so that the row before `from`
            // getting its delegate does not make this stale.
            self.later.set(Some(Later { from, at: l.at }));
            return l.at.and_then(|at| self.rows.get(at)?.object);
        }
        let at = self
            .rows
            .get(from..)?
            .iter()
            .position(|r| r.object.is_some())
            .map(|i| from + i);
        self.later.set(Some(Later { from, at }));
        at.and_then(|at| self.rows[at].object)
    }

    /// The row at `index` has its delegate.
    fn set_object(&mut self, index: usize, object: ObjectId) {
        self.rows[index].object = Some(object);
        if let Some(l) = self.later.get()
            && index >= l.from
            && l.at.is_none_or(|at| index < at)
        {
            self.later.set(None);
        }
    }

    fn placeholders(&mut self, at: usize, count: usize) -> Vec<u64> {
        let ids: Vec<u64> = (0..count as u64).map(|i| self.next_id + i).collect();
        self.next_id += count as u64;
        let at = at.min(self.rows.len());
        self.later.set(None);
        self.rows
            .splice(at..at, ids.iter().map(|id| Row::empty(*id)));
        ids
    }

    /// Takes the row at `index` out and leaves one with no delegate in its
    /// place, whose id is the result's second.
    fn empty(&mut self, index: usize) -> (Row, u64) {
        let id = self.next_id;
        self.next_id += 1;
        self.later.set(None);
        let old = core::mem::replace(&mut self.rows[index], Row::empty(id));
        (old, id)
    }
}

struct Shared {
    owner: ObjectId,
    host: Rc<dyn DelegateHost>,
    removal: RemovalOrder,
    state: RefCell<State>,
    plans: RowPlans,
    /// What a binding that asked for a row's delegate depends on: bumped
    /// whenever a row gets, loses or swaps its delegate. Made on the first
    /// tracked read, so a view nobody asks costs nothing.
    placed: Cell<Option<NodeId>>,
    /// Shows what it holds of a model's shared row objects once the view
    /// that showed them lets go ([`Delegates::set_takes_freed`]).
    takes_freed: Cell<bool>,
    refusal: Refusal,
}

impl Drop for Shared {
    fn drop(&mut self) {
        let st = self.state.get_mut();
        if let Some(m) = st.model.take() {
            m.unsubscribe(st.subscription);
            // Whatever `takes_freed` says now: it is for the next source.
            m.take_freed_delegates(self.owner, None);
        }
    }
}

impl RowsView for Shared {
    /// The rows stay, each with no delegate: how many there are is the
    /// model's to say.
    fn let_go_all(self: Rc<Self>, engine: &Engine) {
        engine.batch(|| {
            // By id: what is told of a row that goes may insert, remove
            // and move others.
            let ids: Vec<u64> = self.state.borrow().rows.iter().map(|r| r.id).collect();
            for id in ids {
                // It may also put the view back in use, which has asked
                // again for the rows let go of: the view keeps the rest.
                if engine.in_use(self.owner) {
                    break;
                }
                let (i, old) = {
                    let mut st = self.state.borrow_mut();
                    let Some(i) = st.position(id) else {
                        continue;
                    };
                    if st.rows[i].object.is_none() && st.rows[i].pending.is_none() {
                        continue;
                    }
                    let (old, _) = st.empty(i);
                    st.rows[i].refused = true;
                    (i, old)
                };
                self.placed_changed(engine);
                self.dispose(engine, i, old);
            }
        });
    }

    fn back_in_use(self: Rc<Self>, engine: &Engine) {
        let ids: Vec<u64> = {
            let mut st = self.state.borrow_mut();
            let refused = st.rows.iter_mut().filter(|r| r.refused);
            refused
                .map(|r| {
                    r.refused = false;
                    r.id
                })
                .collect()
        };
        engine.batch(|| {
            for id in ids {
                Shared::create_row(&self, engine, id);
            }
        });
    }

    fn row_of(&self, engine: &Engine, object: ObjectId) -> Option<DelegateRow> {
        let (i, model) = {
            let st = self.state.borrow();
            let i = st.position_where(|r| !r.own && r.is_delegate(engine, object))?;
            (i, st.model.clone()?)
        };
        Some(row_at(&model, i))
    }
}

/// The delegates of one view. Cloning gives another handle to the same
/// set.
#[derive(Clone)]
pub struct Delegates {
    shared: Rc<Shared>,
}

impl core::fmt::Debug for Delegates {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Delegates")
            .field("owner", &self.shared.owner)
            .field("count", &self.count())
            .finish()
    }
}

impl Delegates {
    /// Delegates owned by `owner` (the view object).
    pub fn new(owner: ObjectId, host: Rc<dyn DelegateHost>, removal: RemovalOrder) -> Self {
        Delegates {
            shared: Rc::new(Shared {
                owner,
                host,
                removal,
                state: RefCell::new(State::default()),
                plans: RowPlans::default(),
                placed: Cell::new(None),
                takes_freed: Cell::new(false),
                refusal: Refusal::default(),
            }),
        }
    }

    /// Whether a row object another view shows, which these delegates
    /// hold without showing, is shown here once that view lets go. A
    /// Repeater does not (Qt 6.12); a view that shows the rows of its own
    /// model wherever they are may. Applies from the next
    /// [`Delegates::set_source`].
    pub fn set_takes_freed(&self, on: bool) {
        self.shared.takes_freed.set(on);
    }

    /// Replaces every delegate: one of `component` (a `Component`
    /// object) per row of `model`. Without either there are none.
    pub fn set_source(
        &self,
        engine: &Engine,
        model: Option<Rc<dyn ItemModel>>,
        component: Option<ObjectId>,
    ) {
        let s = &self.shared;
        engine.batch(|| {
            // What hears of it runs once the new model is in.
            let rows: Weak<dyn RowsView> = Rc::<Shared>::downgrade(s);
            engine.note_shown_model(s.owner, model.as_ref(), rows);
            let model = model.filter(|m| has_delegate(m, component) || may_get_one(m));
            // Measured on Qt 6.11: a new delegate takes the old objects
            // away as clearing the model would; a new model leaves them
            // their index and goes in the view's order.
            if s.state.borrow().component == component {
                s.remove_all(engine);
            } else {
                s.remove_rows(engine, 0, usize::MAX);
            }
            let old = {
                let mut st = s.state.borrow_mut();
                s.refusal.given(st.component, component);
                st.component = component;
                st.model.take().map(|m| (m, st.subscription))
            };
            if let Some((m, id)) = old {
                m.unsubscribe(id);
                m.take_freed_delegates(s.owner, None);
            }
            s.plans.clear();
            if let Some(m) = &model {
                let weak = Rc::downgrade(s);
                let id = m.subscribe(Rc::new(move |e: &Engine, c: &ModelChange| {
                    if let Some(s) = weak.upgrade() {
                        Shared::on_change(&s, e, c);
                    }
                }));
                if s.takes_freed.get() {
                    let weak = Rc::downgrade(s);
                    m.take_freed_delegates(
                        s.owner,
                        Some(Rc::new(move |e: &Engine, object, for_good| {
                            weak.upgrade()
                                .map_or(TookFreed::Refused, |s| s.show_freed(e, object, for_good))
                        })),
                    );
                }
                let mut st = s.state.borrow_mut();
                st.subscription = id;
                st.model = Some(m.clone());
            }
            Shared::populate(s, engine);
        });
    }

    /// Whether delegates are made in the engine's incubation queue
    /// rather than on the spot. Applies to those made from now on.
    pub fn set_asynchronous(&self, on: bool) {
        self.shared.state.borrow_mut().asynchronous = on;
    }

    /// The number of rows: those whose delegate is still being made, or
    /// could not be, count too.
    pub fn count(&self) -> usize {
        self.shared.state.borrow().rows.len()
    }

    /// The finished delegate of row `index`, if it is shown here: one
    /// another view shows is no item of this one (Qt 6.12).
    pub fn object_at(&self, index: usize) -> Option<ObjectId> {
        let st = self.shared.state.borrow();
        let row = st.rows.get(index)?;
        row.object.filter(|_| row.shown)
    }

    /// Makes the running binding or effect depend on which delegate each
    /// row has, as an `itemAt(i)` read does in Qt: the reader runs again
    /// when a delegate is made, goes, or moves to another row. `count`
    /// alone does not say that, since it changes before the delegates of
    /// new rows exist.
    pub fn track(&self, engine: &Engine) {
        if engine.inner.tracking.get() == 0 {
            return;
        }
        let s = &self.shared;
        let n = match s.placed.get() {
            Some(n) => n,
            None => {
                let Ok(scope) = engine.ensure_scope(s.owner) else {
                    return;
                };
                let Ok(n) = engine.inner.graph.property(scope, Value::Int(0)) else {
                    return;
                };
                s.placed.set(Some(n));
                n
            }
        };
        let _ = engine.inner.graph.try_get(n);
    }

    /// The finished delegates, in row order.
    pub fn objects(&self) -> Vec<ObjectId> {
        let st = self.shared.state.borrow();
        st.rows.iter().filter_map(|r| r.object).collect()
    }

    /// How many delegates were ever made: what a test counts to see that
    /// a change touched only its rows.
    pub fn created(&self) -> u64 {
        self.shared.state.borrow().created
    }
}

impl Shared {
    /// Runs again what read the rows' delegates through
    /// [`Delegates::track`]: a row got, lost or swapped its delegate.
    fn placed_changed(&self, engine: &Engine) {
        let Some(n) = self.placed.get() else {
            return;
        };
        let g = &engine.inner.graph;
        let next = match g.untrack(|| g.try_get(n)) {
            Some(Value::Int(i)) => i.wrapping_add(1),
            _ => 1,
        };
        let _ = g.write(n, Value::Int(next), WriteKind::Initial);
    }

    fn populate(s: &Rc<Shared>, engine: &Engine) {
        let ids = {
            let mut st = s.state.borrow_mut();
            let model = st.model.as_ref().filter(|m| !st.lacks_delegate(m));
            let n = model.map_or(0, |m| m.row_count());
            st.placeholders(0, n)
        };
        s.host.count_changed(engine, ids.len());
        for id in ids {
            Shared::create_row(s, engine, id);
        }
    }

    fn remove_all(&self, engine: &Engine) {
        let rows = {
            let mut st = self.state.borrow_mut();
            st.later.set(None);
            core::mem::take(&mut st.rows)
        };
        if !rows.is_empty() {
            self.placed_changed(engine);
        }
        let rows = rows.into_iter().enumerate();
        match self.removal {
            RemovalOrder::FirstToLast => rows.for_each(|(i, r)| self.dispose(engine, i, r)),
            RemovalOrder::LastToFirst => rows.rev().for_each(|(i, r)| self.dispose(engine, i, r)),
        }
    }

    /// Takes the `count` rows from `first` out as their model did: each
    /// reads index -1 before the rest are renumbered, and each leaves
    /// from `first`, which is where it is by the time it goes.
    /// What is due in the delegates of rows that are about to go runs.
    fn settle_rows(&self, engine: &Engine, first: usize, count: usize) {
        let going: Vec<_> = {
            let st = self.state.borrow();
            let rows = st.rows.iter().skip(first).take(count);
            rows.map(|r| (r.data.clone(), r.object)).collect()
        };
        for (data, object) in going {
            if let Some(d) = data {
                d.settle(engine, object);
            }
        }
    }

    fn remove_rows(&self, engine: &Engine, first: usize, count: usize) {
        let (gone, n) = {
            let mut st = self.state.borrow_mut();
            let first = first.min(st.rows.len());
            let end = first.saturating_add(count).min(st.rows.len());
            st.later.set(None);
            let gone: Vec<Row> = st.rows.drain(first..end).collect();
            (gone, st.rows.len())
        };
        if gone.is_empty() {
            return;
        }
        for row in &gone {
            if let Some(d) = &row.data {
                d.leave(engine, first);
            }
        }
        self.reindex(engine, first, n);
        self.placed_changed(engine);
        self.host.count_changed(engine, n);
        for row in gone {
            let was = DelegateRow::Left(first as i32);
            self.end(engine, first, row, true, was);
        }
    }

    /// Ends a row that is already out of the list.
    fn dispose(&self, engine: &Engine, index: usize, row: Row) {
        let model = self.state.borrow().model.clone();
        let was = model.map_or(DelegateRow::Left(index as i32), |m| row_at(&m, index));
        self.end(engine, index, row, false, was);
    }

    /// Ends a row that is out of the list; one the model removed may play
    /// its way out first ([`DelegateHost::exits`]). `was` is what its
    /// delegate says of its row as it goes.
    fn end(&self, engine: &Engine, index: usize, mut row: Row, may_exit: bool, was: DelegateRow) {
        if let Some(h) = &row.pending {
            h.cancel();
        }
        row.again.cancel(engine);
        let Some(obj) = row.object else {
            return;
        };
        let model = self.state.borrow().model.clone();
        let held = model
            .as_ref()
            .map_or(LetGo::Last, |m| m.let_go_delegate(engine, obj, self.owner));
        if row.own {
            // Taken out unless another view shows it now.
            if row.shown && held != LetGo::Held {
                self.host.removed(engine, index, obj);
                self.host.released(engine, obj);
            }
            return;
        }
        match held {
            // Another view shows it where it is, or none does and a view
            // that holds it may take it now.
            LetGo::Held => {
                if let Some(m) = &model {
                    m.pass_on_delegate(engine, obj, None);
                }
                return;
            }
            // Out of here; another view still holds it (Qt 6.12).
            LetGo::Shown => {
                self.host.removed(engine, index, obj);
                self.host.released(engine, obj);
                if let Some(m) = &model {
                    m.pass_on_delegate(engine, obj, None);
                }
                return;
            }
            LetGo::Last => {}
        }
        if !row.shown {
            // The last to hold an object another view made.
            if engine.is_alive(obj) {
                engine.tell_row_goes(obj, was);
                if let Some(m) = &model {
                    m.delegate_gone(engine, obj);
                }
                engine.destroy(obj);
            }
            return;
        }
        self.host.removed(engine, index, obj);
        let host = self.host.clone();
        // `Component.onDestruction` runs when the row goes, before the next
        // row goes, as in Qt. The object itself goes later: the handler
        // that removed the row may be the delegate's own.
        let go = move |engine: &Engine| {
            if !engine.is_alive(obj) {
                return;
            }
            engine.tell_row_goes(obj, was);
            host.released(engine, obj);
            if let Some(m) = &model {
                m.delegate_gone(engine, obj);
            }
            engine.destroy(obj);
        };
        if !may_exit {
            go(engine);
            return;
        }
        // Run at once when the host plays nothing, or when it calls `done`
        // before `exits` returns.
        let once = Rc::new(Cell::new(Some(Box::new(go) as Box<dyn FnOnce(&Engine)>)));
        let later = once.clone();
        let done = Box::new(move |engine: &Engine| {
            if let Some(go) = later.take() {
                go(engine);
            }
        });
        if !self.host.exits(engine, obj, done)
            && let Some(go) = once.take()
        {
            go(engine);
        }
    }

    fn create_row(s: &Rc<Shared>, engine: &Engine, id: u64) {
        let (component, asynchronous, index, model) = {
            let st = s.state.borrow();
            (
                st.component,
                st.asynchronous,
                st.position(id),
                st.model.clone(),
            )
        };
        let (Some(index), Some(model)) = (index, model) else {
            return;
        };
        // Its model's rows are for the views in use, but for the view that
        // shows them wherever they are.
        if !s.takes_freed.get()
            && model.delegate_source() != DelegateSource::View
            && !engine.in_use(s.owner)
        {
            if let Some(r) = s.state.borrow_mut().rows.get_mut(index) {
                r.refused = true;
            }
            return;
        }
        if in_own_row(engine, &model, s.owner) {
            return;
        }
        let component = match model.delegate_source() {
            DelegateSource::View => component,
            // As Qt: what the view itself was given comes first.
            DelegateSource::Component(c) => component.or(c),
            DelegateSource::Rows => {
                if let Some(object) = model.row_object(index).filter(|o| engine.is_alive(*o)) {
                    // In one place at a time, as a DelegateModel's row.
                    let shown = model.shared_delegate(engine, index).is_some_and(|(_, s)| s);
                    model.hold_delegate(engine, index, object, s.owner, !shown);
                    s.place_row(engine, id, object, true, !shown);
                }
                return;
            }
        };
        let Some(component) = component else {
            return;
        };
        // Told that it is going, and not deleted yet: the row is counted
        // and never made, as in Qt.
        if engine.past_making(s.owner) {
            return;
        }
        if s.share_row(engine, &model, id, index) {
            return;
        }
        let Some(component) = crate::chooser::resolve_delegate(engine, component, &model, index)
        else {
            return;
        };
        let for_setup = s.clone();
        let ljos = engine.written_in_ljos_ui(component);
        let setup = move |e: &Engine, root: ObjectId, ctx: ContextId| {
            for_setup.setup_row(e, id, root, ctx, ljos);
        };
        if !asynchronous {
            let faults = engine.resource_faults_seen();
            let r = engine
                .make(
                    Request::component(component)
                        .parent(Some(s.owner))
                        .delegate(setup),
                )
                .map(|(root, _)| root);
            let fault = engine.resource_fault_since(faults, r.as_ref().ok().copied());
            let r = whole(engine, r, fault, |_| {});
            Shared::finish_row(s, engine, id, component, r);
            return;
        }
        let (job, handle) = engine.make_later(
            Request::component(component)
                .parent(Some(s.owner))
                .delegate(setup),
            Lane::Visible,
            ProcId::new(0, 0),
        );
        let faulted = handle.clone();
        {
            let mut st = s.state.borrow_mut();
            if let Some(i) = st.position(id) {
                st.rows[i].pending = Some(handle);
            }
        }
        let weak = Rc::downgrade(s);
        engine.incubate(job.on_done(move |e, r| {
            // A job whose owner went, or was told it goes, ends with an
            // error nobody is to hear of: the view is gone, not the
            // delegate wrong.
            if let Some(s) = weak.upgrade()
                && e.is_alive(s.owner)
                && (r.is_ok() || !e.past_making(s.owner))
            {
                let r = whole(e, r.clone(), faulted.resource_fault(), |_| {});
                Shared::finish_row(&s, e, id, component, r);
            }
        }));
    }

    /// Gives a delegate that was just allocated its row.
    fn setup_row(&self, engine: &Engine, id: u64, root: ObjectId, ctx: ContextId, ljos: bool) {
        let found = {
            let st = self.state.borrow();
            st.position(id).and_then(|i| {
                let before = st.object_from(i + 1);
                Some((i, st.model.clone()?, before))
            })
        };
        let Some((index, model, before)) = found else {
            return;
        };
        if let Some(data) = give_row(engine, &self.plans, &model, index, root, ctx, false, ljos) {
            let mut st = self.state.borrow_mut();
            if let Some(i) = st.position(id) {
                st.rows[i].data = Some(data);
            }
        }
        self.allocated(engine, index, root, before);
        model.delegate_allocated(engine, index, root);
    }

    /// The row `index` has `object`, whose place in the view is the host's
    /// to give.
    fn allocated(&self, engine: &Engine, index: usize, object: ObjectId, before: Option<ObjectId>) {
        let Some(wanted) = self.host.refuses(engine, object) else {
            return self.host.allocated(engine, index, object, before);
        };
        let (model, component) = {
            let st = self.state.borrow();
            (st.model.clone(), st.component)
        };
        self.refusal.tell(
            engine,
            self.owner,
            model.as_ref(),
            component,
            object,
            wanted,
        );
    }

    /// Shows `object`, which a row here held while another view showed
    /// it ([`Delegates::set_takes_freed`]).
    ///
    /// A row that was placed here before a list took it still says
    /// `shown`. It is placed again only once the list let go of it
    /// `for_good`: one that scrolled the row out of sight will want it
    /// back.
    fn show_freed(&self, engine: &Engine, object: ObjectId, for_good: bool) -> TookFreed {
        // Everything here goes with its view.
        if engine.is_going(self.owner) {
            return TookFreed::Refused;
        }
        let (index, before) = {
            let mut st = self.state.borrow_mut();
            let held = |r: &Row| r.object == Some(object) && !r.own;
            let Some(i) = st.rows.iter().position(held) else {
                return TookFreed::Refused;
            };
            if st.rows[i].shown && !for_good {
                return TookFreed::Kept;
            }
            st.rows[i].shown = true;
            (i, st.object_from(i + 1))
        };
        self.adopt_data(engine, object, index);
        self.placed_changed(engine);
        self.allocated(engine, index, object, before);
        self.host.added(engine, index, object);
        TookFreed::Placed
    }

    /// Holds the object another view has for row `index` (`id` here),
    /// if there is one. A row is one object, in one place at a time:
    /// shown here only when no other view shows it (Qt 6.12).
    fn share_row(&self, engine: &Engine, model: &Rc<dyn ItemModel>, id: u64, index: usize) -> bool {
        let Some((object, shown)) = model.shared_delegate(engine, index) else {
            return false;
        };
        model.hold_delegate(engine, index, object, self.owner, !shown);
        self.place_row(engine, id, object, false, !shown);
        if !shown {
            self.adopt_data(engine, object, index);
        }
        true
    }

    /// Takes on what the view that made `object` gave it of its row, now
    /// row `index` here, to keep it in step from now on.
    fn adopt_data(&self, engine: &Engine, object: ObjectId, index: usize) {
        let Some(model) = self.state.borrow().model.clone() else {
            return;
        };
        let Some(data) = shared_given(&model, object) else {
            return;
        };
        {
            let mut st = self.state.borrow_mut();
            let Some(row) = st.rows.get_mut(index).filter(|r| r.object == Some(object)) else {
                return;
            };
            row.data = Some(data.clone());
        }
        data.show(engine, &model, index);
    }

    /// Gives the row `id` an object it did not make: its own, or one
    /// another view made for it. Placed only with `shows`.
    fn place_row(&self, engine: &Engine, id: u64, object: ObjectId, own: bool, shows: bool) {
        let found = {
            let mut st = self.state.borrow_mut();
            st.position(id).map(|i| {
                let before = st.object_from(i + 1);
                st.set_object(i, object);
                st.rows[i].own = own;
                st.rows[i].shown = shows;
                (i, before)
            })
        };
        let Some((index, before)) = found else {
            return;
        };
        self.placed_changed(engine);
        if shows {
            self.allocated(engine, index, object, before);
            self.host.added(engine, index, object);
        }
    }

    fn finish_row(
        s: &Rc<Shared>,
        engine: &Engine,
        id: u64,
        component: ObjectId,
        made: Result<ObjectId, EngineError>,
    ) {
        if let Ok(obj) = made
            && Shared::made_twice(s, engine, id, obj)
        {
            return;
        }
        let (index, model) = {
            let mut st = s.state.borrow_mut();
            let i = st.position(id);
            if let Some(i) = i {
                st.rows[i].pending = None;
                match &made {
                    Ok(obj) => {
                        st.set_object(i, *obj);
                        st.rows[i].shown = true;
                    }
                    // The row object went with the failed delegate.
                    Err(_) => st.rows[i].data = None,
                }
            }
            if made.is_ok() {
                st.created += 1;
            }
            (i, st.model.clone())
        };
        match (made, index) {
            (Ok(obj), Some(i)) => {
                if let Some(m) = &model {
                    m.hold_delegate(engine, i, obj, s.owner, true);
                    let data = m
                        .keeps_delegate_data()
                        .then(|| s.state.borrow().rows.get(i).and_then(|r| r.data.clone()))
                        .flatten();
                    if let Some(d) = data {
                        m.keep_delegate_data(obj, Rc::new(d));
                    }
                    m.delegate_made(engine, i, obj);
                }
                s.placed_changed(engine);
                s.host.added(engine, i, obj);
            }
            // The row went while its delegate was being made.
            (Ok(obj), None) => {
                engine.destroy(obj);
            }
            (Err(_), None) => {}
            (Err(e), Some(_)) => {
                cannot_create(engine, component);
                e.said().into_iter().for_each(|l| engine.warn(l));
                if e.is_resource_fault() {
                    Shared::make_again(s, engine, id, component, &e);
                }
            }
        }
    }

    /// Whether another view gave the row `id` its object while `obj` was
    /// being made for it here: then `obj` goes and the row holds that one.
    fn made_twice(s: &Rc<Shared>, engine: &Engine, id: u64, obj: ObjectId) -> bool {
        let (index, model) = {
            let st = s.state.borrow();
            (st.position(id), st.model.clone())
        };
        let (Some(index), Some(model)) = (index, model) else {
            return false;
        };
        if model
            .shared_delegate(engine, index)
            .is_none_or(|(o, _)| o == obj)
        {
            return false;
        }
        {
            let mut st = s.state.borrow_mut();
            if let Some(i) = st.position(id) {
                st.rows[i].pending = None;
                st.rows[i].data = None;
            }
        }
        s.host.released(engine, obj);
        engine.tell_destruction(obj, false);
        model.delegate_gone(engine, obj);
        engine.destroy(obj);
        s.share_row(engine, &model, id, index)
    }

    /// Makes the delegate of the row `id` again after the wait its
    /// [`Backoff`] says, unless the row goes or gets one first.
    fn make_again(
        s: &Rc<Shared>,
        engine: &Engine,
        id: u64,
        component: ObjectId,
        err: &EngineError,
    ) {
        let now = engine.now();
        // Retries set before a collection share it; one that ran out after
        // it sets a new mark and collects again.
        let full = matches!(err, EngineError::JsOutOfMemory(_)).then(|| engine.full_heap_mark());
        let wait = {
            let mut st = s.state.borrow_mut();
            let Some(i) = st.position(id) else {
                return;
            };
            st.rows[i].again.fault(now)
        };
        again_in(engine, component, err, wait);
        let weak = Rc::downgrade(s);
        // Never at once: the fault may have come in the middle of a script
        // or of a change of the model, where making it again would run out
        // again, or go round.
        let timer = engine.call_at(now + wait, move |e| {
            let Some(s) = weak.upgrade() else {
                return;
            };
            if !e.is_alive(s.owner) {
                return;
            }
            let due = {
                let mut st = s.state.borrow_mut();
                let Some(i) = st.position(id) else {
                    return;
                };
                let row = &mut st.rows[i];
                row.again.clear_timer();
                if row.object.is_some() || row.pending.is_some() {
                    return;
                }
                row.again.trying(e.now());
                true
            };
            if due {
                // Timers run between scripts, where the heap can be.
                if let Some(mark) = full {
                    e.collect_garbage_unless_since(mark);
                }
                Shared::create_row(&s, e, id);
            }
        });
        let mut st = s.state.borrow_mut();
        match st.position(id) {
            Some(i) => {
                if let Some(old) = st.rows[i].again.replace_timer(timer) {
                    engine.cancel_call(old);
                }
            }
            None => engine.cancel_call(timer),
        }
    }

    fn on_change(s: &Rc<Shared>, engine: &Engine, change: &ModelChange) {
        if !engine.is_alive(s.owner) {
            return;
        }
        let no_rows = {
            let st = s.state.borrow();
            st.model.as_ref().is_some_and(|m| st.lacks_delegate(m))
        };
        if no_rows && !matches!(change, ModelChange::ModelReset) {
            return;
        }
        match change {
            ModelChange::RowsAboutToBeInserted { .. } => {}
            ModelChange::RowsAboutToBeRemoved { first, count } => {
                s.state.borrow_mut().announced = true;
                s.settle_rows(engine, *first, *count);
            }
            ModelChange::RowsInserted { first, count } => {
                let (ids, n) = {
                    let mut st = s.state.borrow_mut();
                    let ids = st.placeholders(*first, *count);
                    (ids, st.rows.len())
                };
                s.reindex(engine, first + count, n);
                s.placed_changed(engine);
                s.host.count_changed(engine, n);
                // One batch, so what watches all the delegates (a
                // positioner) runs once for the lot.
                engine.batch(|| {
                    for id in ids {
                        Shared::create_row(s, engine, id);
                    }
                });
            }
            ModelChange::RowsRemoved { first, count } => {
                // A model need not announce a removal.
                if !core::mem::take(&mut s.state.borrow_mut().announced) {
                    s.settle_rows(engine, *first, *count);
                }
                s.remove_rows(engine, *first, *count);
            }
            ModelChange::RowsMoved { from, to, count } => {
                {
                    let mut st = s.state.borrow_mut();
                    let n = st.rows.len();
                    if from + count > n || to + count > n {
                        return;
                    }
                    st.later.set(None);
                    let moved: Vec<Row> = st.rows.drain(*from..from + count).collect();
                    st.rows.splice(*to..*to, moved);
                }
                s.reindex(engine, *from.min(to), from.max(to) + count);
                s.placed_changed(engine);
                s.host.moved(engine);
            }
            ModelChange::DataChanged {
                first,
                count,
                roles,
            } => {
                let remake = s.state.borrow().component.is_some_and(|c| {
                    crate::chooser::is_chooser(engine, c)
                        && crate::chooser::role_affected(engine, c, roles)
                });
                if remake {
                    Shared::remake_rows(s, engine, *first, *count);
                } else {
                    s.refresh(engine, *first, *count, roles);
                }
            }
            ModelChange::RolesChanged => {
                s.plans.clear();
                s.reshape(engine);
            }
            ModelChange::ModelReset => engine.batch(|| {
                s.plans.clear();
                s.remove_all(engine);
                Shared::populate(s, engine);
            }),
        }
    }

    /// Destroys and recreates the delegates of `count` rows from `first`
    /// in place (for a [`DelegateChooser`] whose role changed).
    fn remake_rows(s: &Rc<Shared>, engine: &Engine, first: usize, count: usize) {
        engine.batch(|| {
            let end = {
                let st = s.state.borrow();
                first.saturating_add(count).min(st.rows.len())
            };
            for i in first.min(end)..end {
                let (old, id) = {
                    let mut st = s.state.borrow_mut();
                    if i >= st.rows.len() {
                        break;
                    }
                    st.empty(i)
                };
                if old.object.is_some() {
                    s.placed_changed(engine);
                }
                s.dispose(engine, i, old);
                Shared::create_row(s, engine, id);
            }
        });
    }

    /// Tells the rows in `from..to` where they are now.
    fn reindex(&self, engine: &Engine, from: usize, to: usize) {
        let (model, rows): (_, Vec<(Given, usize)>) = {
            let st = self.state.borrow();
            let Some(model) = st.model.clone() else {
                return;
            };
            let to = to.min(st.rows.len());
            let rows = (from..to)
                .filter(|i| self.keeps_in_step(engine, &st, &st.rows[*i]))
                .filter_map(|i| Some((st.rows[i].data.clone()?, i)))
                .collect();
            (model, rows)
        };
        for (d, i) in rows {
            d.show(engine, &model, i);
        }
    }

    /// Whether `row`'s object takes its row from here: a view that
    /// shares it and does not show it leaves that to the one that does.
    fn keeps_in_step(&self, engine: &Engine, st: &State, row: &Row) -> bool {
        match (&st.model, row.object) {
            (Some(m), Some(o)) if row.data.is_some() => m.shows_delegate(engine, o, self.owner),
            _ => true,
        }
    }

    /// Brings the row objects of `count` rows from `first` up to date.
    fn refresh(&self, engine: &Engine, first: usize, count: usize, roles: &[crate::Atom]) {
        let (model, rows): (_, Vec<(usize, Given)>) = {
            let st = self.state.borrow();
            let Some(model) = st.model.clone() else {
                return;
            };
            let end = (first + count).min(st.rows.len());
            let rows = (first.min(end)..end)
                .filter(|i| self.keeps_in_step(engine, &st, &st.rows[*i]))
                .filter_map(|i| Some((i, st.rows[i].data.clone()?)))
                .collect();
            (model, rows)
        };
        for (i, d) in rows {
            d.refresh(engine, &model, i, roles);
        }
    }

    /// The model has more roles: the row objects take the wider type.
    fn reshape(&self, engine: &Engine) {
        let (model, rows): (_, Vec<(u64, usize, RowObject)>) = {
            let st = self.state.borrow();
            let Some(model) = st.model.clone() else {
                return;
            };
            let rows = st
                .rows
                .iter()
                .enumerate()
                .filter_map(|(i, r)| Some((r.id, i, r.data.as_ref()?.row()?.clone())))
                .filter(|(_, _, d)| !d.aliased)
                .collect();
            (model, rows)
        };
        let shape = row_shape(RowKind::Delegate, &model.role_names());
        for (id, i, old) in rows {
            if !reshape_row(engine, &model, &shape, i, &old) {
                continue;
            }
            let mut st = self.state.borrow_mut();
            if let Some(pos) = st.position(id)
                && let Some(Given::Row(d)) = &mut st.rows[pos].data
            {
                d.shape = shape.clone();
            }
        }
    }
}

/// What a delegate of one type is given of a row, worked out once per
/// model and set of roles: the row type, and where each of its required
/// properties comes from.
pub(crate) struct RowPlan {
    /// The delegate's type, which the plan is found by.
    root: MetaRef,
    shape: Arc<RowShape>,
    required: Box<[Required]>,
    /// Whether every required property is fed straight from the model and
    /// nothing reads the row any other way: then no row object is made.
    direct: bool,
    /// Whether a required property is fed `modelData`, which a model
    /// without a value of its own for a row gives as the row object.
    feeds_model_data: bool,
    /// Whether the delegate requires `model`: then a row that is a JS
    /// object gives it the object's members too.
    requires_model: bool,
}

struct Required {
    prop: PropIndex,
    name: String,
    /// The same name on the row type.
    from: Option<PropIndex>,
    feed: Option<Feed>,
    /// Whether a row that has a member of the name gives that one.
    member_first: bool,
}

#[derive(Clone, Copy)]
enum Feed {
    Index,
    /// `column` of a view that is no table.
    Column,
    ModelData,
    Role(usize),
}

impl RowPlan {
    fn new(root: MetaRef, model: &Rc<dyn ItemModel>, roles_in_context: bool, ljos: bool) -> Self {
        let roles = model.role_names();
        let shape = row_shape(RowKind::Delegate, &roles);
        let required: Box<[Required]> = required_properties(&root)
            .map(|(prop, name)| {
                let from = shape.meta.property_index(&name);
                let place = shape.place.map(|p| p.is_some() && p == from);
                // A cell of a board says itself where it is: in Ljós's API
                // its `row` is not hidden by the place in the array, as it
                // is in Qt.
                let member_first = ljos && roles.is_empty() && place.contains(&true);
                let feed = match name.as_str() {
                    "index" => shape.index.map(|_| Feed::Index),
                    "modelData" => shape.model_data.map(|_| Feed::ModelData),
                    "model" => None,
                    _ if member_first => None,
                    _ if place[0] => Some(Feed::Index),
                    _ if place[1] => Some(Feed::Column),
                    _ => shape
                        .roles
                        .iter()
                        .position(|(n, _)| n.as_str() == name)
                        .map(Feed::Role),
                };
                Required {
                    prop,
                    name,
                    from,
                    feed,
                    member_first,
                }
            })
            .collect();
        let direct =
            !required.is_empty() && !roles_in_context && required.iter().all(|r| r.feed.is_some());
        let feeds_model_data = required
            .iter()
            .any(|r| matches!(r.feed, Some(Feed::ModelData)));
        let requires_model = required.iter().any(|r| r.name == "model");
        Self {
            root,
            shape,
            required,
            direct,
            feeds_model_data,
            requires_model,
        }
    }

    /// What row `i` gives `r`.
    fn value(&self, engine: &Engine, model: &Rc<dyn ItemModel>, i: usize, feed: Feed) -> Value {
        match feed {
            Feed::Index => Value::Int(model.shown_index(i)),
            Feed::Column => column_of(&Value::Int(model.shown_index(i))),
            Feed::ModelData => model.model_data(engine, i).unwrap_or_default(),
            Feed::Role(k) => model.data(engine, i, &self.shape.roles[k].0),
        }
    }
}

/// The plans of one view, by delegate type: a chooser makes several.
#[derive(Default)]
struct RowPlans(RefCell<Vec<Rc<RowPlan>>>);

impl RowPlans {
    fn get(
        &self,
        root: MetaRef,
        model: &Rc<dyn ItemModel>,
        roles_in_context: bool,
        ljos: bool,
    ) -> Rc<RowPlan> {
        let found = self
            .0
            .borrow()
            .iter()
            .find(|p| core::ptr::eq::<MetaObject>(&*p.root, &*root))
            .cloned();
        found.unwrap_or_else(|| {
            let plan = Rc::new(RowPlan::new(root, model, roles_in_context, ljos));
            self.0.borrow_mut().push(plan.clone());
            plan
        })
    }

    /// Called when the model or its roles are other than the plans were
    /// made for.
    fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

/// What a delegate was given of its row.
#[derive(Clone)]
enum Given {
    /// A row object, which the delegate reads or binds to.
    Row(RowObject),
    /// Its required properties, written on the delegate `root` itself.
    Fed(ObjectId, Rc<RowPlan>),
}

/// What the view that made `object` gave it of its row, as `model`
/// keeps it for the views that share it.
fn shared_given(model: &Rc<dyn ItemModel>, object: ObjectId) -> Option<Given> {
    let data = model.delegate_data(object)?.downcast::<Given>().ok()?;
    Some((*data).clone())
}

impl Given {
    fn row(&self) -> Option<&RowObject> {
        match self {
            Given::Row(d) => Some(d),
            Given::Fed(..) => None,
        }
    }

    /// Whether a view may keep the delegate to show another row: a row
    /// object that is another object's properties can not be pointed
    /// elsewhere, nor can one with the members of a JS object take another
    /// row's, which may have others.
    fn poolable(&self) -> bool {
        self.row()
            .is_none_or(|d| !d.aliased && d.shape.members.is_empty())
    }

    /// It is row `i` of `model` now.
    fn show(&self, engine: &Engine, model: &Rc<dyn ItemModel>, i: usize) {
        let i = model.shown_index(i);
        self.set_index(engine, i, DelegateRow::At(i));
    }

    /// The delegate it was given to.
    fn delegate(&self, engine: &Engine) -> Option<ObjectId> {
        match self {
            Given::Row(d) => engine.owner(d.id),
            Given::Fed(root, _) => Some(*root),
        }
    }

    /// Its index is `i`, as its row is `row`.
    fn set_index(&self, engine: &Engine, i: i32, row: DelegateRow) {
        let Some(follow) = engine.row_follower(|| self.delegate(engine)) else {
            self.write_index(engine, i);
            return;
        };
        // Told together, so that what reads both runs once.
        engine.batch(|| {
            self.write_index(engine, i);
            follow(engine, row);
        });
    }

    /// Its row left before, and `before` rows are before where it was now.
    fn tell_left(&self, engine: &Engine, before: usize) {
        if let Some(follow) = engine.row_follower(|| self.delegate(engine)) {
            follow(engine, DelegateRow::Left(before as i32));
        }
    }

    fn write_index(&self, engine: &Engine, i: i32) {
        match self {
            Given::Row(d) => engine.set_row_index(d, i),
            // Told together, so that what reads two of them runs once.
            Given::Fed(root, plan) => engine.batch(|| {
                for r in &plan.required {
                    let v = match r.feed {
                        Some(Feed::Index) => Value::Int(i),
                        Some(Feed::Column) => column_of(&Value::Int(i)),
                        _ => continue,
                    };
                    feed(engine, *root, r.prop, v);
                }
            }),
        }
    }

    /// Brings what row `i` gave up to date in `roles` (all of them when
    /// there are none) and in `modelData`. `index` among them: where the
    /// model says the row is.
    fn refresh(&self, engine: &Engine, model: &Rc<dyn ItemModel>, i: usize, roles: &[crate::Atom]) {
        if roles.iter().any(|r| r == "index") {
            self.show(engine, model, i);
            // Nothing of the row itself changed: `modelData` keeps what the
            // delegate wrote on it.
            if roles.len() == 1 && !model.role_names().iter().any(|r| r == "index") {
                return;
            }
        }
        match self {
            Given::Row(d) => refresh_row(engine, model, i, d, roles),
            Given::Fed(root, plan) => {
                for r in &plan.required {
                    let fresh = match r.feed {
                        Some(Feed::ModelData) => true,
                        Some(Feed::Role(k)) => {
                            roles.is_empty() || roles.contains(&plan.shape.roles[k].0)
                        }
                        _ => false,
                    };
                    if let (true, Some(f)) = (fresh, r.feed) {
                        feed(engine, *root, r.prop, plan.value(engine, model, i, f));
                    }
                }
            }
        }
    }

    /// The row is about to leave the model: what is due runs while it is
    /// there.
    fn settle(&self, engine: &Engine, delegate: Option<ObjectId>) {
        if let Given::Row(d) = self {
            engine.settle_row(d, delegate);
        }
    }

    /// The row left the model, from behind `before` others: its roles read
    /// `undefined` from here on and its index is -1. Before the index: what
    /// runs because the index changed already finds the roles gone, as in Qt.
    fn leave(&self, engine: &Engine, before: usize) {
        if let Given::Row(d) = self {
            engine.empty_row(d);
        }
        // A required property already holds what it was given, as one bound
        // to a row object that is emptied without telling anyone does.
        self.set_index(engine, -1, DelegateRow::Left(before as i32));
    }
}

/// Writes `v` on the required property `p` of `root`, unless the delegate
/// gave it a value or a binding of its own: then, as in Qt (6.11, found by
/// running qml6), it no longer follows its row.
fn feed(engine: &Engine, root: ObjectId, p: PropIndex, v: Value) {
    if matches!(
        engine.provenance(root, p),
        Some(Provenance::Assigned | Provenance::Bound)
    ) {
        return;
    }
    let _ = engine.write_internal(root, p, v, WriteKind::Host);
}

/// Gives the delegate `root`, just allocated in context `ctx`, row
/// `index` of `model`: its required properties, or a row object as its
/// context object or for them to bind to. A delegate written in Ljós's API
/// (`ljos`) reads a row with no value of its own as its `modelData`
/// (docs/DIALECT.md §4.8); in Qt only a required `modelData` does. There
/// a required `row` or `column` is also a member of the row before it is
/// the row's place.
#[allow(clippy::too_many_arguments)]
fn give_row(
    engine: &Engine,
    plans: &RowPlans,
    model: &Rc<dyn ItemModel>,
    index: usize,
    root: ObjectId,
    ctx: ContextId,
    roles_in_context: bool,
    ljos: bool,
) -> Option<Given> {
    engine.reload_note_row(root, index);
    let plan = plans.get(engine.meta_of(root)?, model, roles_in_context, ljos);
    // A row with no `modelData` of its own is given as its row object,
    // which only the row object path makes.
    let row_is_model_data = plan.feeds_model_data && model.model_data(engine, index).is_none();
    if plan.direct && model.row_object(index).is_none() && !row_is_model_data {
        for r in &plan.required {
            if let Some(f) = r.feed {
                let v = match plan.value(engine, model, index, f) {
                    // A row without the role gives the property its own
                    // default, as Qt does, and still sets it: a typed
                    // property refuses undefined, and left unset a
                    // required one would stop the delegate.
                    Value::Undefined => engine.default_value(root, r.prop),
                    v => v,
                };
                let _ = engine.write_internal(root, r.prop, v, WriteKind::Host);
            }
        }
        return Some(Given::Fed(root, plan));
    }
    // In Qt (6.11.2, found by running qml6) a delegate that requires
    // `model` of a model without roles reads the members of a row that is
    // a JS object through it: `model.label`, `model[textRole]`.
    let mut members = None;
    let shape = if plan.requires_model
        && !roles_in_context
        && model.row_object(index).is_none()
        && model.role_names().is_empty()
    {
        let names = members.insert(object_members(engine, model, index));
        if names.is_empty() {
            plan.shape.clone()
        } else {
            member_row_shape(&names.iter().map(Atom::from).collect::<Vec<_>>())
        }
    } else {
        plan.shape.clone()
    };
    // Owned by the delegate: it lives exactly as long.
    let data = engine
        .make_row(
            model,
            &shape,
            index,
            Some(root),
            ljos || plan.feeds_model_data,
        )
        .ok()?;
    if plan.required.is_empty() || roles_in_context {
        engine.set_context_object(ctx, Some(data.id));
    }
    if !plan.required.is_empty() {
        let same = Arc::ptr_eq(&data.shape, &plan.shape);
        for r in &plan.required {
            let (p, name) = (r.prop, r.name.clone());
            let row = data.id;
            // A required property named like a member takes the member's
            // value below, or its own default where the row lacks it.
            let from = if r.member_first {
                if let Some(o) = model.row_object(index) {
                    if let Some(own) = engine.find_property(o, &name) {
                        let _ = engine.bind(root, p, move |e| e.read(o, own));
                        continue;
                    }
                    r.from
                } else {
                    let members =
                        members.get_or_insert_with(|| object_members(engine, model, index));
                    r.from.filter(|_| !members.contains(&name))
                }
            } else if same {
                r.from
            } else if data.shape.members.iter().any(|(n, _)| n.as_str() == name) {
                None
            } else {
                data.shape.meta.property_index(&name)
            };
            if let Some(from) = from {
                let _ = engine.bind(root, p, move |e| e.read(row, from));
                continue;
            }
            let Some(from) = data.shape.model_data else {
                continue;
            };
            let members = members.get_or_insert_with(|| object_members(engine, model, index));
            if members.contains(&name) {
                // A row without the member gives the property's own
                // default, as Qt does: `required property int d` is 0.
                let _ = engine.bind(root, p, move |e| {
                    let v = e.read(row, from);
                    e.js_member(&v, &name)
                        .unwrap_or_else(|| e.untrack(|| e.default_value(root, p)))
                });
            }
        }
    }
    Some(Given::Row(data))
}

/// The names a row of an array of JS objects gives required properties,
/// as Qt 6.11.2 does (found by running qml6): the members of the first
/// row and those of the row itself. A row without one of the first row's
/// members gives `undefined`.
fn object_members(engine: &Engine, model: &Rc<dyn ItemModel>, index: usize) -> Vec<String> {
    let keys = |row: usize| {
        model
            .model_data(engine, row)
            .map(|v| engine.untrack(|| engine.js_object_entries(&v)))
            .unwrap_or_default()
            .into_iter()
            .map(|(k, _)| k)
    };
    let mut names: Vec<String> = keys(0).collect();
    if index != 0 {
        for k in keys(index) {
            if !names.contains(&k) {
                names.push(k);
            }
        }
    }
    names
}

/// The required properties of a delegate of type `meta`.
fn required_properties(meta: &MetaObject) -> impl Iterator<Item = (PropIndex, String)> + '_ {
    meta.properties
        .iter()
        .enumerate()
        .filter(|(_, p)| p.flags.contains(PropertyFlags::REQUIRED))
        .map(|(i, p)| (PropIndex(i as u32), p.name.to_string()))
}

/// Brings the row object `d`, which shows row `i`, up to date in `roles`
/// (all of them when there are none) and in `modelData`.
fn refresh_row(
    engine: &Engine,
    model: &Rc<dyn ItemModel>,
    i: usize,
    d: &RowObject,
    roles: &[crate::Atom],
) {
    if d.aliased {
        return;
    }
    for (name, p) in &d.shape.roles {
        if roles.is_empty() || roles.contains(name) {
            let v = model.data(engine, i, name);
            let _ = engine.write_internal(d.id, *p, v, WriteKind::Imperative);
        }
    }
    if let Some(p) = d.shape.model_data {
        let v = d.model_data(engine, model, i);
        let _ = engine.write_internal(d.id, p, v, WriteKind::Imperative);
    }
    if roles.is_empty() {
        engine.set_members(d.id, &d.shape, model, i, WriteKind::Imperative);
    }
}

/// Gives the row object `old`, which shows row `i`, the wider type
/// `shape`. False when it could not take it.
fn reshape_row(
    engine: &Engine,
    model: &Rc<dyn ItemModel>,
    shape: &Arc<RowShape>,
    i: usize,
    old: &RowObject,
) -> bool {
    if engine.extend_meta(old.id, shape.meta.clone()).is_err() {
        return false;
    }
    for (name, p) in &shape.roles {
        if old.shape.role(name).is_none() {
            let v = model.data(engine, i, name);
            let _ = engine.write_internal(old.id, *p, v, WriteKind::Imperative);
        }
    }
    if let Some(p) = shape.model_data {
        let v = old.model_data(engine, model, i);
        let _ = engine.write_internal(old.id, p, v, WriteKind::Imperative);
    }
    engine.set_write_hook(old.id, Some(row_hook(model.clone(), shape.clone(), old.id)));
    true
}

impl Engine {
    /// Makes one object of `component` for a view that is not a row: a
    /// header, a section heading, a highlight.
    ///
    /// `values` are what the object is given by name (`section` for a
    /// section heading). As for a delegate: a required property named like
    /// one takes it, and an object without required properties finds them
    /// in its context. `allocated` gets the root before anything in it
    /// ran: the place to give it its visual parent.
    pub fn create_in_context(
        &self,
        component: ObjectId,
        owner: Option<ObjectId>,
        values: &[(&str, Value)],
        allocated: impl FnOnce(&Engine, ObjectId),
    ) -> Result<ObjectId, EngineError> {
        self.make(
            Request::component(component)
                .parent(owner)
                .delegate(|e: &Engine, root, ctx| {
                    let required: Vec<_> = e
                        .meta_of(root)
                        .map(|m| required_properties(&m).collect())
                        .unwrap_or_default();
                    if required.is_empty() && !values.is_empty() {
                        let roles: Vec<crate::Atom> =
                            values.iter().map(|(n, _)| crate::Atom::intern(n)).collect();
                        let shape = row_shape(RowKind::Element, &roles);
                        let row = e.create_with(
                            shape.meta.clone(),
                            Box::new(ModelRow::default()),
                            Some(root),
                        );
                        if let Ok(row) = row {
                            for (name, v) in values {
                                if let Some(p) = shape.role(name) {
                                    let _ = e.write_internal(row, p, v.clone(), WriteKind::Initial);
                                }
                            }
                            e.set_context_object(ctx, Some(row));
                        }
                    }
                    let given: Vec<(String, Value)> = required
                        .into_iter()
                        .filter_map(|(_, name)| {
                            let (_, v) = values.iter().find(|(n, _)| *n == name)?;
                            Some((name, v.clone()))
                        })
                        .collect();
                    let _ = e.apply_initial(&Atom::default(), root, &given, Mode::Required);
                    allocated(e, root);
                }),
        )
        .map(|(root, _)| root)
    }
}

// ---------------------------------------------------------------------
// Delegates for the rows a view asks for.

/// How soon a view wants the delegate of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urgency {
    /// Before the call returns: the row is to be shown.
    Now,
    /// In the engine's incubation queue, a slice a frame: the row is in
    /// the cache around what is shown. [`ViewHost::ready`] says when.
    Later,
}

/// Where the delegate [`ViewDelegates::request`] gave came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    /// The row had it already.
    Existing,
    /// It was made for the row.
    Created,
    /// It showed another row before and was in the pool.
    Reused,
}

/// What a virtualised view is told about its delegates. Called with
/// nothing borrowed: an implementation may call back into its
/// [`ViewDelegates`].
pub trait ViewHost {
    /// [`DelegateHost::refuses`].
    fn refuses(&self, engine: &Engine, object: ObjectId) -> Option<&'static str> {
        let _ = (engine, object);
        None
    }

    /// The root of the delegate for row `index` exists and nothing in it
    /// has run yet: the place to give it a visual parent, so that
    /// `parent` reads right inside it.
    fn allocated(&self, engine: &Engine, index: usize, object: ObjectId) {
        let _ = (engine, index, object);
    }

    /// A delegate asked for with [`Urgency::Later`] is complete.
    fn ready(&self, engine: &Engine, index: usize, object: ObjectId) {
        let _ = (engine, index, object);
    }

    /// The delegate of row `index`, which a fault that was not its own
    /// stopped, may be made again: the view asks for it again if it still
    /// shows the row. Until now [`ViewDelegates::request`] gave nothing.
    fn again(&self, engine: &Engine, index: usize) {
        let _ = (engine, index);
    }

    /// The model changed, and the delegates do not know it yet. They are
    /// told next, and what they make of it (a length that goes by `index`)
    /// may run the view's own effects before [`ViewHost::changed`]: a view
    /// that lays out later says so here.
    fn changing(&self, engine: &Engine, change: &ModelChange) {
        let _ = (engine, change);
    }

    /// The model changed, and the delegates' rows and indexes are
    /// already in step. `gone` are the delegates whose rows left, with
    /// the index each had: they read index -1 and stay alive until the
    /// view gives them back with [`ViewDelegates::release`].
    fn changed(&self, engine: &Engine, change: &ModelChange, gone: &[(usize, ObjectId)]);

    /// `object` is about to be destroyed. Also told of a row that shows
    /// itself ([`DelegateSource::Rows`]) when the view is done with it:
    /// that object stays alive.
    fn destroying(&self, engine: &Engine, object: ObjectId) {
        let _ = (engine, object);
    }

    /// Whether a delegate with required properties still sees its row's
    /// roles, `model` and `index` by name, as a table's cells do in Qt.
    /// A list's delegate that declares one sees only what it declares.
    fn roles_in_context(&self) -> bool {
        false
    }
}

/// The row a view's delegate is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HeldRow {
    At(usize),
    /// It left the model, which has this many rows before where it was,
    /// and the view still holds the delegate (a removal that is delayed or
    /// animated).
    Left(usize),
}

impl HeldRow {
    /// Where it is after `change`, which did not take it out itself.
    fn after(self, change: &ModelChange) -> HeldRow {
        let (at, left) = match self {
            HeldRow::At(at) => (at, false),
            HeldRow::Left(at) => (at, true),
        };
        let without = |at: usize, first: usize, count: usize| {
            if at >= first.saturating_add(count) {
                at - count
            } else {
                at.min(first)
            }
        };
        // Rows added where one left go behind it (Qt 6.11.2).
        let with = |at: usize, first: usize, count: usize| {
            if at > first || (at == first && !left) {
                at + count
            } else {
                at
            }
        };
        let to = match *change {
            ModelChange::RowsInserted { first, count } => with(at, first, count),
            ModelChange::RowsRemoved { first, count } => without(at, first, count),
            ModelChange::RowsMoved { from, to, count } => {
                if !left && at >= from && at < from + count {
                    to + (at - from)
                } else {
                    with(without(at, from, count), to, count)
                }
            }
            _ => at,
        };
        if left {
            HeldRow::Left(to)
        } else {
            HeldRow::At(to)
        }
    }
}

struct Held {
    /// Finds the entry again after user code ran.
    id: u64,
    /// One in the pool still has the row it showed.
    row: HeldRow,
    data: Option<Given>,
    /// The delegate, once complete.
    object: Option<ObjectId>,
    /// The delegate from the moment it is allocated: what runs inside it
    /// while it is being made may ask which row it is.
    root: Option<ObjectId>,
    pending: Option<(CreationHandle, SharedCreation)>,
    /// It failed for a fault not its own and the wait [`Held::again`]
    /// says is over: the next ask makes it again. Otherwise an entry with
    /// no object and no job failed, and asking again would only say the
    /// same again, or it is being made at once, and an ask from inside
    /// that make gets nothing rather than a second delegate.
    again_due: bool,
    /// When it is made again after a fault that was not its own.
    again: Again,
    /// The row's own object, not something made for it: never destroyed
    /// and never shown for another row.
    own: bool,
    /// Another view made it: never kept to show another row.
    taken: bool,
}

#[derive(Default)]
struct ViewState {
    model: Option<Rc<dyn ItemModel>>,
    subscription: u64,
    component: Option<ObjectId>,
    live: Vec<Held>,
    /// The model said rows are about to go, and what was due ran.
    announced: bool,
    /// Delegates with no row, kept to show another (`reuseItems`).
    pool: Vec<Held>,
    next_id: u64,
    created: u64,
}

impl ViewState {
    /// Whether the delegate of `held` can show another row.
    fn can_pool(&self, engine: &Engine, held: &Held) -> bool {
        let chooses = |c| crate::chooser::is_chooser(engine, c);
        !self.component.is_some_and(chooses)
            && !held.own
            && !held.taken
            && held.data.as_ref().is_some_and(Given::poolable)
    }
}

struct ViewShared {
    owner: ObjectId,
    host: Rc<dyn ViewHost>,
    state: RefCell<ViewState>,
    plans: RowPlans,
    /// A delegate is being finished because the view asked for it now:
    /// the view has it from the call and needs no [`ViewHost::ready`].
    forcing: Cell<bool>,
    /// [`ViewDelegates::set_yields_shown_rows`].
    yields: Cell<bool>,
    refusal: Refusal,
}

impl Drop for ViewShared {
    fn drop(&mut self) {
        let st = self.state.get_mut();
        if let Some(m) = st.model.take() {
            m.unsubscribe(st.subscription);
        }
    }
}

impl RowsView for ViewShared {
    fn let_go_all(self: Rc<Self>, engine: &Engine) {
        engine.batch(|| self.destroy_all(engine));
    }

    fn back_in_use(self: Rc<Self>, engine: &Engine) {
        self.host.again(engine, 0);
    }

    fn row_of(&self, _: &Engine, object: ObjectId) -> Option<DelegateRow> {
        let row = {
            let st = self.state.borrow();
            let is = |h: &&Held| !h.own && (h.root == Some(object) || h.object == Some(object));
            let live = st.live.iter().find(is);
            live.or_else(|| st.pool.iter().find(is))?.row
        };
        self.row_at(row)
    }
}

impl Held {
    /// Its row, while the model has it.
    fn index(&self) -> Option<usize> {
        match self.row {
            HeldRow::At(i) => Some(i),
            HeldRow::Left(_) => None,
        }
    }
}

/// The delegates of a view that has them only for the rows it shows
/// (ARCHITECTURE.md §8.4). The view asks for a row's delegate and gives
/// it back when the row is out of sight; this keeps every delegate's row
/// in step with the model in between. Cloning gives another handle to
/// the same set.
#[derive(Clone)]
pub struct ViewDelegates {
    shared: Rc<ViewShared>,
}

impl core::fmt::Debug for ViewDelegates {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ViewDelegates")
            .field("owner", &self.shared.owner)
            .field("live", &self.shared.state.borrow().live.len())
            .finish()
    }
}

impl ViewDelegates {
    /// Delegates owned by `owner` (the view object).
    pub fn new(owner: ObjectId, host: Rc<dyn ViewHost>) -> Self {
        ViewDelegates {
            shared: Rc::new(ViewShared {
                owner,
                host,
                state: RefCell::new(ViewState::default()),
                plans: RowPlans::default(),
                forcing: Cell::new(false),
                yields: Cell::new(false),
                refusal: Refusal::default(),
            }),
        }
    }

    /// Leaves a row's object that another view shows where it is, rather
    /// than take it as a list does: [`ViewDelegates::request`] gives
    /// nothing for such a row, and [`ViewDelegates::shared_at`] its
    /// object. A table in Qt 6.12 does this.
    pub fn set_yields_shown_rows(&self, yields: bool) {
        self.shared.yields.set(yields);
    }

    /// The object row `index` of a model whose rows are one object each
    /// has, whichever view shows it.
    pub fn shared_at(&self, engine: &Engine, index: usize) -> Option<ObjectId> {
        let model = self.model()?;
        model.shared_delegate(engine, index).map(|(o, _)| o)
    }

    /// Whether `object` is shown by this view, and not by another that
    /// has the same model and took it.
    pub fn shows(&self, engine: &Engine, object: ObjectId) -> bool {
        self.model()
            .is_none_or(|m| m.shows_delegate(engine, object, self.shared.owner))
    }

    /// A new model or delegate component: every delegate there is goes.
    /// Without either there are no rows.
    pub fn set_source(
        &self,
        engine: &Engine,
        model: Option<Rc<dyn ItemModel>>,
        component: Option<ObjectId>,
    ) {
        let s = &self.shared;
        let rows: Weak<dyn RowsView> = Rc::<ViewShared>::downgrade(s);
        // Unparenting a delegate flushes the graph; a layout the same
        // change dirtied (the view's height) would run in the middle and
        // build rows of the model on its way out. It runs once the new
        // model is in.
        engine.batch(|| {
            engine.note_shown_model(s.owner, model.as_ref(), rows);
            let model = model.filter(|m| has_delegate(m, component) || may_get_one(m));
            s.destroy_all(engine);
            let old = {
                let mut st = s.state.borrow_mut();
                s.refusal.given(st.component, component);
                st.component = component;
                st.model.take().map(|m| (m, st.subscription))
            };
            if let Some((m, id)) = old {
                m.unsubscribe(id);
            }
            s.plans.clear();
            if let Some(m) = &model {
                let weak = Rc::downgrade(s);
                let id = m.subscribe(Rc::new(move |e: &Engine, c: &ModelChange| {
                    if let Some(s) = weak.upgrade() {
                        ViewShared::on_change(&s, e, c);
                    }
                }));
                let mut st = s.state.borrow_mut();
                st.subscription = id;
                st.model = Some(m.clone());
            }
        });
    }

    /// The number of rows. None while nothing can make their delegates.
    pub fn count(&self) -> usize {
        let st = self.shared.state.borrow();
        let Some(m) = &st.model else {
            return 0;
        };
        match m.delegate_source() {
            DelegateSource::View | DelegateSource::Component(None) => {
                usize::from(st.component.is_some()) * m.row_count()
            }
            _ => m.row_count(),
        }
    }

    /// Whether the rows are objects that show themselves: there is
    /// nothing to make, so nothing is saved by leaving rows out.
    pub fn rows_show_themselves(&self) -> bool {
        let st = self.shared.state.borrow();
        st.model
            .as_ref()
            .is_some_and(|m| m.delegate_source() == DelegateSource::Rows)
    }

    pub fn model(&self) -> Option<Rc<dyn ItemModel>> {
        self.shared.state.borrow().model.clone()
    }

    /// What identifies row `index` wherever it moves.
    pub fn key_at(&self, index: usize) -> Option<RowKey> {
        let model = self.model()?;
        (index < model.row_count()).then(|| model.row_key(index))
    }

    /// The text of role `role` of row `index` ([`Engine::role_text`]).
    pub fn role_text(&self, engine: &Engine, index: usize, role: &str) -> Atom {
        self.model()
            .map_or(Atom::EMPTY, |m| engine.role_text(&*m, index, role))
    }

    /// The complete delegate of row `index`, when the row has one.
    pub fn object_at(&self, index: usize) -> Option<ObjectId> {
        let st = self.shared.state.borrow();
        st.live
            .iter()
            .find(|h| h.index() == Some(index))
            .and_then(|h| h.object)
    }

    /// The row `object` is the delegate of. Also answers while the
    /// delegate is being made.
    pub fn index_of(&self, object: ObjectId) -> Option<usize> {
        let st = self.shared.state.borrow();
        st.live
            .iter()
            .find(|h| h.object == Some(object) || h.root == Some(object))
            .and_then(|h| h.index())
    }

    /// Whether `object` is a delegate the view holds that is no longer
    /// being made: its `Component.onCompleted` ran.
    pub fn is_complete(&self, object: ObjectId) -> bool {
        let st = self.shared.state.borrow();
        st.live.iter().any(|h| h.object == Some(object))
    }

    /// Whether the view still holds `object`, whose row left the model.
    pub fn is_left(&self, object: ObjectId) -> bool {
        let st = self.shared.state.borrow();
        st.live
            .iter()
            .any(|h| h.object == Some(object) && h.index().is_none())
    }

    /// Whether the delegate of row `index` is being made.
    pub fn is_pending(&self, index: usize) -> bool {
        let st = self.shared.state.borrow();
        st.live
            .iter()
            .any(|h| h.index() == Some(index) && h.pending.is_some())
    }

    /// The rows that have a complete delegate, in no order.
    pub fn live(&self) -> Vec<(usize, ObjectId)> {
        let st = self.shared.state.borrow();
        st.live
            .iter()
            .filter_map(|h| Some((h.index()?, h.object?)))
            .collect()
    }

    /// Whether any row has a complete delegate.
    pub fn has_any(&self) -> bool {
        let live = &self.shared.state.borrow().live;
        live.iter()
            .any(|h| h.index().is_some() && h.object.is_some())
    }

    /// The rows whose delegate is being made.
    pub fn pending(&self) -> Vec<usize> {
        let st = self.shared.state.borrow();
        st.live
            .iter()
            .filter(|h| h.pending.is_some())
            .filter_map(|h| h.index())
            .collect()
    }

    /// How many delegates were ever made: what a test counts to see that
    /// a view makes them only for what it shows.
    pub fn created(&self) -> u64 {
        self.shared.state.borrow().created
    }

    /// How many delegates wait in the pool.
    pub fn pooled(&self) -> usize {
        self.shared.state.borrow().pool.len()
    }

    /// The delegate of row `index`: the one the row has, one from the
    /// pool, or a new one. `None` when it is still being made
    /// ([`Urgency::Later`]), cannot be made, or there is no such row.
    pub fn request(
        &self,
        engine: &Engine,
        index: usize,
        urgency: Urgency,
    ) -> Option<(ObjectId, Made)> {
        let s = &self.shared;
        enum Have {
            Object(ObjectId),
            Pending(u64, SharedCreation),
            Failed,
            /// Failed for a fault not its own, and may be made again.
            Again(u64),
            Nothing,
        }
        let (have, model, component) = {
            let st = s.state.borrow();
            let model = st.model.clone()?;
            if index >= model.row_count() {
                return None;
            }
            let have = match st.live.iter().find(|h| h.index() == Some(index)) {
                Some(h) => match (&h.object, &h.pending) {
                    (Some(o), _) => Have::Object(*o),
                    (None, Some((_, job))) => Have::Pending(h.id, job.clone()),
                    (None, None) if h.again_due => Have::Again(h.id),
                    // Failed, or being made at once further up.
                    (None, None) => Have::Failed,
                },
                None => Have::Nothing,
            };
            (have, model, st.component)
        };
        // Told that it is going, and not deleted yet: the view shows the
        // rows it has and makes no more, as in Qt.
        if !matches!(have, Have::Object(_)) && engine.past_making(s.owner) {
            return None;
        }
        // Made again with what it waited for, so the next fault waits
        // longer.
        let mut again = Again::default();
        match have {
            // Another view shows it now (took it): not placed here.
            Have::Object(o) if !model.shows_delegate(engine, o, s.owner) => {
                return s.take_back(engine, &model, index, o);
            }
            Have::Object(o) => return Some((o, Made::Existing)),
            Have::Failed => return None,
            Have::Again(_) | Have::Nothing
                if s.refused(engine, &model)
                    || s.yielded(engine, &model, index)
                    || in_own_row(engine, &model, s.owner) =>
            {
                return None;
            }
            Have::Again(id) => {
                let mut st = s.state.borrow_mut();
                if let Some(i) = st.live.iter().position(|h| h.id == id) {
                    again = st.live.swap_remove(i).again;
                    again.trying(engine.now());
                }
            }
            Have::Pending(id, job) => {
                if urgency == Urgency::Later {
                    return None;
                }
                // Put back however the job ends: a panic in it must not
                // leave every later delegate's end untold.
                struct Forcing<'a>(&'a Cell<bool>, bool);
                impl Drop for Forcing<'_> {
                    fn drop(&mut self) {
                        self.0.set(self.1);
                    }
                }
                let _forcing = Forcing(&s.forcing, s.forcing.replace(true));
                job.force();
                let st = s.state.borrow();
                let made = st.live.iter().find(|h| h.id == id).and_then(|h| h.object);
                return made.map(|o| (o, Made::Created));
            }
            Have::Nothing => {}
        }
        let component = match model.delegate_source() {
            DelegateSource::View => component?,
            // As Qt: what the view itself was given comes first.
            DelegateSource::Component(c) => component.or(c)?,
            DelegateSource::Rows => return s.adopt(engine, &model, index),
        };
        if let Some(taken) = s.take(engine, &model, index) {
            return Some(taken);
        }
        let is_chooser = crate::chooser::is_chooser(engine, component);
        let component = crate::chooser::resolve_delegate(engine, component, &model, index)?;
        // A row that is an object shows that object's own properties: a
        // delegate made for another row cannot be pointed at it.
        if !is_chooser && model.row_object(index).is_none() {
            let reused = {
                let mut st = s.state.borrow_mut();
                st.pool.pop().map(|mut h| {
                    h.row = HeldRow::At(index);
                    let out = (h.object, h.data.clone());
                    st.live.push(h);
                    out
                })
            };
            if let Some((Some(object), Some(data))) = reused {
                model.hold_delegate(engine, index, object, s.owner, true);
                engine.batch(|| {
                    data.show(engine, &model, index);
                    data.refresh(engine, &model, index, &[]);
                });
                return Some((object, Made::Reused));
            }
        }
        let id = {
            let mut st = s.state.borrow_mut();
            st.next_id += 1;
            let id = st.next_id;
            st.live.push(Held {
                id,
                row: HeldRow::At(index),
                data: None,
                object: None,
                root: None,
                pending: None,
                again_due: false,
                again,
                own: false,
                taken: false,
            });
            id
        };
        let for_setup = s.clone();
        let ljos = engine.written_in_ljos_ui(component);
        let setup = move |e: &Engine, root: ObjectId, ctx: ContextId| {
            for_setup.setup(e, id, root, ctx, ljos);
        };
        match urgency {
            Urgency::Now => {
                let faults = engine.resource_faults_seen();
                let made = crate::unwind::catch_unwind(crate::unwind::AssertUnwindSafe(|| {
                    engine.make(
                        Request::component(component)
                            .parent(Some(s.owner))
                            .delegate(setup),
                    )
                }));
                let r = match made {
                    Ok(r) => r.map(|(root, _)| root),
                    Err(payload) => {
                        // As a job that panics: what was made goes, and the
                        // row is made again later instead of never.
                        let root = s.held_root(id).filter(|r| engine.is_alive(*r));
                        if let Some(root) = root {
                            s.discarded(engine, root);
                            engine.destroy(root);
                        }
                        let message = panic_message(payload.as_ref());
                        let err = EngineError::Panic(format!(
                            "a panic while an object was being made: {message}"
                        ));
                        ViewShared::finish(s, engine, id, component, Err(err), false);
                        crate::unwind::resume_unwind(payload);
                    }
                };
                let fault = engine.resource_fault_since(faults, r.as_ref().ok().copied());
                let r = whole(engine, r, fault, |o| {
                    s.discarded(engine, o);
                });
                ViewShared::finish(s, engine, id, component, r, false).map(|o| (o, Made::Created))
            }
            Urgency::Later => {
                let (job, handle) = engine.make_later(
                    Request::component(component)
                        .parent(Some(s.owner))
                        .delegate(setup),
                    Lane::Prefetch,
                    ProcId::new(0, 0),
                );
                let weak = Rc::downgrade(s);
                let faulted = handle.clone();
                let (job, shared) = job
                    .on_done(move |e, r| {
                        // A job whose owner went, or was told it goes, ends
                        // with an error nobody is to hear of.
                        if let Some(s) = weak.upgrade()
                            && e.is_alive(s.owner)
                            && (r.is_ok() || !e.past_making(s.owner))
                        {
                            let tell = !s.forcing.get();
                            let r = whole(e, r.clone(), faulted.resource_fault(), |o| {
                                s.discarded(e, o);
                            });
                            ViewShared::finish(&s, e, id, component, r, tell);
                        }
                    })
                    .shared();
                {
                    let mut st = s.state.borrow_mut();
                    if let Some(h) = st.live.iter_mut().find(|h| h.id == id) {
                        h.pending = Some((handle, shared));
                    }
                }
                engine.incubate(job);
                None
            }
        }
    }

    /// The view is done with `object`. With `reuse` it goes to the pool
    /// to show another row later, and the result is true; otherwise, or
    /// when it cannot be reused, it is destroyed.
    pub fn release(&self, engine: &Engine, object: ObjectId, reuse: bool) -> bool {
        let s = &self.shared;
        let retained = s
            .state
            .borrow()
            .model
            .as_ref()
            .is_some_and(|m| m.delegate_retained(engine, object));
        if retained {
            self.release_to_owner(engine, object);
            return false;
        }
        let held = {
            let mut st = s.state.borrow_mut();
            let Some(i) = st.live.iter().position(|h| h.object == Some(object)) else {
                return false;
            };
            let poolable = reuse && st.can_pool(engine, &st.live[i]);
            (st.live.swap_remove(i), poolable)
        };
        let (held, poolable) = held;
        // Another view holds it: it is not this view's to reuse or end.
        let go = s.let_go(engine, &held);
        if go == LetGo::Last && poolable {
            s.state.borrow_mut().pool.push(held);
            return true;
        }
        s.end(engine, held, go);
        false
    }

    /// Whether [`release`](Self::release) can keep `object` to show another
    /// row with, and a row of this model can take it: what a view that
    /// makes delegates ahead for its pool asks first.
    pub fn is_reusable(&self, engine: &Engine, object: ObjectId) -> bool {
        let st = self.shared.state.borrow();
        let held = st.live.iter().find(|h| h.object == Some(object));
        let shown = |h: &Held| {
            let row = h.index()?;
            st.model.as_ref()?.row_object(row)
        };
        held.is_some_and(|h| st.can_pool(engine, h) && shown(h).is_none())
    }

    /// The view is done with `object`, but its existing owner keeps it
    /// alive until destruction is scheduled.
    pub fn release_to_owner(&self, engine: &Engine, object: ObjectId) {
        let held = {
            let mut st = self.shared.state.borrow_mut();
            let Some(i) = st.live.iter().position(|h| h.object == Some(object)) else {
                return;
            };
            st.live.swap_remove(i)
        };
        if held.pending.is_some() {
            self.shared.destroy(engine, held);
            return;
        }
        let go = self.shared.let_go(engine, &held);
        if go != LetGo::Last {
            self.shared.end(engine, held, go);
            return;
        }
        if let Some(obj) = held.object {
            self.shared.host.destroying(engine, obj);
            if !held.own {
                let model = self.shared.state.borrow().model.clone();
                if let Some(m) = model {
                    m.delegate_gone(engine, obj);
                }
            }
        }
    }

    /// Calls off the delegate being made for row `index`.
    pub fn cancel(&self, engine: &Engine, index: usize) {
        let s = &self.shared;
        let held = {
            let mut st = s.state.borrow_mut();
            let found = st
                .live
                .iter()
                .position(|h| h.index() == Some(index) && h.object.is_none());
            found.map(|i| st.live.swap_remove(i))
        };
        if let Some(h) = held {
            s.destroy(engine, h);
        }
    }

    /// Destroys the pooled delegates beyond the first `keep`.
    pub fn trim_pool(&self, engine: &Engine, keep: usize) {
        let s = &self.shared;
        let extra: Vec<Held> = {
            let mut st = s.state.borrow_mut();
            let keep = keep.min(st.pool.len());
            st.pool.drain(keep..).collect()
        };
        for h in extra {
            s.destroy(engine, h);
        }
    }
}

impl ViewShared {
    /// What a delegate says of `row`.
    fn row_at(&self, row: HeldRow) -> Option<DelegateRow> {
        if self.host.roles_in_context() {
            return Some(DelegateRow::Cell);
        }
        let model = self.state.borrow().model.clone();
        Some(match row {
            HeldRow::Left(before) => DelegateRow::Left(before as i32),
            HeldRow::At(i) => row_at(&model?, i),
        })
    }

    /// The object of row `index` of a model whose rows show themselves.
    fn adopt(
        &self,
        engine: &Engine,
        model: &Rc<dyn ItemModel>,
        index: usize,
    ) -> Option<(ObjectId, Made)> {
        let object = model.row_object(index).filter(|o| engine.is_alive(*o))?;
        {
            let mut st = self.state.borrow_mut();
            // Taken out and put back in while the view still held it.
            if let Some(h) = st.live.iter_mut().find(|h| h.object == Some(object)) {
                h.row = HeldRow::At(index);
                return Some((object, Made::Existing));
            }
            st.next_id += 1;
            let id = st.next_id;
            st.live.push(Held {
                id,
                row: HeldRow::At(index),
                data: None,
                object: Some(object),
                root: Some(object),
                pending: None,
                again_due: false,
                again: Again::default(),
                own: true,
                taken: false,
            });
        }
        // In one place at a time: a list takes it from where it was.
        model.hold_delegate(engine, index, object, self.owner, true);
        self.allocated(engine, index, object);
        Some((object, Made::Created))
    }

    /// The object of a row another view holds, which the view asks for
    /// now: it shows it, taken from where it was, as a list in Qt 6.12
    /// does.
    fn take(
        &self,
        engine: &Engine,
        model: &Rc<dyn ItemModel>,
        index: usize,
    ) -> Option<(ObjectId, Made)> {
        let (object, _) = model.shared_delegate(engine, index)?;
        let data = shared_given(model, object);
        {
            let mut st = self.state.borrow_mut();
            if st.live.iter().any(|h| h.object == Some(object)) {
                return None;
            }
            st.next_id += 1;
            let id = st.next_id;
            st.live.push(Held {
                id,
                row: HeldRow::At(index),
                data: data.clone(),
                object: Some(object),
                root: Some(object),
                pending: None,
                again_due: false,
                again: Again::default(),
                own: false,
                taken: true,
            });
        }
        model.hold_delegate(engine, index, object, self.owner, true);
        // This view keeps its row in step from now on.
        if let Some(d) = data {
            d.show(engine, model, index);
        }
        self.allocated(engine, index, object);
        Some((object, Made::Created))
    }

    /// Whether the rows of `model` are not for this view now: they are
    /// one object each, for the views in use ([`Engine::put_out_of_use`]).
    fn refused(&self, engine: &Engine, model: &Rc<dyn ItemModel>) -> bool {
        model.delegate_source() != DelegateSource::View && !engine.in_use(self.owner)
    }

    /// Whether another view shows row `index` and this one leaves it there
    /// ([`ViewDelegates::set_yields_shown_rows`]).
    fn yielded(&self, engine: &Engine, model: &Rc<dyn ItemModel>, index: usize) -> bool {
        self.yields.get()
            && model
                .shared_delegate(engine, index)
                .and_then(|(o, _)| model.delegate_shower(engine, o))
                .is_some_and(|shower| shower != self.owner)
    }

    /// Shows `object` of row `index` again, which this view held while
    /// another took it, if that one was put out of use since: two lists a
    /// control is given in turn each show the rows in theirs.
    fn take_back(
        &self,
        engine: &Engine,
        model: &Rc<dyn ItemModel>,
        index: usize,
        object: ObjectId,
    ) -> Option<(ObjectId, Made)> {
        let shower = model.delegate_shower(engine, object)?;
        if !engine.is_out_of_use(shower) || !engine.in_use(self.owner) {
            return None;
        }
        // One hold, which now shows it.
        model.let_go_delegate(engine, object, self.owner);
        model.hold_delegate(engine, index, object, self.owner, true);
        let data = {
            let st = self.state.borrow();
            let held = st.live.iter().find(|h| h.object == Some(object));
            held.and_then(|h| h.data.clone())
        };
        if let Some(d) = data {
            d.show(engine, model, index);
        }
        self.allocated(engine, index, object);
        Some((object, Made::Created))
    }

    /// Lets go of what `held` holds of a model that shares its rows'
    /// objects among views.
    fn let_go(&self, engine: &Engine, held: &Held) -> LetGo {
        let Some(obj) = held.object else {
            return LetGo::Last;
        };
        let model = self.state.borrow().model.clone();
        model.map_or(LetGo::Last, |m| m.let_go_delegate(engine, obj, self.owner))
    }

    fn destroy(&self, engine: &Engine, held: Held) {
        let go = self.let_go(engine, &held);
        self.end(engine, held, go);
    }

    /// Ends `held`, which [`ViewShared::let_go`] let go of with `go`.
    fn end(&self, engine: &Engine, mut held: Held, go: LetGo) {
        held.again.cancel(engine);
        match (go, held.object) {
            (LetGo::Last, _) | (_, None) => {}
            // Out of this view, alive for the views that hold it.
            (LetGo::Shown, Some(obj)) => {
                self.host.destroying(engine, obj);
                let model = self.state.borrow().model.clone();
                if let Some(m) = model {
                    m.pass_on_delegate(engine, obj, Some(self.owner));
                }
                return;
            }
            // Another view shows it now, or none does and a view that
            // holds it may take it now.
            (LetGo::Held, Some(obj)) => {
                let model = self.state.borrow().model.clone();
                if let Some(m) = model {
                    m.pass_on_delegate(engine, obj, Some(self.owner));
                }
                return;
            }
        }
        if held.own {
            if let Some(obj) = held.object {
                self.host.destroying(engine, obj);
            }
            return;
        }
        if let Some((handle, _)) = &held.pending {
            // What the job made so far goes at its next step; the view
            // is told now, while the object is still there to unparent.
            if let Some(half) = handle.half_made() {
                self.host.destroying(engine, half);
            }
            handle.cancel();
        }
        if let Some(obj) = held.object {
            // Told while it is still in the view, as in Qt: its bindings
            // keep their values instead of running once more against no
            // parent, and `Component.onDestruction` still finds its parent.
            match self.row_at(held.row) {
                Some(was) => engine.tell_row_goes(obj, was),
                None => engine.tell_destruction(obj, false),
            }
            self.host.destroying(engine, obj);
            let model = self.state.borrow().model.clone();
            if let Some(m) = model {
                m.delegate_gone(engine, obj);
            }
            engine.destroy(obj);
        }
    }

    /// The row of the entry `id`.
    fn held_index(&self, id: u64) -> Option<usize> {
        let st = self.state.borrow();
        st.live.iter().find(|h| h.id == id).and_then(|h| h.index())
    }

    /// Another view gave the row of the entry `id` its object while `obj`
    /// was being made for it here: `obj` goes, and the entry takes that
    /// one, as [`ViewShared::take`] would have.
    fn made_twice(s: &Rc<ViewShared>, engine: &Engine, id: u64, obj: ObjectId) -> Option<ObjectId> {
        let index = s.held_index(id)?;
        let model = s.state.borrow().model.clone()?;
        let (other, _) = model
            .shared_delegate(engine, index)
            .filter(|(o, _)| *o != obj)?;
        let data = shared_given(&model, other);
        {
            let mut st = s.state.borrow_mut();
            let h = st.live.iter_mut().find(|h| h.id == id)?;
            h.pending = None;
            h.object = Some(other);
            h.root = Some(other);
            h.data = data.clone();
            h.taken = true;
        }
        s.discarded(engine, obj);
        engine.tell_destruction(obj, false);
        engine.destroy(obj);
        model.hold_delegate(engine, index, other, s.owner, true);
        if let Some(d) = data {
            d.show(engine, &model, index);
        }
        s.allocated(engine, index, other);
        Some(other)
    }

    /// The view was replaced while `obj` was being made for the entry
    /// `id`: both go, and the view that is used has the row.
    fn made_out_of_use(&self, engine: &Engine, id: u64, obj: ObjectId) -> bool {
        let model = self.state.borrow().model.clone();
        if !model.is_some_and(|m| self.refused(engine, &m)) {
            return false;
        }
        {
            let mut st = self.state.borrow_mut();
            let Some(i) = st.live.iter().position(|h| h.id == id) else {
                return false;
            };
            st.live.swap_remove(i);
        }
        engine.tell_destruction(obj, false);
        self.discarded(engine, obj);
        engine.destroy(obj);
        true
    }

    /// The root that setup gave the entry `id`, made or half made.
    fn held_root(&self, id: u64) -> Option<ObjectId> {
        let st = self.state.borrow();
        st.live.iter().find(|h| h.id == id).and_then(|h| h.root)
    }

    /// Tells the view and the model that `obj`, allocated for a row, goes
    /// before it was whole.
    fn discarded(&self, engine: &Engine, obj: ObjectId) {
        self.host.destroying(engine, obj);
        let model = self.state.borrow().model.clone();
        if let Some(m) = model {
            m.delegate_gone(engine, obj);
        }
    }

    /// Ends every delegate, and leaves the rows the view had out of sight
    /// to whoever holds them.
    fn destroy_all(&self, engine: &Engine) {
        let all: Vec<Held> = {
            let mut st = self.state.borrow_mut();
            let mut all = core::mem::take(&mut st.live);
            all.append(&mut st.pool);
            all
        };
        for h in all {
            self.destroy(engine, h);
        }
        let model = self.state.borrow().model.clone();
        if let Some(m) = model {
            m.wants_none_back(engine, self.owner);
        }
    }

    /// Gives a delegate that was just allocated its row.
    fn setup(&self, engine: &Engine, id: u64, root: ObjectId, ctx: ContextId, ljos: bool) {
        let found = {
            let st = self.state.borrow();
            let held = st.live.iter().find(|h| h.id == id);
            held.and_then(|h| Some((h.index()?, st.model.clone()?)))
        };
        let Some((index, model)) = found else {
            return;
        };
        let data = give_row(
            engine,
            &self.plans,
            &model,
            index,
            root,
            ctx,
            self.host.roles_in_context(),
            ljos,
        );
        {
            let mut st = self.state.borrow_mut();
            if let Some(h) = st.live.iter_mut().find(|h| h.id == id) {
                h.root = Some(root);
                if data.is_some() {
                    h.data = data;
                }
            }
        }
        self.allocated(engine, index, root);
        model.delegate_allocated(engine, index, root);
    }

    /// The row `index` has `object`, whose place in the view is the host's
    /// to give.
    fn allocated(&self, engine: &Engine, index: usize, object: ObjectId) {
        let Some(wanted) = self.host.refuses(engine, object) else {
            return self.host.allocated(engine, index, object);
        };
        let (model, component) = {
            let st = self.state.borrow();
            (st.model.clone(), st.component)
        };
        self.refusal.tell(
            engine,
            self.owner,
            model.as_ref(),
            component,
            object,
            wanted,
        );
    }

    fn finish(
        s: &Rc<ViewShared>,
        engine: &Engine,
        id: u64,
        component: ObjectId,
        made: Result<ObjectId, EngineError>,
        tell: bool,
    ) -> Option<ObjectId> {
        if let Ok(obj) = made
            && s.made_out_of_use(engine, id, obj)
        {
            return None;
        }
        if let Ok(obj) = made
            && let Some(other) = ViewShared::made_twice(s, engine, id, obj)
        {
            if tell && let Some(index) = s.held_index(id) {
                s.host.ready(engine, index, other);
            }
            return Some(other);
        }
        let (index, model) = {
            let mut st = s.state.borrow_mut();
            let held = st.live.iter_mut().find(|h| h.id == id);
            let index = held.map(|h| {
                h.pending = None;
                match &made {
                    Ok(obj) => h.object = Some(*obj),
                    // The row object went with the failed delegate.
                    Err(_) => h.data = None,
                }
                h.index()
            });
            if made.is_ok() && index.is_some() {
                st.created += 1;
            }
            (index, st.model.clone())
        };
        match (made, index) {
            (Ok(obj), Some(index)) => {
                if let (Some(index), Some(m)) = (index, &model) {
                    m.hold_delegate(engine, index, obj, s.owner, true);
                    let data = m
                        .keeps_delegate_data()
                        .then(|| {
                            s.state
                                .borrow()
                                .live
                                .iter()
                                .find(|h| h.id == id)
                                .and_then(|h| h.data.clone())
                        })
                        .flatten();
                    if let Some(d) = data {
                        m.keep_delegate_data(obj, Rc::new(d));
                    }
                    m.delegate_made(engine, index, obj);
                }
                if tell && let Some(index) = index {
                    s.host.ready(engine, index, obj);
                }
                Some(obj)
            }
            // The row went while its delegate was being made.
            (Ok(obj), None) => {
                s.host.destroying(engine, obj);
                engine.destroy(obj);
                None
            }
            (Err(_), None) => None,
            (Err(e), Some(_)) => {
                cannot_create(engine, component);
                e.said().into_iter().for_each(|l| engine.warn(l));
                if e.is_resource_fault() {
                    ViewShared::make_again(s, engine, id, component, &e);
                }
                None
            }
        }
    }

    /// Lets the delegate of the entry `id` be made again after the wait
    /// its [`Backoff`] says, and has the view ask for it then. Until then
    /// [`ViewDelegates::request`] gives nothing for its row, as for one
    /// that failed for good.
    fn make_again(
        s: &Rc<ViewShared>,
        engine: &Engine,
        id: u64,
        component: ObjectId,
        err: &EngineError,
    ) {
        let now = engine.now();
        // Retries set before a collection share it; one that ran out after
        // it sets a new mark and collects again.
        let full = matches!(err, EngineError::JsOutOfMemory(_)).then(|| engine.full_heap_mark());
        let wait = {
            let mut st = s.state.borrow_mut();
            let Some(h) = st.live.iter_mut().find(|h| h.id == id) else {
                return;
            };
            h.again.fault(now)
        };
        again_in(engine, component, err, wait);
        let weak = Rc::downgrade(s);
        // Never at once: the view is laying out, and asking again there
        // would run out again in the same pass.
        let timer = engine.call_at(now + wait, move |e| {
            let Some(s) = weak.upgrade() else {
                return;
            };
            if !e.is_alive(s.owner) {
                return;
            }
            let index = {
                let mut st = s.state.borrow_mut();
                let Some(h) = st.live.iter_mut().find(|h| h.id == id) else {
                    return;
                };
                h.again.clear_timer();
                if h.object.is_some() || h.pending.is_some() {
                    return;
                }
                h.again_due = true;
                h.index()
            };
            // Timers run between scripts, where the heap can be.
            if let Some(mark) = full {
                e.collect_garbage_unless_since(mark);
            }
            if let Some(index) = index {
                s.host.again(e, index);
            }
        });
        let mut st = s.state.borrow_mut();
        match st.live.iter_mut().find(|h| h.id == id) {
            Some(h) => {
                if let Some(old) = h.again.replace_timer(timer) {
                    engine.cancel_call(old);
                }
            }
            None => engine.cancel_call(timer),
        }
    }

    /// What is due in the delegates of rows that are about to go runs.
    fn settle_rows(&self, engine: &Engine, first: usize, count: usize) {
        let end = first.saturating_add(count);
        let going: Vec<_> = {
            let st = self.state.borrow();
            let inside = st
                .live
                .iter()
                .filter(|h| h.index().is_some_and(|i| i >= first && i < end));
            inside.map(|h| (h.data.clone(), h.object)).collect()
        };
        for (data, object) in going {
            if let (Some(d), Some(o)) = (data, object) {
                d.settle(engine, Some(o));
            }
        }
    }

    /// Moves every delegate to where its row is after `change`.
    fn remap(&self, engine: &Engine, change: &ModelChange) {
        let writes: Vec<(Given, HeldRow, Option<ObjectId>)> = {
            let mut st = self.state.borrow_mut();
            // Only a follower hears of a row that left. Rows taken from the
            // end one by one move, each time, all that left before them:
            // noting those for nobody would cost more the more there are.
            let heard = |h: &Held| h.object.is_some_and(|o| engine.row_is_followed(o));
            let mut writes = Vec::new();
            for h in &mut st.live {
                let new = h.row.after(change);
                if new == h.row {
                    continue;
                }
                h.row = new;
                if matches!(new, HeldRow::Left(_)) && !heard(h) {
                    continue;
                }
                if let Some(d) = &h.data {
                    writes.push((d.clone(), new, h.object));
                }
            }
            writes
        };
        let Some(model) = self.state.borrow().model.clone() else {
            return;
        };
        // A view that shares the object and does not show it leaves its
        // row to the one that does.
        let writes = writes
            .into_iter()
            .filter(|(_, _, o)| o.is_none_or(|o| model.shows_delegate(engine, o, self.owner)));
        let writes: Vec<(Given, HeldRow)> = writes.map(|(d, row, _)| (d, row)).collect();
        for (d, row) in writes {
            match row {
                HeldRow::At(i) => d.show(engine, &model, i),
                HeldRow::Left(before) => d.tell_left(engine, before),
            }
        }
    }

    fn on_change(s: &Rc<ViewShared>, engine: &Engine, change: &ModelChange) {
        if !engine.is_alive(s.owner) {
            return;
        }
        let mut gone: Vec<(usize, ObjectId)> = Vec::new();
        let mut chooser_remade = false;
        s.host.changing(engine, change);
        engine.batch(|| match change {
            ModelChange::RowsAboutToBeInserted { .. } => {}
            ModelChange::RowsAboutToBeRemoved { first, count } => {
                s.state.borrow_mut().announced = true;
                s.settle_rows(engine, *first, *count);
            }
            ModelChange::RowsInserted { .. } | ModelChange::RowsMoved { .. } => {
                s.remap(engine, change);
            }
            ModelChange::RowsRemoved { first, count } => {
                // A model need not announce a removal.
                if !core::mem::take(&mut s.state.borrow_mut().announced) {
                    s.settle_rows(engine, *first, *count);
                }
                let end = first.saturating_add(*count);
                let inside = |h: &Held| h.index().is_some_and(|i| i >= *first && i < end);
                let (unmade, leaving) = {
                    let mut st = s.state.borrow_mut();
                    let mut unmade: Vec<Held> = Vec::new();
                    let mut i = 0;
                    while i < st.live.len() {
                        if inside(&st.live[i]) && st.live[i].object.is_none() {
                            unmade.push(st.live.swap_remove(i));
                        } else {
                            i += 1;
                        }
                    }
                    let mut leaving = Vec::new();
                    for h in st.live.iter_mut().filter(|h| inside(h)) {
                        if let (Some(i), Some(o)) = (h.index(), h.object) {
                            h.row = HeldRow::Left(*first);
                            leaving.push((i, o, h.data.clone()));
                        }
                    }
                    leaving.sort_by_key(|(i, ..)| *i);
                    (unmade, leaving)
                };
                for h in unmade {
                    s.destroy(engine, h);
                }
                for (_, _, data) in &leaving {
                    if let Some(d) = data {
                        d.leave(engine, *first);
                    }
                }
                s.remap(engine, change);
                gone.extend(leaving.iter().map(|(i, o, _)| (*i, *o)));
            }
            ModelChange::DataChanged {
                first,
                count,
                roles,
            } => {
                let end = first.saturating_add(*count);
                let remake = {
                    let st = s.state.borrow();
                    let comp = st.model.as_ref().and_then(|m| match m.delegate_source() {
                        DelegateSource::View => st.component,
                        DelegateSource::Component(c) => st.component.or(c),
                        DelegateSource::Rows => None,
                    });
                    comp.is_some_and(|c| {
                        crate::chooser::is_chooser(engine, c)
                            && crate::chooser::role_affected(engine, c, roles)
                    })
                };
                if remake {
                    let removed: Vec<Held> = {
                        let mut st = s.state.borrow_mut();
                        let mut out = Vec::new();
                        let mut i = 0;
                        while i < st.live.len() {
                            if st.live[i]
                                .index()
                                .is_some_and(|idx| idx >= *first && idx < end)
                            {
                                out.push(st.live.swap_remove(i));
                            } else {
                                i += 1;
                            }
                        }
                        out
                    };
                    for h in removed {
                        s.destroy(engine, h);
                    }
                    chooser_remade = true;
                } else {
                    let (model, rows): (_, Vec<(usize, Given)>) = {
                        let st = s.state.borrow();
                        let Some(model) = st.model.clone() else {
                            return;
                        };
                        let rows = st
                            .live
                            .iter()
                            .filter(|h| {
                                h.object
                                    .is_none_or(|o| model.shows_delegate(engine, o, s.owner))
                            })
                            .filter_map(|h| Some((h.index()?, h.data.clone()?)))
                            .filter(|(i, _)| i >= first && *i < end)
                            .collect();
                        (model, rows)
                    };
                    for (i, d) in rows {
                        d.refresh(engine, &model, i, roles);
                    }
                }
            }
            ModelChange::RolesChanged => {
                s.plans.clear();
                let (model, rows, pool): (_, Vec<(u64, usize, RowObject)>, Vec<Held>) = {
                    let mut st = s.state.borrow_mut();
                    let Some(model) = st.model.clone() else {
                        return;
                    };
                    let rows = st
                        .live
                        .iter()
                        .filter_map(|h| Some((h.id, h.index()?, h.data.as_ref()?.row()?.clone())))
                        .filter(|(_, _, d)| !d.aliased)
                        .collect();
                    // A pooled delegate has the narrower row: simpler to
                    // make a new one than to widen what shows no row.
                    (model, rows, core::mem::take(&mut st.pool))
                };
                for h in pool {
                    s.destroy(engine, h);
                }
                let shape = row_shape(RowKind::Delegate, &model.role_names());
                for (id, i, old) in rows {
                    if !reshape_row(engine, &model, &shape, i, &old) {
                        continue;
                    }
                    let mut st = s.state.borrow_mut();
                    if let Some(h) = st.live.iter_mut().find(|h| h.id == id)
                        && let Some(Given::Row(d)) = &mut h.data
                    {
                        d.shape = shape.clone();
                    }
                }
            }
            ModelChange::ModelReset => {
                s.plans.clear();
                s.destroy_all(engine);
            }
        });
        s.host.changed(engine, change, &gone);
        if chooser_remade {
            s.host.ready(engine, 0, s.owner);
        }
    }
}

/// Told at the delegate's component, as Qt does, before what stopped it:
/// a `Component` written as one, or else the object written as the
/// delegate (the `Component` made around it has no place of its own).
fn cannot_create(engine: &Engine, component: ObjectId) {
    let at = engine
        .declared_at(component)
        .or_else(|| {
            let t = engine.component_template(component).ok()?;
            let o = t.file.ir.component(t.comp).objects.first()?;
            Some(format!(
                "{}:{}:{}: ",
                t.file.url, o.span.line, o.span.column
            ))
        })
        .unwrap_or_default();
    engine.log(
        LogLevel::Info,
        "qml",
        format!("{at}QML Component: Cannot create delegate"),
    );
}
