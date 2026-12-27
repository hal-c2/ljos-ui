//! The model interface every view reads through (ARCHITECTURE.md §8.4,
//! §12.1), the adapters that make a model of a plain value, and the row
//! object a delegate sees its row through.
//!
//! A view never looks at what `model:` was given. It asks
//! [`Engine::model_from_value`] for an [`ItemModel`] and listens to its
//! [`ModelChange`]s, so a number, a JS array, a list of objects, a
//! `ListModel` and a model written in Rust all drive the same code.
//!
//! A delegate reads its row through a row object: an engine object with
//! the properties `index`, `model` (itself), `modelData`, and one per
//! role. It is the context object of the delegate's context, which is
//! what makes the role names visible in the delegate, and `model.role =
//! v` is a property write that its write hook sends to the model.

use crate::collections::{HashMap, HashSet};
#[cfg(not(feature = "std"))]
crate::float::float_methods!();
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::string::String;
use alloc::string::ToString;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::ops::Range;

use ljos_reactive::{NodeId, NodeKind, NodeState};

use crate::atom::Atom;
use crate::difference::Difference;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{ObjectId, PropIndex};
use crate::in_use::{RowsView, ShownBy};
use crate::meta::{MetaBuilder, MetaRef, PropertyAccess, PropertyFlags};
use crate::object::{LjosType, ObjectFlags, WriteHook};
use crate::types::TypeTag;
use crate::value::Value;
use crate::{LjosObject, WriteKind};

/// Identifies a row for as long as it is in its model, whatever its
/// position: what a view keys its delegates, selection and scroll anchor
/// by.
pub type RowKey = u64;

/// What a model tells its views. Each is sent after the model changed,
/// but for the two that say "about to": those are sent first, while the
/// model still has (or does not yet have) the rows, so a view can look up
/// what is leaving. A model need not send them; a view that needs them
/// must also work without.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelChange {
    /// `count` rows are about to start at `first`.
    RowsAboutToBeInserted { first: usize, count: usize },
    /// The `count` rows that start at `first` are about to go.
    RowsAboutToBeRemoved { first: usize, count: usize },
    /// `count` rows now start at `first`.
    RowsInserted { first: usize, count: usize },
    /// The `count` rows that started at `first` are gone.
    RowsRemoved { first: usize, count: usize },
    /// The `count` rows that started at `from` now start at `to` (an
    /// index into the model with those rows taken out).
    RowsMoved {
        from: usize,
        to: usize,
        count: usize,
    },
    /// Roles of `count` rows from `first` changed; no roles means any.
    DataChanged {
        first: usize,
        count: usize,
        roles: Vec<Atom>,
    },
    /// The set of roles grew.
    RolesChanged,
    /// Everything may be different.
    ModelReset,
}

/// What a view that is done with a row's object does with it
/// ([`ItemModel::let_go_delegate`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LetGo {
    /// No other view holds it: it goes as the view's own.
    Last,
    /// Another view holds it, and this one showed it: it takes it out of
    /// its place and leaves it alive.
    Shown,
    /// Another view holds it and this one did not show it: it is left
    /// where it is.
    Held,
}

/// Receives a model's changes.
pub type ModelListener = Rc<dyn Fn(&Engine, &ModelChange)>;

/// Where the delegates of a model's rows come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelegateSource {
    /// The view makes one of its own `delegate` for each row it shows.
    View,
    /// Each row is an object that shows itself ([`ItemModel::row_object`]),
    /// as the items of Qt's `ObjectModel`: nothing is made or destroyed.
    Rows,
    /// The model brings the component, as Qt's `DelegateModel`; `None`
    /// while it has none, and then no row has a delegate.
    Component(Option<ObjectId>),
}

/// Rows of named roles. Implemented by `ListModel`, by the adapters in
/// this module, and by models written in Rust
/// ([`Engine::set_object_model`]).
pub trait ItemModel {
    fn row_count(&self) -> usize;

    /// The roles a row has, in a stable order. May grow
    /// ([`ModelChange::RolesChanged`]), never shrinks or reorders.
    fn role_names(&self) -> Vec<Atom>;

    /// `undefined` for a row or role the model does not have.
    fn data(&self, engine: &Engine, row: usize, role: &str) -> Value;

    /// False: the model is read-only, or refused the value.
    fn set_data(&self, engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        let _ = (engine, row, role, value);
        false
    }

    /// [`ItemModel::set_data`] for a script's `setData`, for a model that
    /// makes a value of another type into one the role takes.
    fn set_converted(&self, engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        self.set_data(engine, row, role, value)
    }

    /// The model this one has its rows from, for one that shows another's
    /// in its own way, as a `SortFilterProxyModel` or a `DelegateModel`
    /// does. That one is asked for more rows when this one is.
    fn rows_from(&self) -> Option<Rc<dyn ItemModel>> {
        None
    }

    /// The model this one reads, if only to count its rows. One that
    /// reads another in a way of its own says so here, and takes it only
    /// through a [`RowsGuard`]: a model that came to read itself would ask
    /// itself without end.
    fn reads_from(&self) -> Option<Rc<dyn ItemModel>> {
        self.rows_from().or_else(|| self.delegates_from())
    }

    /// Whether there are rows past the last that the model has not read
    /// yet, as a model that reads in pages has.
    fn can_fetch_more(&self) -> bool {
        self.rows_from().is_some_and(|m| m.can_fetch_more())
    }

    /// Something wants the rows past the last, which
    /// [`ItemModel::can_fetch_more`] said are not read yet: a list, grid
    /// or table view calls it after a layout pass that reached its last
    /// row. The model reads them, now or later, and tells its listeners
    /// ([`ModelChange::RowsInserted`]) when it has them.
    fn fetch_more(&self, engine: &Engine) {
        if let Some(m) = self.rows_from() {
            m.fetch_more(engine);
        }
    }

    fn row_key(&self, row: usize) -> RowKey {
        row as RowKey
    }

    /// What `index` is in the delegate of row `row`: the row, unless the
    /// model says of its rows where they are in another's, as a
    /// `DelegateModel` does. Negative for a row that is in none. A model
    /// whose answer changes while the row stays where it is tells
    /// [`ModelChange::DataChanged`] with `index` among the roles.
    fn shown_index(&self, row: usize) -> i32 {
        row as i32
    }

    /// The row whose [`ItemModel::shown_index`] is `index`, for what a
    /// delegate writes on its row. `delegate` is the one that writes,
    /// where it is known. `None`: the write goes nowhere.
    fn row_of_index(
        &self,
        engine: &Engine,
        index: i32,
        delegate: Option<ObjectId>,
    ) -> Option<usize> {
        let _ = (engine, delegate);
        usize::try_from(index).ok()
    }

    /// What `modelData` is in the row's delegate, for a model that has it.
    fn model_data(&self, engine: &Engine, row: usize) -> Option<Value> {
        let _ = (engine, row);
        None
    }

    /// The object the row is, for a model of objects: its properties are
    /// the roles.
    fn row_object(&self, row: usize) -> Option<ObjectId> {
        let _ = row;
        None
    }

    /// Calls `listener` after every change; the result is for
    /// [`ItemModel::unsubscribe`].
    fn subscribe(&self, listener: ModelListener) -> u64 {
        let _ = listener;
        0
    }

    fn unsubscribe(&self, id: u64) {
        let _ = id;
    }

    /// Where a view gets the delegates of the rows from.
    fn delegate_source(&self) -> DelegateSource {
        DelegateSource::View
    }

    /// A view is making `object` for row `row` of a model that brings
    /// its delegate ([`DelegateSource::Component`]): the object is there,
    /// and none of its bindings has run.
    fn delegate_allocated(&self, engine: &Engine, row: usize, object: ObjectId) {
        let _ = (engine, row, object);
    }

    /// A view made `object` for row `row` of a model that brings its
    /// delegate: it is complete.
    fn delegate_made(&self, engine: &Engine, row: usize, object: ObjectId) {
        let _ = (engine, row, object);
    }

    /// Whether a view must release `object` to its owner rather than
    /// destroy it, as a DelegateModel does for a persisted item.
    fn delegate_retained(&self, engine: &Engine, object: ObjectId) -> bool {
        let _ = (engine, object);
        false
    }

    /// The delegate `object` a view made is about to be destroyed.
    fn delegate_gone(&self, engine: &Engine, object: ObjectId) {
        let _ = (engine, object);
    }

    /// The object a view already has for row `row` of a model whose rows
    /// are one object each however many views show them, as a
    /// DelegateModel's, and whether a view shows it where it placed it.
    /// A view asked for the row holds that object
    /// ([`ItemModel::hold_delegate`]) rather than make another.
    fn shared_delegate(&self, engine: &Engine, row: usize) -> Option<(ObjectId, bool)> {
        let _ = (engine, row);
        None
    }

    /// The view `holder` has `object` for row `row`, and with `shows` it
    /// is the one that shows it. A model that shares its rows' objects
    /// keeps them alive until the last view lets go.
    fn hold_delegate(
        &self,
        engine: &Engine,
        row: usize,
        object: ObjectId,
        holder: ObjectId,
        shows: bool,
    ) {
        let _ = (engine, row, object, holder, shows);
    }

    /// The view `holder` is done with `object`: whether it ends it, or
    /// leaves it to another view ([`LetGo`]).
    fn let_go_delegate(&self, engine: &Engine, object: ObjectId, holder: ObjectId) -> LetGo {
        let _ = (engine, object, holder);
        LetGo::Last
    }

    /// With `take`, the view `holder` shows each object it holds and
    /// does not show once the view that shows it lets go
    /// ([`ItemModel::pass_on_delegate`]) or goes, unless a view that
    /// takes nothing holds it too: `take` is told which. While it holds
    /// one, it owns it, so that it outlives the view showing it. Without
    /// `take`, it no longer does.
    fn take_freed_delegates(&self, holder: ObjectId, take: Option<DelegateFreed>) {
        let _ = (holder, take);
    }

    /// A view let go of `object`, and took it out of its place if it was
    /// there: a view that holds it and takes freed objects shows it now.
    /// `wants_back` is the view that let go, when it did only because the
    /// row is out of its sight: a taker that had placed the object before
    /// that view took it leaves it to that view, until
    /// [`ItemModel::wants_none_back`].
    fn pass_on_delegate(&self, engine: &Engine, object: ObjectId, wants_back: Option<ObjectId>) {
        let _ = (engine, object, wants_back);
    }

    /// The view `holder` let go of every row and will not ask for the ones
    /// it had out of sight: views that take freed objects show those too.
    fn wants_none_back(&self, engine: &Engine, holder: ObjectId) {
        let _ = (engine, holder);
    }

    /// `view` was given this model, or has it no more: it was given
    /// another, or went ([`Engine::shown_models`]).
    fn views_changed(&self, engine: &Engine, view: ObjectId) {
        let _ = (engine, view);
    }

    /// The model whose delegates a view of this one shows, for a model that
    /// hands on another's in rows of its own, as a `SortFilterProxyModel`
    /// does: a view of this model is a view of that one too
    /// ([`Engine::views_showing`]). Such a model passes on every call about
    /// delegates and views above, so it must not be given a model that hands
    /// on its own delegates.
    fn delegates_from(&self) -> Option<Rc<dyn ItemModel>> {
        None
    }

    /// The row of that model that is row `row` of this one.
    fn row_behind(&self, row: usize) -> Option<usize> {
        let _ = row;
        None
    }

    /// Has every view that is not in use ([`Engine::put_out_of_use`]) let
    /// go of the rows' objects it holds.
    fn recall_delegates(&self, engine: &Engine) {
        let _ = engine;
    }

    /// Calls `listener` with what becomes of the objects that show the
    /// rows of a model that brings them ([`DelegateSource`]), and of the
    /// views that show it; the result is for
    /// [`ItemModel::unlisten_to_delegates`].
    fn listen_to_delegates(&self, listener: DelegateListener) -> u64 {
        let _ = listener;
        0
    }

    fn unlisten_to_delegates(&self, id: u64) {
        let _ = id;
    }

    /// Whether the view `holder` is where `object` is shown: false once
    /// another view shows an object the models shares, or took it. True
    /// for an object the model does not share.
    fn shows_delegate(&self, engine: &Engine, object: ObjectId, holder: ObjectId) -> bool {
        let _ = (engine, object, holder);
        true
    }

    /// The view that shows `object`, a row's object the model shares, or
    /// keeps its row in step for the one that will show it again
    /// ([`TookFreed::Kept`]).
    fn delegate_shower(&self, engine: &Engine, object: ObjectId) -> Option<ObjectId> {
        let _ = (engine, object);
        None
    }

    /// Whether a view shows a row of this model with `object`, or is
    /// making it to. A view inside such an object has no row of the model:
    /// the row it is in would be in itself.
    fn shows_row_with(&self, object: ObjectId) -> bool {
        let _ = object;
        false
    }

    /// Whether the model keeps what [`ItemModel::keep_delegate_data`] is
    /// given, so a view that shares nothing makes nothing to give it.
    fn keeps_delegate_data(&self) -> bool {
        false
    }

    /// Keeps what the view that made `object` gave it of its row, so that
    /// a view that holds it after that view let go keeps it in step
    /// ([`ItemModel::delegate_data`]).
    fn keep_delegate_data(&self, object: ObjectId, data: Rc<dyn core::any::Any>) {
        let _ = (object, data);
    }

    /// What [`ItemModel::keep_delegate_data`] kept for `object`.
    fn delegate_data(&self, object: ObjectId) -> Option<Rc<dyn core::any::Any>> {
        let _ = object;
        None
    }

    /// The whole tree, for a model of a tree's top level
    /// ([`crate::ItemTree`]): what a `TreeView` shows.
    fn tree(&self) -> Option<Rc<dyn crate::ItemTree>> {
        None
    }
}

/// Which model each view shows (`Engine::shown_models`), and the view's
/// delegates (in_use.rs). Weak, so that it keeps neither alive; an entry
/// goes with its view.
#[derive(Default)]
pub(crate) struct Shown(pub(crate) RefCell<HashMap<ObjectId, ShownBy>>);

impl Shown {
    /// Takes the views among `gone` out, and says which model each had.
    pub(crate) fn forget(&self, gone: &[ObjectId]) -> Vec<(ObjectId, Rc<dyn ItemModel>)> {
        let mut shown = self.0.borrow_mut();
        if shown.is_empty() {
            return Vec::new();
        }
        gone.iter()
            .filter_map(|o| Some((*o, shown.remove(o)?.model.upgrade()?)))
            .collect()
    }
}

/// What is told of something, each `T` in turn.
pub struct Listeners<T> {
    next: Cell<u64>,
    all: RefCell<Vec<(u64, Listener<T>)>>,
}

type Listener<T> = Rc<dyn Fn(&Engine, &T)>;

/// The subscription list of a model that changes.
pub type ModelListeners = Listeners<ModelChange>;

impl<T> Default for Listeners<T> {
    fn default() -> Self {
        Listeners {
            next: Cell::new(0),
            all: RefCell::default(),
        }
    }
}

impl<T> core::fmt::Debug for Listeners<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Listeners")
            .field("len", &self.all.borrow().len())
            .finish()
    }
}

impl<T> Listeners<T> {
    pub fn add(&self, listener: Listener<T>) -> u64 {
        let id = self.next.get() + 1;
        self.next.set(id);
        self.all.borrow_mut().push((id, listener));
        id
    }

    pub fn remove(&self, id: u64) {
        self.all.borrow_mut().retain(|(i, _)| *i != id);
    }

    pub fn is_empty(&self) -> bool {
        self.all.borrow().is_empty()
    }

    /// Tells every listener. A listener may subscribe or unsubscribe.
    pub fn emit(&self, engine: &Engine, change: &T) {
        // Most models have one view, or none.
        let all: smallvec::SmallVec<[Listener<T>; 2]> = {
            let all = self.all.borrow();
            if all.is_empty() {
                return;
            }
            all.iter().map(|(_, l)| l.clone()).collect()
        };
        for l in all {
            l(engine, change);
        }
    }
}

/// A model written in Rust, as QML sees an item model: rows of named
/// roles and the row signals (ARCHITECTURE.md §17).
///
/// The model keeps its own data and says what changed through the
/// [`ModelSignals`] that [`Engine::set_list_model`] (or [`list_model`])
/// returns. Every view, `Repeater` and `Instantiator` given the object as
/// its `model` then follows it.
pub trait LjosListModel {
    fn row_count(&self) -> usize;

    /// The roles a row has, in a stable order: it may grow (say so with
    /// [`ModelSignals::roles_changed`]), never shrink or reorder.
    fn role_names(&self) -> Vec<Atom>;

    /// `undefined` for a row or role the model does not have.
    fn data(&self, row: usize, role: &str) -> Value;

    /// False: the model is read-only, or refused the value. A model that
    /// takes it says so with [`ModelSignals::data_changed`].
    fn set_data(&self, row: usize, role: &str, value: &Value) -> bool {
        let _ = (row, role, value);
        false
    }

    /// [`set_data`](Self::set_data) with the engine, for a model that tells
    /// objects of the change it takes. The default is `set_data`.
    fn write_data(&self, engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        let _ = engine;
        self.set_data(row, role, value)
    }

    /// What identifies the row while it is in the model. The default, its
    /// position, is right only for a model whose rows never move; a view
    /// keeps a row's measured size and the scroll position by this.
    fn row_key(&self, row: usize) -> RowKey {
        row as RowKey
    }
}

/// The row signals of a [`LjosListModel`]: the model calls one around each
/// change, with the same meaning as the signals of Qt's item models.
#[derive(Clone, Debug, Default)]
pub struct ModelSignals(Rc<ModelListeners>);

impl ModelSignals {
    /// Before `count` rows go in at `first`.
    pub fn rows_about_to_be_inserted(&self, engine: &Engine, first: usize, count: usize) {
        self.0
            .emit(engine, &ModelChange::RowsAboutToBeInserted { first, count });
    }

    /// After `count` rows went in at `first`.
    pub fn rows_inserted(&self, engine: &Engine, first: usize, count: usize) {
        self.0
            .emit(engine, &ModelChange::RowsInserted { first, count });
    }

    /// Before the `count` rows from `first` go.
    pub fn rows_about_to_be_removed(&self, engine: &Engine, first: usize, count: usize) {
        self.0
            .emit(engine, &ModelChange::RowsAboutToBeRemoved { first, count });
    }

    /// After the `count` rows from `first` went.
    pub fn rows_removed(&self, engine: &Engine, first: usize, count: usize) {
        self.0
            .emit(engine, &ModelChange::RowsRemoved { first, count });
    }

    /// After the `count` rows from `from` moved to start at `to` (an index
    /// into the model with those rows taken out).
    pub fn rows_moved(&self, engine: &Engine, from: usize, to: usize, count: usize) {
        self.0
            .emit(engine, &ModelChange::RowsMoved { from, to, count });
    }

    /// After roles of `count` rows from `first` changed; no roles means
    /// any of them.
    pub fn data_changed(&self, engine: &Engine, first: usize, count: usize, roles: &[&str]) {
        let roles = roles.iter().map(|r| Atom::intern(r)).collect();
        self.0.emit(
            engine,
            &ModelChange::DataChanged {
                first,
                count,
                roles,
            },
        );
    }

    /// After the model gained roles.
    pub fn roles_changed(&self, engine: &Engine) {
        self.0.emit(engine, &ModelChange::RolesChanged);
    }

    /// After anything else: every row may be different.
    pub fn model_reset(&self, engine: &Engine) {
        self.0.emit(engine, &ModelChange::ModelReset);
    }

    /// Whether any view follows the model.
    pub fn is_watched(&self) -> bool {
        !self.0.is_empty()
    }
}

/// A [`LjosListModel`] as the model interface the views read.
struct NativeModel {
    model: Rc<dyn LjosListModel>,
    listeners: Rc<ModelListeners>,
}

impl ItemModel for NativeModel {
    fn row_count(&self) -> usize {
        self.model.row_count()
    }

    fn role_names(&self) -> Vec<Atom> {
        self.model.role_names()
    }

    fn data(&self, _: &Engine, row: usize, role: &str) -> Value {
        self.model.data(row, role)
    }

    fn set_data(&self, engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        self.model.write_data(engine, row, role, value)
    }

    fn row_key(&self, row: usize) -> RowKey {
        self.model.row_key(row)
    }

    fn model_data(&self, _: &Engine, row: usize) -> Option<Value> {
        // As Qt: a model with one role has that role as `modelData`, and
        // a model with a role of that name has it there.
        match self.model.role_names().as_slice() {
            [only] => Some(self.model.data(row, only)),
            roles if roles.iter().any(|r| r.as_str() == "modelData") => {
                Some(self.model.data(row, "modelData"))
            }
            _ => None,
        }
    }

    fn subscribe(&self, listener: ModelListener) -> u64 {
        self.listeners.add(listener)
    }

    fn unsubscribe(&self, id: u64) {
        self.listeners.remove(id);
    }
}

/// `model` as what a view reads, and the signals it is to send.
pub fn list_model(model: Rc<dyn LjosListModel>) -> (Rc<dyn ItemModel>, ModelSignals) {
    let listeners = Rc::new(ModelListeners::default());
    let signals = ModelSignals(listeners.clone());
    (Rc::new(NativeModel { model, listeners }), signals)
}

/// `model: 5`: rows with nothing but their number.
struct CountModel(usize);

impl ItemModel for CountModel {
    fn row_count(&self) -> usize {
        self.0
    }

    fn role_names(&self) -> Vec<Atom> {
        Vec::new()
    }

    fn data(&self, _: &Engine, _: usize, _: &str) -> Value {
        Value::Undefined
    }

    fn model_data(&self, _: &Engine, row: usize) -> Option<Value> {
        (row < self.0).then_some(Value::Int(row as i32))
    }
}

/// `model: ["a", "b"]`: each row is a value.
struct ValuesModel(Vec<Value>);

impl ItemModel for ValuesModel {
    fn row_count(&self) -> usize {
        self.0.len()
    }

    fn role_names(&self) -> Vec<Atom> {
        Vec::new()
    }

    fn data(&self, _: &Engine, _: usize, _: &str) -> Value {
        Value::Undefined
    }

    fn model_data(&self, _: &Engine, row: usize) -> Option<Value> {
        self.0.get(row).cloned()
    }
}

/// A list of objects, or one object: the properties are the roles.
struct ObjectsModel(Vec<ObjectId>);

impl ItemModel for ObjectsModel {
    fn row_count(&self) -> usize {
        self.0.len()
    }

    fn role_names(&self) -> Vec<Atom> {
        Vec::new()
    }

    fn data(&self, engine: &Engine, row: usize, role: &str) -> Value {
        match self.0.get(row) {
            Some(o) => engine.read_by_name(*o, role),
            None => Value::Undefined,
        }
    }

    fn set_data(&self, engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        self.0
            .get(row)
            .is_some_and(|o| engine.write_by_name(*o, role, value.clone()).is_ok())
    }

    fn model_data(&self, _: &Engine, row: usize) -> Option<Value> {
        self.0.get(row).map(|o| Value::Object(*o))
    }

    fn row_object(&self, row: usize) -> Option<ObjectId> {
        self.0.get(row).copied()
    }
}

/// What a change of an [`ObjectRows`] leaves to tell its objects.
#[derive(Clone, Debug)]
pub struct RowsEdit {
    /// The objects of the rows that went, in row order. One that was in
    /// several rows may still be in others.
    pub gone: Vec<ObjectId>,
    /// The rows that may be another than they were.
    pub places: Range<usize>,
    /// [`ObjectRows::edits`] as this change alone leaves it: when it is
    /// more, who was told of the change made another, and may have put
    /// back what is `gone`.
    pub edits: u64,
}

/// The objects of an [`ObjectRows`], where they are held.
pub type RowObjects<'a> =
    core::iter::Map<core::slice::Iter<'a, (RowKey, ObjectId)>, fn(&(RowKey, ObjectId)) -> ObjectId>;

/// A model whose rows are objects that show themselves: what Qt's
/// `ObjectModel` is to a view. The model does not own the objects.
#[derive(Default)]
pub struct ObjectRows {
    rows: RefCell<Vec<(RowKey, ObjectId)>>,
    next_key: Cell<RowKey>,
    /// How often the rows were changed ([`ObjectRows::edits`]).
    edits: Cell<u64>,
    /// How often [`ObjectRows::difference`] was asked.
    asked: Cell<u64>,
    listeners: ModelListeners,
    /// Which views hold each object, and which shows it: an object is in
    /// one place at a time (Qt 6.12).
    holds: RefCell<HashMap<ObjectId, Hold>>,
    heard: Listeners<DelegateNews>,
}

impl core::fmt::Debug for ObjectRows {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ObjectRows")
            .field("rows", &self.rows.borrow().len())
            .finish()
    }
}

impl ObjectRows {
    pub fn len(&self) -> usize {
        self.rows.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.borrow().is_empty()
    }

    /// The objects, in row order.
    pub fn objects(&self) -> Vec<ObjectId> {
        self.with_objects(|objects| objects.collect())
    }

    /// Reads the objects, in row order, without a copy of them. `read` must
    /// not change the rows.
    pub fn with_objects<R>(&self, read: impl FnOnce(RowObjects<'_>) -> R) -> R {
        let object: fn(&(RowKey, ObjectId)) -> ObjectId = |r| r.1;
        read(self.rows.borrow().iter().map(object))
    }

    pub fn get(&self, row: usize) -> Option<ObjectId> {
        self.rows.borrow().get(row).map(|r| r.1)
    }

    pub fn index_of(&self, object: ObjectId) -> Option<usize> {
        self.rows.borrow().iter().position(|r| r.1 == object)
    }

    /// How often the rows were changed. Who is told of a change may make
    /// another: a caller that has more to do reads here whether one did.
    pub fn edits(&self) -> u64 {
        self.edits.get()
    }

    fn edited(&self) {
        self.edits.set(self.edits.get() + 1);
    }

    /// Has every view that is not in use ([`Engine::put_out_of_use`]) let
    /// go of the objects it holds: it moves them no more.
    pub fn recall(&self, engine: &Engine) {
        let views = {
            let holds = self.holds.borrow();
            holds.values().flat_map(|h| h.holders.clone()).collect()
        };
        engine.recall_rows(views);
    }

    /// Puts `object` in as row `row`, or as the last one when there are
    /// fewer rows.
    pub fn insert(&self, engine: &Engine, row: usize, object: ObjectId) {
        self.insert_run(engine, row, &[object]);
    }

    /// Puts `objects` in from row `row` on, as one change.
    fn insert_run(&self, engine: &Engine, row: usize, objects: &[ObjectId]) {
        let first = {
            let mut rows = self.rows.borrow_mut();
            let first = row.min(rows.len());
            let key = self.next_key.get();
            self.next_key.set(key + objects.len() as RowKey);
            let keyed = (key + 1..).zip(objects.iter().copied());
            rows.splice(first..first, keyed);
            first
        };
        self.edited();
        let count = objects.len();
        self.listeners
            .emit(engine, &ModelChange::RowsInserted { first, count });
        for object in objects {
            // One that was taken out and is back while a view held it still.
            if self.is_held(engine, *object) {
                self.heard.emit(engine, &DelegateNews::Made(*object));
            }
        }
    }

    /// Whether a view holds `object`.
    fn is_held(&self, engine: &Engine, object: ObjectId) -> bool {
        let mut holds = self.holds.borrow_mut();
        holds.get_mut(&object).is_some_and(|h| {
            h.prune(engine);
            !h.holders.is_empty()
        })
    }

    /// Takes `count` rows from `first` out; the result is what they were.
    pub fn remove(&self, engine: &Engine, first: usize, count: usize) -> Vec<ObjectId> {
        let len = self.rows.borrow().len();
        let start = first.min(len);
        let going = first.saturating_add(count).min(len) - start;
        if going > 0 {
            self.listeners.emit(
                engine,
                &ModelChange::RowsAboutToBeRemoved {
                    first: start,
                    count: going,
                },
            );
        }
        let gone: Vec<ObjectId> = {
            let mut rows = self.rows.borrow_mut();
            let first = first.min(rows.len());
            let end = first.saturating_add(count).min(rows.len());
            rows.drain(first..end).map(|r| r.1).collect()
        };
        if !gone.is_empty() {
            self.edited();
            let count = gone.len();
            self.listeners
                .emit(engine, &ModelChange::RowsRemoved { first, count });
        }
        self.tell_gone(engine, &gone);
        gone
    }

    fn tell_gone(&self, engine: &Engine, objects: &[ObjectId]) {
        for object in objects {
            // One that is in another row too still shows that.
            if self.index_of(*object).is_none() {
                self.heard.emit(engine, &DelegateNews::Gone(*object));
            }
        }
    }

    /// Moves `count` rows from `from` so that they start at `to`. False,
    /// and nothing moves, when either range is not in the model.
    pub fn move_rows(&self, engine: &Engine, from: usize, to: usize, count: usize) -> bool {
        {
            let mut rows = self.rows.borrow_mut();
            let fits = |at: usize| at.checked_add(count).is_some_and(|end| end <= rows.len());
            if count == 0 || !fits(from) || !fits(to) {
                return false;
            }
            if from == to {
                return true;
            }
            let moved: Vec<(RowKey, ObjectId)> = rows.drain(from..from + count).collect();
            rows.splice(to..to, moved);
        }
        self.edited();
        self.listeners
            .emit(engine, &ModelChange::RowsMoved { from, to, count });
        true
    }

    /// What to change for the rows to show `want`, or `None` when they do:
    /// [`ObjectRows::follow`] makes the change. Asking also ends a `follow`
    /// that is under way, since that is after an older list.
    pub fn difference(
        &self,
        want: impl DoubleEndedIterator<Item = ObjectId> + Clone,
    ) -> Option<Difference> {
        self.asked.set(self.asked.get() + 1);
        self.with_objects(|now| Difference::between(now, want))
    }

    /// Makes `change`, the last [`ObjectRows::difference`]: the rows it has
    /// no use for go, from the last on, and then each of the others is
    /// moved or put in. A view is told of each step, but of rows that come
    /// where there are none as one: the row it has as its current one stays
    /// that, where the second of them would move it on.
    ///
    /// An object may be in several rows. Only the rows `change` names are
    /// used for what it puts in: one after them stays the row it is.
    ///
    /// Who is told of a step may change the list the rows follow, and they
    /// follow that before it returns. The rest of `change` is then not true
    /// any more, and is left.
    pub fn follow(&self, engine: &Engine, change: &Difference) -> RowsEdit {
        let asked = self.asked.get();
        let mut edits = self.edits();
        let mut gone = Vec::new();
        let first = change.at.min(self.len());
        // Where the rows end that may still be used for `put`.
        let mut end = first.saturating_add(change.gone).min(self.len());
        // How many rows more each object is wanted in.
        let mut wanted: HashMap<ObjectId, usize> = HashMap::new();
        if first < end {
            for object in &change.put {
                *wanted.entry(*object).or_insert(0) += 1;
            }
        }
        for row in (first..end).rev() {
            if self.asked.get() != asked {
                break;
            }
            let Some(object) = self.get(row) else {
                continue;
            };
            match wanted.get_mut(&object) {
                Some(more) if *more > 0 => *more -= 1,
                _ => {
                    gone.extend(self.remove(engine, row, 1));
                    edits += 1;
                    end -= 1;
                }
            }
        }
        let mut put = change.put.as_slice();
        if self.is_empty() && !put.is_empty() && self.asked.get() == asked {
            self.insert_run(engine, 0, put);
            edits += 1;
            put = &[];
        }
        for (i, object) in put.iter().enumerate() {
            if self.asked.get() != asked {
                break;
            }
            let row = first + i;
            let from = {
                let rows = self.rows.borrow();
                let left = rows.get(row..end).unwrap_or_default();
                left.iter().position(|r| r.1 == *object).map(|p| row + p)
            };
            match from {
                Some(from) if from == row => continue,
                Some(from) => {
                    self.move_rows(engine, from, row, 1);
                }
                None => {
                    self.insert(engine, row, *object);
                    end += 1;
                }
            }
            edits += 1;
        }
        gone.reverse();
        let alone = self.asked.get() == asked && self.edits() == edits;
        let places = if alone {
            change.renumbered(self.len())
        } else {
            first..self.len()
        };
        RowsEdit {
            gone,
            places,
            edits,
        }
    }

    pub fn clear(&self, engine: &Engine) {
        if self.rows.borrow().is_empty() {
            return;
        }
        let gone: Vec<ObjectId> = self.rows.take().into_iter().map(|r| r.1).collect();
        self.edited();
        self.listeners.emit(engine, &ModelChange::ModelReset);
        self.tell_gone(engine, &gone);
    }
}

impl ItemModel for ObjectRows {
    fn row_count(&self) -> usize {
        self.rows.borrow().len()
    }

    fn role_names(&self) -> Vec<Atom> {
        Vec::new()
    }

    fn data(&self, engine: &Engine, row: usize, role: &str) -> Value {
        match self.get(row) {
            Some(o) => engine.read_by_name(o, role),
            None => Value::Undefined,
        }
    }

    fn row_key(&self, row: usize) -> RowKey {
        self.rows.borrow().get(row).map_or(0, |r| r.0)
    }

    fn model_data(&self, _: &Engine, row: usize) -> Option<Value> {
        self.get(row).map(Value::Object)
    }

    fn row_object(&self, row: usize) -> Option<ObjectId> {
        self.get(row)
    }

    fn subscribe(&self, listener: ModelListener) -> u64 {
        self.listeners.add(listener)
    }

    fn unsubscribe(&self, id: u64) {
        self.listeners.remove(id);
    }

    fn delegate_source(&self) -> DelegateSource {
        DelegateSource::Rows
    }

    fn shared_delegate(&self, engine: &Engine, row: usize) -> Option<(ObjectId, bool)> {
        let object = self.get(row)?;
        let mut holds = self.holds.borrow_mut();
        let hold = holds.get_mut(&object)?;
        hold.prune(engine);
        if hold.holders.is_empty() {
            holds.remove(&object);
            return None;
        }
        Some((object, hold.shower.is_some()))
    }

    fn hold_delegate(
        &self,
        engine: &Engine,
        _: usize,
        object: ObjectId,
        holder: ObjectId,
        shows: bool,
    ) {
        let first = {
            let mut holds = self.holds.borrow_mut();
            let hold = holds.entry(object).or_insert_with(Hold::new);
            hold.prune(engine);
            let first = hold.holders.is_empty();
            hold.holders.push(holder);
            if shows {
                hold.shower = Some(holder);
            }
            first
        };
        if first {
            self.heard.emit(engine, &DelegateNews::Made(object));
        }
    }

    fn let_go_delegate(&self, engine: &Engine, object: ObjectId, holder: ObjectId) -> LetGo {
        let mut holds = self.holds.borrow_mut();
        let Some(hold) = holds.get_mut(&object) else {
            return LetGo::Last;
        };
        let go = hold.let_go(holder);
        hold.prune(engine);
        if hold.holders.is_empty() {
            holds.remove(&object);
            return LetGo::Last;
        }
        go
    }

    fn shows_delegate(&self, engine: &Engine, object: ObjectId, holder: ObjectId) -> bool {
        let mut holds = self.holds.borrow_mut();
        holds.get_mut(&object).is_none_or(|h| {
            h.prune(engine);
            h.shower == Some(holder)
        })
    }

    fn delegate_shower(&self, engine: &Engine, object: ObjectId) -> Option<ObjectId> {
        let holds = self.holds.borrow();
        holds.get(&object)?.shower.filter(|s| engine.is_alive(*s))
    }

    fn views_changed(&self, engine: &Engine, view: ObjectId) {
        self.heard.emit(engine, &DelegateNews::Views(view));
    }

    fn recall_delegates(&self, engine: &Engine) {
        self.recall(engine);
    }

    fn listen_to_delegates(&self, listener: DelegateListener) -> u64 {
        self.heard.add(listener)
    }

    fn unlisten_to_delegates(&self, id: u64) {
        self.heard.remove(id);
    }
}

/// Called with the row and the delegate a view made for it.
pub type DelegateMade = Rc<dyn Fn(&Engine, usize, ObjectId)>;
/// Called with a delegate that is about to be destroyed.
pub type DelegateGone = Rc<dyn Fn(&Engine, ObjectId)>;

/// Told of an object the view that showed it let go of
/// ([`ItemModel::take_freed_delegates`]), and says what it did with it.
/// With true nobody wants it back; with false the view that let go may, and
/// an object that was placed before that view took it is left to it.
pub type DelegateFreed = Rc<dyn Fn(&Engine, ObjectId, bool) -> TookFreed>;

/// What a view did with an object it was offered ([`DelegateFreed`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TookFreed {
    /// It shows it now.
    Placed,
    /// It leaves it to the view that let go of it and may want it back, and
    /// keeps its row in step until then.
    Kept,
    /// It has nothing to do with it: it is going itself, or has no such
    /// row. The object is offered to the next.
    Refused,
}

/// What becomes of the objects that show a model's rows
/// ([`ItemModel::listen_to_delegates`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelegateNews {
    /// A view makes this one for a row; none of its bindings has run.
    Allocated(ObjectId),
    /// This one shows a row: a view made it, or, for a row that is an
    /// object itself, is the first to have it.
    Made(ObjectId),
    /// It shows none any more: it goes, or its row left the model.
    Gone(ObjectId),
    /// This view was given the model, or has it no more.
    Views(ObjectId),
}

/// Told of [`DelegateNews`].
pub type DelegateListener = Rc<dyn Fn(&Engine, &DelegateNews)>;

/// A model together with the component of its rows' delegates: what Qt's
/// `DelegateModel` is to a view. Every view of it is told to start over
/// when either changes.
///
/// A row is one object, however many views are given the rows: the first
/// view asked for it makes it, and the others hold the same object. It is
/// in one place at a time, and goes when the last view lets go of it
/// (measured on Qt 6.12).
#[derive(Default)]
pub struct DelegateRows {
    model: RefCell<Option<(Rc<dyn ItemModel>, u64)>>,
    component: Cell<Option<ObjectId>>,
    listeners: Rc<ModelListeners>,
    allocated: RefCell<Option<DelegateMade>>,
    made: RefCell<Option<DelegateMade>>,
    gone: RefCell<Option<DelegateGone>>,
    heard: Listeners<DelegateNews>,
    holds: Rc<RefCell<Holds>>,
    /// The objects being made for a row, which no view holds yet.
    making: RefCell<smallvec::SmallVec<[ObjectId; 2]>>,
    guard: RowsGuard,
    /// Who is said to be given a model that is refused.
    named: Cell<Option<(ObjectId, &'static str)>>,
}

/// Which views hold the object of each row of a [`DelegateRows`].
#[derive(Default)]
struct Holds {
    /// The object of each row that has one, by the row's place now.
    at: Vec<Option<ObjectId>>,
    by_object: HashMap<ObjectId, Hold>,
    /// The views that show what they hold once nobody else does.
    takers: HashMap<ObjectId, DelegateFreed>,
    /// The views whose `destroyed` is heard: one that goes without
    /// letting go passes on what it showed.
    watched: HashSet<ObjectId>,
}

struct Hold {
    /// One entry per hold: a view may hold an object twice.
    holders: Vec<ObjectId>,
    /// The view that placed it, while it is there; the one that keeps its
    /// row in step while it is [`Hold::away`] ([`TookFreed::Kept`]).
    shower: Option<ObjectId>,
    /// The view that let go of it because its row is out of sight, and
    /// will ask for it again: nobody shows it meanwhile.
    away: Option<ObjectId>,
    /// Its row's place in [`Holds::at`], while it is there.
    row: Option<usize>,
    /// What the view that made it gave it of its row.
    data: Option<Rc<dyn core::any::Any>>,
}

impl Hold {
    fn new() -> Self {
        Hold {
            holders: Vec::new(),
            shower: None,
            away: None,
            row: None,
            data: None,
        }
    }

    /// Forgets the holders that are gone without letting go.
    fn prune(&mut self, engine: &Engine) {
        self.holders.retain(|h| engine.is_alive(*h));
        if self.shower.is_some_and(|h| !engine.is_alive(h)) {
            self.shower = None;
        }
    }

    /// `holder` lets go: [`LetGo::Shown`] if it showed it, else
    /// [`LetGo::Held`]. Whether it was the last is for the caller.
    fn let_go(&mut self, holder: ObjectId) -> LetGo {
        if let Some(i) = self.holders.iter().position(|h| *h == holder) {
            self.holders.remove(i);
        }
        if self.shower == Some(holder) {
            self.shower = None;
            LetGo::Shown
        } else {
            LetGo::Held
        }
    }
}

impl Holds {
    /// Moves the objects' places as `change` moved the rows. Every other
    /// change leaves no row where it was: the objects made so far are
    /// still held, and given to no view that asks again.
    fn follow(&mut self, change: &ModelChange) {
        self.follow_rows(change);
        let at = &mut self.at;
        match *change {
            ModelChange::RowsInserted { first, count } => {
                if first < at.len() {
                    at.splice(first..first, core::iter::repeat_n(None, count));
                }
            }
            ModelChange::RowsRemoved { first, count } => {
                let end = first.saturating_add(count).min(at.len());
                if first < end {
                    at.drain(first..end);
                }
            }
            ModelChange::RowsMoved { from, to, count } => {
                let end = from.saturating_add(count);
                at.resize(at.len().max(end).max(to.saturating_add(count)), None);
                let moved: Vec<_> = at.drain(from..end).collect();
                at.splice(to..to, moved);
            }
            ModelChange::RowsAboutToBeInserted { .. }
            | ModelChange::RowsAboutToBeRemoved { .. }
            | ModelChange::DataChanged { .. }
            | ModelChange::RolesChanged => {}
            ModelChange::ModelReset => at.clear(),
        }
    }

    /// Moves each object's own record of its place as [`Holds::follow`]
    /// moves the places.
    fn follow_rows(&mut self, change: &ModelChange) {
        let to = |r: usize| -> Option<usize> {
            match *change {
                ModelChange::RowsInserted { first, count } => {
                    Some(if r >= first { r + count } else { r })
                }
                ModelChange::RowsRemoved { first, count } => {
                    let end = first.saturating_add(count);
                    match r {
                        r if r < first => Some(r),
                        r if r < end => None,
                        r => Some(r - count),
                    }
                }
                ModelChange::RowsMoved { from, to, count } => {
                    if r >= from && r < from + count {
                        return Some(to + (r - from));
                    }
                    let without = if r >= from + count { r - count } else { r };
                    Some(if without >= to {
                        without + count
                    } else {
                        without
                    })
                }
                ModelChange::ModelReset => None,
                _ => Some(r),
            }
        };
        if matches!(
            change,
            ModelChange::RowsAboutToBeInserted { .. }
                | ModelChange::RowsAboutToBeRemoved { .. }
                | ModelChange::DataChanged { .. }
                | ModelChange::RolesChanged
        ) {
            return;
        }
        for hold in self.by_object.values_mut() {
            hold.row = hold.row.and_then(to);
        }
    }

    /// Forgets the holders that are gone without letting go; an object
    /// none holds any more is no row's.
    fn prune(&mut self, engine: &Engine, object: ObjectId) -> bool {
        let Some(hold) = self.by_object.get_mut(&object) else {
            return false;
        };
        hold.prune(engine);
        if !hold.holders.is_empty() && engine.is_alive(object) {
            return true;
        }
        let row = hold.row;
        self.by_object.remove(&object);
        self.forget(object, row);
        false
    }

    /// Clears the place of `object`, which its hold says is `row`.
    fn forget(&mut self, object: ObjectId, row: Option<usize>) {
        if let Some(slot) = row.and_then(|r| self.at.get_mut(r))
            && *slot == Some(object)
        {
            *slot = None;
        }
    }

    /// Who owns `object`: a view that takes it once freed, so that it
    /// outlives the view showing it, else that view, else any holder. A
    /// taker on its way out would take the object with it.
    fn keeper(&self, engine: &Engine, object: ObjectId) -> Option<ObjectId> {
        let hold = self.by_object.get(&object)?;
        hold.holders
            .iter()
            .find(|h| self.takers.contains_key(*h) && !engine.is_going(**h))
            .or(hold.shower.as_ref())
            .or(hold.holders.first())
            .copied()
    }

    /// The view that shows `object` while another view holds it, when
    /// its going is not heard yet: the object outlives it.
    fn unwatched_shower(&mut self, object: ObjectId) -> Option<ObjectId> {
        let hold = self.by_object.get(&object)?;
        let shower = hold.shower?;
        if !hold.holders.iter().any(|h| *h != shower) {
            return None;
        }
        self.watched.insert(shower).then_some(shower)
    }
}

/// Makes `object`'s keeper its owner, and hears its shower go.
fn keep(engine: &Engine, holds: &Rc<RefCell<Holds>>, object: ObjectId) {
    let (keeper, watch) = {
        let mut h = holds.borrow_mut();
        (h.keeper(engine, object), h.unwatched_shower(object))
    };
    if let Some(keeper) = keeper
        && engine.owner(object) != Some(keeper)
    {
        let _ = engine.set_owner(object, Some(keeper));
    }
    if let Some(shower) = watch {
        let weak = Rc::downgrade(holds);
        let heard = engine.connect(shower, crate::SignalIndex::DESTROYED, move |e, _| {
            if let Some(holds) = weak.upgrade() {
                shower_gone(e, &holds, shower);
            }
        });
        if heard.is_err() {
            holds.borrow_mut().watched.remove(&shower);
        }
    }
}

/// `shower` goes, still alive, with what it showed: each of those, and
/// each it had out of sight, passes to a view that still holds it, which
/// owns it from now on and, if it takes freed objects, shows it. What no
/// other view holds goes with it.
fn shower_gone(engine: &Engine, holds: &Rc<RefCell<Holds>>, shower: ObjectId) {
    holds.borrow_mut().watched.remove(&shower);
    let freed = freed_by(holds, shower, |hold| {
        let showed = hold.shower == Some(shower);
        if showed {
            hold.shower = None;
            hold.holders.retain(|v| *v != shower);
        }
        showed
    });
    for object in freed {
        keep(engine, holds, object);
        pass_on(engine, holds, object, None);
    }
}

/// The objects `view` had out of sight, which are nobody's to show now, and
/// those `also` says, in the order of their rows.
fn freed_by(
    holds: &Rc<RefCell<Holds>>,
    view: ObjectId,
    also: impl Fn(&mut Hold) -> bool,
) -> Vec<ObjectId> {
    let mut h = holds.borrow_mut();
    let mut freed: Vec<(Option<usize>, ObjectId)> = Vec::new();
    for (object, hold) in h.by_object.iter_mut() {
        let away = hold.away == Some(view);
        if away {
            hold.away = None;
            hold.shower = None;
        }
        if also(hold) || away {
            freed.push((hold.row, *object));
        }
    }
    freed.sort_unstable();
    freed.into_iter().map(|(_, o)| o).collect()
}

/// Gives `object`, which nobody shows, to the first view that holds it and
/// takes it, when only views that take freed objects hold it. `wants_back` is as for
/// [`ItemModel::pass_on_delegate`].
fn pass_on(
    engine: &Engine,
    holds: &Rc<RefCell<Holds>>,
    object: ObjectId,
    wants_back: Option<ObjectId>,
) {
    let mut asked: Vec<ObjectId> = Vec::new();
    while let Some((holder, taker, for_good)) =
        next_taker(engine, holds, object, wants_back, &asked)
    {
        keep(engine, holds, object);
        let took = taker(engine, object, for_good);
        if let Some(hold) = holds.borrow_mut().by_object.get_mut(&object) {
            match took {
                TookFreed::Placed => hold.away = None,
                TookFreed::Kept => {}
                TookFreed::Refused if hold.shower == Some(holder) => hold.shower = None,
                TookFreed::Refused => {}
            }
        }
        if took != TookFreed::Refused {
            return;
        }
        asked.push(holder);
    }
    // Whom it was offered to last may own it, as the one that would show it.
    if !asked.is_empty() {
        keep(engine, holds, object);
    }
}

/// The next view to offer `object` to, after those `asked`, and whether it
/// is for good. It counts as the one that shows the object from here on, as
/// it is asked about its rows while it places them: a refusal takes that
/// back.
fn next_taker(
    engine: &Engine,
    holds: &Rc<RefCell<Holds>>,
    object: ObjectId,
    wants_back: Option<ObjectId>,
    asked: &[ObjectId],
) -> Option<(ObjectId, DelegateFreed, bool)> {
    let mut h = holds.borrow_mut();
    if !h.prune(engine, object) {
        return None;
    }
    let Holds {
        by_object, takers, ..
    } = &mut *h;
    // One whose row left the model is on its way out in every view.
    let hold = by_object
        .get_mut(&object)
        .filter(|h| h.shower.is_none() && h.row.is_some())?;
    hold.away = hold.away.or(wants_back);
    // A view that holds it and takes nothing (a Repeater) keeps it out of
    // sight, as Qt 6.12 does: only a row nobody else holds is taken.
    if !hold.holders.iter().all(|v| takers.contains_key(v)) {
        return None;
    }
    let (holder, take) = hold
        .holders
        .iter()
        .filter(|h| !asked.contains(*h))
        .find_map(|h| Some((*h, takers.get(h)?.clone())))?;
    hold.shower = Some(holder);
    Some((holder, take, hold.away.is_none()))
}

impl core::fmt::Debug for DelegateRows {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("DelegateRows")
            .field("rows", &self.row_count())
            .field("component", &self.component.get())
            .finish()
    }
}

impl Drop for DelegateRows {
    fn drop(&mut self) {
        if let Some((m, id)) = self.model.get_mut().take() {
            m.unsubscribe(id);
        }
    }
}

impl DelegateRows {
    /// The model the rows are read from.
    pub fn model(&self) -> Option<Rc<dyn ItemModel>> {
        self.model.borrow().as_ref().map(|m| m.0.clone())
    }

    /// Names the object these rows are of, and its type, in the warning
    /// that a model is refused ([`DelegateRows::set_model`]).
    pub fn name(&self, object: ObjectId, type_name: &'static str) {
        self.named.set(Some((object, type_name)));
    }

    /// Reads the rows from `model`. One that has its own from here is
    /// refused, with a warning, until it has them from elsewhere
    /// ([`RowsGuard`]).
    pub fn set_model(self: &Rc<Self>, engine: &Engine, model: Option<Rc<dyn ItemModel>>) {
        let (object, type_name) = self.named.get().unzip();
        let reader = Reader {
            model: self.clone(),
            object,
            type_name: type_name.unwrap_or("DelegateModel"),
            given: "its model",
        };
        let weak = Rc::downgrade(self);
        let model = self.guard.admit(engine, model, reader, move |e, m| {
            if let Some(rows) = weak.upgrade() {
                rows.set_model(e, Some(m));
            }
        });
        if model.is_none() && self.model.borrow().is_none() {
            return;
        }
        let subscribed = model.map(|m| {
            let listeners = Rc::downgrade(&self.listeners);
            let holds = Rc::downgrade(&self.holds);
            let id = m.subscribe(Rc::new(move |e: &Engine, c: &ModelChange| {
                // Before the views hear of it: what they ask for then is
                // where the change put it.
                if let Some(h) = holds.upgrade() {
                    h.borrow_mut().follow(c);
                }
                if let Some(l) = listeners.upgrade() {
                    l.emit(e, c);
                }
            }));
            (m, id)
        });
        let old = self.model.replace(subscribed);
        if let Some((m, id)) = old {
            m.unsubscribe(id);
        }
        self.reset(engine);
    }

    /// Every view starts over, and none is given an object made before.
    fn reset(&self, engine: &Engine) {
        self.holds.borrow_mut().follow(&ModelChange::ModelReset);
        self.listeners.emit(engine, &ModelChange::ModelReset);
    }

    pub fn component(&self) -> Option<ObjectId> {
        self.component.get()
    }

    pub fn set_component(&self, engine: &Engine, component: Option<ObjectId>) {
        if self.component.replace(component) != component {
            self.reset(engine);
        }
    }

    /// Has every view that is not in use ([`Engine::put_out_of_use`]) let
    /// go of the rows it holds: what holds them too and takes freed rows
    /// shows them now.
    pub fn recall(&self, engine: &Engine) {
        let views = {
            let holds = self.holds.borrow();
            let all = holds.by_object.values();
            let all = all.flat_map(|h| h.holders.iter().chain(&h.away));
            // One that takes freed rows is who they are called back for.
            all.filter(|v| !holds.takers.contains_key(*v))
                .copied()
                .collect()
        };
        engine.recall_rows(views);
    }

    /// What is told of every delegate a view makes of the component, and
    /// of every one that goes.
    pub fn on_delegates(&self, made: Option<DelegateMade>, gone: Option<DelegateGone>) {
        *self.made.borrow_mut() = made;
        *self.gone.borrow_mut() = gone;
    }

    /// What is told of a delegate before its bindings run: early enough
    /// for what the delegate itself asks about its place.
    pub fn on_allocated(&self, allocated: Option<DelegateMade>) {
        *self.allocated.borrow_mut() = allocated;
    }
}

impl ItemModel for DelegateRows {
    fn row_count(&self) -> usize {
        self.model().map_or(0, |m| m.row_count())
    }

    fn role_names(&self) -> Vec<Atom> {
        self.model().map_or_else(Vec::new, |m| m.role_names())
    }

    fn data(&self, engine: &Engine, row: usize, role: &str) -> Value {
        match self.model() {
            Some(m) => m.data(engine, row, role),
            None => Value::Undefined,
        }
    }

    fn set_data(&self, engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        self.model()
            .is_some_and(|m| m.set_data(engine, row, role, value))
    }

    fn rows_from(&self) -> Option<Rc<dyn ItemModel>> {
        self.model()
    }

    fn row_key(&self, row: usize) -> RowKey {
        self.model().map_or(row as RowKey, |m| m.row_key(row))
    }

    fn shown_index(&self, row: usize) -> i32 {
        self.model().map_or(row as i32, |m| m.shown_index(row))
    }

    fn row_of_index(
        &self,
        engine: &Engine,
        index: i32,
        delegate: Option<ObjectId>,
    ) -> Option<usize> {
        self.model()?.row_of_index(engine, index, delegate)
    }

    fn model_data(&self, engine: &Engine, row: usize) -> Option<Value> {
        self.model()?.model_data(engine, row)
    }

    fn row_object(&self, row: usize) -> Option<ObjectId> {
        self.model()?.row_object(row)
    }

    fn subscribe(&self, listener: ModelListener) -> u64 {
        self.listeners.add(listener)
    }

    fn unsubscribe(&self, id: u64) {
        self.listeners.remove(id);
    }

    fn delegate_source(&self) -> DelegateSource {
        DelegateSource::Component(self.component.get())
    }

    fn delegate_allocated(&self, engine: &Engine, row: usize, object: ObjectId) {
        {
            let mut making = self.making.borrow_mut();
            // One whose making failed went without a word.
            making.retain(|o| engine.is_alive(*o));
            making.push(object);
        }
        let allocated = self.allocated.borrow().clone();
        if let Some(allocated) = allocated {
            allocated(engine, row, object);
        }
        self.heard.emit(engine, &DelegateNews::Allocated(object));
    }

    fn delegate_made(&self, engine: &Engine, row: usize, object: ObjectId) {
        let made = self.made.borrow().clone();
        if let Some(made) = made {
            made(engine, row, object);
        }
        self.heard.emit(engine, &DelegateNews::Made(object));
    }

    fn delegate_retained(&self, engine: &Engine, object: ObjectId) -> bool {
        self.model()
            .is_some_and(|m| m.delegate_retained(engine, object))
    }

    fn delegate_gone(&self, engine: &Engine, object: ObjectId) {
        self.making.borrow_mut().retain(|o| *o != object);
        let gone = self.gone.borrow().clone();
        if let Some(gone) = gone {
            gone(engine, object);
        }
        self.heard.emit(engine, &DelegateNews::Gone(object));
    }

    fn shared_delegate(&self, engine: &Engine, row: usize) -> Option<(ObjectId, bool)> {
        let mut holds = self.holds.borrow_mut();
        let object = holds.at.get(row).copied().flatten()?;
        if !holds.prune(engine, object) {
            return None;
        }
        let shown = holds.by_object.get(&object)?.shower.is_some();
        Some((object, shown))
    }

    fn hold_delegate(
        &self,
        engine: &Engine,
        row: usize,
        object: ObjectId,
        holder: ObjectId,
        shows: bool,
    ) {
        self.making.borrow_mut().retain(|o| *o != object);
        {
            let mut holds = self.holds.borrow_mut();
            holds.prune(engine, object);
            if holds.at.len() <= row {
                holds.at.resize(row + 1, None);
            }
            holds.at[row] = Some(object);
            let hold = holds.by_object.entry(object).or_insert_with(Hold::new);
            let old = hold.row.replace(row).filter(|r| *r != row);
            hold.holders.push(holder);
            if shows {
                hold.shower = Some(holder);
                hold.away = None;
            }
            holds.forget(object, old);
        }
        // The one that made it may go before the others let go.
        keep(engine, &self.holds, object);
    }

    fn let_go_delegate(&self, engine: &Engine, object: ObjectId, holder: ObjectId) -> LetGo {
        let go = {
            let mut holds = self.holds.borrow_mut();
            let Some(hold) = holds.by_object.get_mut(&object) else {
                return LetGo::Last;
            };
            let go = hold.let_go(holder);
            if !holds.prune(engine, object) {
                return LetGo::Last;
            }
            go
        };
        keep(engine, &self.holds, object);
        go
    }

    fn take_freed_delegates(&self, holder: ObjectId, take: Option<DelegateFreed>) {
        let mut holds = self.holds.borrow_mut();
        match take {
            Some(take) => holds.takers.insert(holder, take),
            None => holds.takers.remove(&holder),
        };
    }

    fn pass_on_delegate(&self, engine: &Engine, object: ObjectId, wants_back: Option<ObjectId>) {
        pass_on(engine, &self.holds, object, wants_back);
    }

    fn wants_none_back(&self, engine: &Engine, holder: ObjectId) {
        for object in freed_by(&self.holds, holder, |_| false) {
            pass_on(engine, &self.holds, object, None);
        }
    }

    fn views_changed(&self, engine: &Engine, view: ObjectId) {
        self.heard.emit(engine, &DelegateNews::Views(view));
    }

    fn recall_delegates(&self, engine: &Engine) {
        self.recall(engine);
    }

    fn listen_to_delegates(&self, listener: DelegateListener) -> u64 {
        self.heard.add(listener)
    }

    fn unlisten_to_delegates(&self, id: u64) {
        self.heard.remove(id);
    }

    fn shows_delegate(&self, engine: &Engine, object: ObjectId, holder: ObjectId) -> bool {
        let mut holds = self.holds.borrow_mut();
        if !holds.prune(engine, object) {
            return true;
        }
        holds
            .by_object
            .get(&object)
            .is_none_or(|h| h.shower == Some(holder))
    }

    fn delegate_shower(&self, engine: &Engine, object: ObjectId) -> Option<ObjectId> {
        let holds = self.holds.borrow();
        let hold = holds.by_object.get(&object)?;
        hold.shower.filter(|s| engine.is_alive(*s))
    }

    fn shows_row_with(&self, object: ObjectId) -> bool {
        self.making.borrow().contains(&object)
            || self.holds.borrow().by_object.contains_key(&object)
    }

    fn keeps_delegate_data(&self) -> bool {
        true
    }

    fn keep_delegate_data(&self, object: ObjectId, data: Rc<dyn core::any::Any>) {
        if let Some(h) = self.holds.borrow_mut().by_object.get_mut(&object) {
            h.data = Some(data);
        }
    }

    fn delegate_data(&self, object: ObjectId) -> Option<Rc<dyn core::any::Any>> {
        self.holds.borrow().by_object.get(&object)?.data.clone()
    }
}

/// The native part of a row object: it has no properties of its own, so
/// a role may have any name (`objectName` too).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQml.Models", name = "ModelRow")]
pub(crate) struct ModelRow {}

/// The type of a row object, and where its properties are.
#[derive(Debug)]
pub(crate) struct RowShape {
    pub(crate) meta: MetaRef,
    pub(crate) index: Option<PropIndex>,
    pub(crate) model: Option<PropIndex>,
    pub(crate) model_data: Option<PropIndex>,
    /// `row` and `column`, which read `index`; none that is a role's.
    pub(crate) place: [Option<PropIndex>; 2],
    /// One property per role, in role order. A role named like one of
    /// `index`, `model` and `modelData` has none.
    pub(crate) roles: Vec<(Atom, PropIndex)>,
    /// One property per member of a row that is a JS object, for a
    /// delegate that requires `model`: `model.label` reads the row's
    /// `label`, as in Qt 6.11.2 (found by running qml6). Not roles: a
    /// write to one stays in the delegate, as it does in Qt.
    pub(crate) members: Vec<(Atom, PropIndex)>,
}

impl RowShape {
    pub(crate) fn role(&self, name: &str) -> Option<PropIndex> {
        self.roles.iter().find(|(n, _)| n == name).map(|(_, p)| *p)
    }

    fn of(meta: MetaRef, roles: &[Atom], kind: RowKind) -> Arc<RowShape> {
        Arc::new(Self::build(meta, roles, kind))
    }

    fn build(meta: MetaRef, roles: &[Atom], kind: RowKind) -> RowShape {
        let own = |name: &str| match kind {
            RowKind::Delegate => meta.property_index(name),
            RowKind::Element => None,
        };
        RowShape {
            index: own("index"),
            model: own("model"),
            model_data: own("modelData"),
            place: PLACE.map(|n| {
                let every = row_meta(kind, &[]).property_index(n);
                every.filter(|p| meta.property_index(n) == Some(*p))
            }),
            roles: roles
                .iter()
                .filter(|r| kind == RowKind::Element || !RESERVED.contains(&r.as_str()))
                .filter_map(|r| Some((r.clone(), meta.property_index(r)?)))
                .collect(),
            members: Vec::new(),
            meta,
        }
    }
}

/// A row object made by [`Engine::make_row`].
#[derive(Clone, Debug)]
pub(crate) struct RowObject {
    pub(crate) id: ObjectId,
    pub(crate) shape: Arc<RowShape>,
    /// Its role properties are aliases of the row's object: there is
    /// nothing to keep up to date.
    pub(crate) aliased: bool,
    /// A row with no value of its own is its own `modelData`.
    pub(crate) row_is_model_data: bool,
}

impl RowObject {
    /// `modelData` of row `i`: the model's value for it, or else the row
    /// object itself where the delegate takes it so.
    pub(crate) fn model_data(&self, engine: &Engine, model: &Rc<dyn ItemModel>, i: usize) -> Value {
        model
            .model_data(engine, i)
            .unwrap_or(if self.row_is_model_data {
                Value::Object(self.id)
            } else {
                Value::Undefined
            })
    }
}

/// What a row object is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum RowKind {
    /// The row a delegate sees: `index`, `model`, `modelData` and roles.
    Delegate,
    /// What `ListModel.get()` returns: roles only.
    Element,
}

/// The names a delegate's row object has whatever the model.
const RESERVED: [&str; 3] = ["index", "model", "modelData"];

/// Where the row is in the model, as `model.row` and `model.column`. A role
/// of the name takes its place; a member of a row that is an object does
/// not (Qt 6.11.2, found by running qml6).
const PLACE: [&str; 2] = ["row", "column"];

/// Whether a row that is an object or a JS object shows no member of its
/// own by `name`.
fn is_rows_own(name: &Atom) -> bool {
    RESERVED.contains(&name.as_str()) || PLACE.contains(&name.as_str())
}

/// The column of a row shown by a view that is no table, whose index is
/// `index`: the first, and none once the row has left the model.
pub(crate) fn column_of(index: &Value) -> Value {
    let gone = index.as_number().is_some_and(|i| i < 0.0);
    Value::Int(if gone { -1 } else { 0 })
}

ljos_runtime::local! {
    /// Row types by role list. A type derives from the one for the list
    /// without its last role, so when a model gains a role the row
    /// objects it has can take the wider type in place.
    static ROW_METAS: RefCell<HashMap<(RowKind, Vec<Atom>), MetaRef>> =
        RefCell::new(HashMap::new());
    /// Row types of object rows, by the address of the object's type. The
    /// type is kept so the address stays its.
    static OBJECT_ROW_METAS: RefCell<HashMap<usize, (MetaRef, Arc<RowShape>)>> =
        RefCell::new(HashMap::new());
    /// Row types of rows that are JS objects, by member list.
    static MEMBER_ROW_SHAPES: RefCell<HashMap<Vec<Atom>, Arc<RowShape>>> =
        RefCell::new(HashMap::new());
}

fn row_meta(kind: RowKind, roles: &[Atom]) -> MetaRef {
    if let Some(m) = ROW_METAS.with(|c| c.borrow().get(&(kind, roles.to_vec())).cloned()) {
        return m;
    }
    let var =
        |b: MetaBuilder, name: &str| b.property(name, TypeTag::Var, PropertyFlags::empty(), true);
    let meta = match roles.split_last() {
        None => {
            let b = MetaBuilder::new("ModelRow")
                .base(MetaRef::Static(<ModelRow as LjosType>::static_meta()));
            match kind {
                RowKind::Delegate => {
                    let fixed = PropertyFlags::READONLY;
                    let b = b.property("index", TypeTag::Var, fixed, true).property(
                        "model",
                        TypeTag::Var,
                        fixed,
                        true,
                    );
                    let member = PropertyFlags::MEMBER_ONLY;
                    var(b, "modelData")
                        .reading("row", TypeTag::Int, member, "index", Value::clone)
                        .reading("column", TypeTag::Int, member, "index", column_of)
                        .build_shared()
                }
                RowKind::Element => b.build_shared(),
            }
        }
        Some((last, rest)) => {
            let base = row_meta(kind, rest);
            let b = MetaBuilder::new("ModelRow").base(base.clone());
            let taken = kind == RowKind::Delegate && RESERVED.contains(&last.as_str());
            if taken || base.property_in_scope(last).is_some() {
                b.build_shared()
            } else {
                var(b, last).build_shared()
            }
        }
    };
    ROW_METAS.with(|c| {
        c.borrow_mut().insert((kind, roles.to_vec()), meta.clone());
    });
    meta
}

/// The row type for a model with `roles`.
pub(crate) fn row_shape(kind: RowKind, roles: &[Atom]) -> Arc<RowShape> {
    RowShape::of(row_meta(kind, roles), roles, kind)
}

/// The row type for a row of a model without roles that is a JS object
/// with `members`: the names every row has and one property per member.
pub(crate) fn member_row_shape(members: &[Atom]) -> Arc<RowShape> {
    if let Some(s) = MEMBER_ROW_SHAPES.with(|c| c.borrow().get(members).cloned()) {
        return s;
    }
    let names: Vec<Atom> = members
        .iter()
        .filter(|n| !is_rows_own(n))
        .cloned()
        .collect();
    let meta = row_meta(RowKind::Delegate, &names);
    let shape = Arc::new(RowShape {
        members: names
            .iter()
            .filter_map(|n| Some((n.clone(), meta.property_index(n)?)))
            .collect(),
        ..RowShape::build(meta, &[], RowKind::Delegate)
    });
    MEMBER_ROW_SHAPES.with(|c| {
        c.borrow_mut().insert(members.to_vec(), shape.clone());
    });
    shape
}

/// The row type for a row that is an object of type `source`: the names
/// every row has, and an alias for each of the object's properties.
fn object_row_shape(source: &MetaRef) -> Arc<RowShape> {
    let key = core::ptr::from_ref::<crate::meta::MetaObject>(source) as usize;
    if let Some(s) = OBJECT_ROW_METAS.with(|c| c.borrow().get(&key).map(|(_, s)| s.clone())) {
        return s;
    }
    let names: Vec<Atom> = source
        .properties
        .iter()
        .map(|p| p.name.clone())
        .filter(|n| !is_rows_own(n))
        .collect();
    let mut b = MetaBuilder::new("ModelRow").base(row_meta(RowKind::Delegate, &[]));
    for n in &names {
        b = b.property(n, TypeTag::Var, PropertyFlags::ALIAS, false);
    }
    let shape = RowShape::of(b.build_shared(), &names, RowKind::Delegate);
    OBJECT_ROW_METAS.with(|c| {
        c.borrow_mut().insert(key, (source.clone(), shape.clone()));
    });
    shape
}

impl Engine {
    /// The model `v` is to a view: what `model: v` means.
    ///
    /// - `null`, `undefined`: no rows;
    /// - a number: that many rows, each with its number as `modelData`
    ///   (a negative one is none, with Qt's warning written in the name of
    ///   `view`);
    /// - a list of objects, or one object: a row per object, whose
    ///   properties are the roles;
    /// - any other list, or a string (a row per character): the rows'
    ///   `modelData`;
    /// - a `ListModel`, or an object given a model with
    ///   [`Engine::set_object_model`]: that model.
    pub fn model_from_value(&self, v: &Value, view: Option<ObjectId>) -> Rc<dyn ItemModel> {
        let count = |n: f64| -> Rc<dyn ItemModel> {
            if n < 0.0 {
                let at = view.and_then(|o| self.declared_at(o)).unwrap_or_default();
                let ty = view.and_then(|o| self.meta_of(o)).and_then(|m| {
                    m.chain()
                        .find(|m| m.module.is_some())
                        .map(|m| m.name.clone())
                });
                let ty = ty.map(|t| format!("QML {t}: ")).unwrap_or_default();
                self.warn(format!(
                    "{at}{ty}Model size of {} is less than 0",
                    crate::number::number_to_string(n)
                ));
            }
            // Qt rounds: `model: 2.7` is three rows.
            let n = if n.is_finite() {
                n.round().max(0.0)
            } else {
                0.0
            };
            Rc::new(CountModel(n as usize))
        };
        match v {
            Value::Undefined | Value::Null => Rc::new(CountModel(0)),
            Value::Bool(b) => Rc::new(CountModel(usize::from(*b))),
            Value::Int(n) => count(f64::from(*n)),
            Value::Real(n) => count(*n),
            Value::String(s) => Rc::new(ValuesModel(
                s.chars().map(|c| Value::string(c.to_string())).collect(),
            )),
            Value::List(l) => {
                let objects: Option<Vec<ObjectId>> = l.iter().map(Value::as_object).collect();
                match objects {
                    Some(o) if !o.is_empty() => Rc::new(ObjectsModel(o)),
                    _ => Rc::new(ValuesModel(l.to_vec())),
                }
            }
            Value::Object(o) => match self.object_model(*o) {
                Some(m) => m,
                // Nothing yet: what the object is to a view is known once
                // it is complete, and a view that tracked it
                // ([`Engine::track_model`]) resolves it again then.
                None if self.completes_later(*o) => Rc::new(CountModel(0)),
                None if self.is_alive(*o) => Rc::new(ObjectsModel(vec![*o])),
                None => Rc::new(CountModel(0)),
            },
            other => Rc::new(ValuesModel(vec![other.clone()])),
        }
    }

    /// `v` as a view keeps it to ask [`Engine::same_model`] of the next
    /// one: an array a script holds as it is now, as qml6 keeps a copy
    /// (an array pushed to and given again is the model it was).
    pub fn model_snapshot(&self, v: &Value) -> Value {
        self.plain(v)
    }

    /// Whether `new` is the model `old` (a [`Engine::model_snapshot`])
    /// is, so that a view given it keeps its delegates, as qml6's views
    /// do: arrays are the same when their items are, objects when their
    /// fields are (in any order), and items compare loosely (`1` is
    /// `true` and `"1"`, not `"1.0"`; `NaN` is nothing, `null` is not
    /// `undefined`).
    pub fn same_model(&self, old: &Value, new: &Value) -> bool {
        self.same_model_at(old, &self.plain(new), 0)
    }

    fn same_model_at(&self, a: &Value, b: &Value, depth: u32) -> bool {
        if depth > 64 {
            return false;
        }
        let item = |x: &Value, y: &Value| self.same_model_at(x, &self.plain(y), depth + 1);
        match (a, b) {
            (Value::Js(x), Value::Js(y)) if x == y => true,
            (Value::List(x), Value::List(y)) => {
                x.len() == y.len() && x.iter().zip(y.iter()).all(|(x, y)| item(&self.plain(x), y))
            }
            (Value::Js(_) | Value::Map(_), Value::Js(_) | Value::Map(_)) => {
                let (Some(x), Some(y)) = (self.fields(a), self.fields(b)) else {
                    return false;
                };
                x.len() == y.len()
                    && x.iter().all(|(k, v)| {
                        y.iter()
                            .find(|(l, _)| l == k)
                            .is_some_and(|(_, w)| item(&self.plain(v), w))
                    })
            }
            _ => loosely_equal(a, b),
        }
    }

    /// The fields of a record or of a plain JS object; `None` for a
    /// function, which is only itself.
    pub(crate) fn fields(&self, v: &Value) -> Option<Vec<(String, Value)>> {
        match v {
            Value::Map(m) => Some(m.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()),
            Value::Js(_) if self.is_callable(v) => None,
            Value::Js(_) => Some(self.js_object_entries(v)),
            _ => None,
        }
    }

    /// Role `role` of row `row` of `model`, as a view that is given the
    /// name of a role reads it (`section.property`, `textRole`, a
    /// chooser's `role`). A row that is one value has its roles in the
    /// value: the properties of an object, the fields of a JS object or a
    /// value type, and `modelData`, which is the value itself.
    /// [`Engine::role_text`] is its text.
    pub fn row_role(&self, model: &dyn ItemModel, row: usize, role: &str) -> Value {
        match model.data(self, row, role) {
            Value::Undefined => {}
            v => return v,
        }
        let Some(value) = model.model_data(self, row) else {
            return Value::Undefined;
        };
        if role == "modelData" {
            return value;
        }
        match &value {
            Value::Object(o) => self.read_by_name(*o, role),
            Value::Js(_) => self.js_own_member(&value, role),
            Value::Map(fields) => fields
                .iter()
                .find(|(k, _)| k == role)
                .map(|(_, v)| v.clone())
                .unwrap_or_default(),
            // Their members (a `length`, a font's `family`) are a script's to
            // read and no role to a view.
            Value::String(_) | Value::Url(_) | Value::List(_) | Value::Font(_) => Value::Undefined,
            v => v.member(role).unwrap_or_default(),
        }
    }

    /// Makes `obj` a model: `model: obj` then shows `model`'s rows rather
    /// than `obj` as one row. For model types written in Rust.
    pub fn set_object_model(
        &self,
        obj: ObjectId,
        model: Option<Rc<dyn ItemModel>>,
    ) -> Result<(), EngineError> {
        let mut store = self.inner.store.borrow_mut();
        let h = store
            .objects
            .get_mut(obj)
            .ok_or_else(|| EngineError::dead(obj))?;
        h.ext_mut().model = model;
        drop(store);
        self.model_changed(obj)?;
        Ok(())
    }

    /// The number of times readers of [`Engine::track_model`] for `obj`
    /// were told, read untracked.
    pub(crate) fn model_generation(&self, obj: ObjectId) -> Option<Value> {
        let node = {
            let store = self.inner.store.borrow();
            store
                .objects
                .get(obj)
                .and_then(|h| h.ext.as_ref()?.model_node)
        }?;
        let g = &self.inner.graph;
        g.untrack(|| g.try_get(node))
    }

    /// Re-runs the readers of [`Engine::track_model`] for `obj`.
    pub(crate) fn model_changed(&self, obj: ObjectId) -> Result<(), EngineError> {
        let node = {
            let store = self.inner.store.borrow();
            store
                .objects
                .get(obj)
                .and_then(|h| h.ext.as_ref()?.model_node)
        };
        if let Some(n) = node {
            let g = &self.inner.graph;
            let next = match g.untrack(|| g.try_get(n)) {
                Some(Value::Int(i)) => i.wrapping_add(1),
                _ => 1,
            };
            g.write(n, Value::Int(next), WriteKind::Initial)?;
        }
        Ok(())
    }

    /// Whether `obj` has native completion hooks still to run, in which
    /// it may make itself a model.
    fn completes_later(&self, obj: ObjectId) -> bool {
        let store = self.inner.store.borrow();
        store.objects.get(obj).is_some_and(|h| {
            !h.flags.contains(ObjectFlags::COMPLETED)
                && h.meta.chain().any(|m| m.on_complete.is_some())
        })
    }

    /// Makes the running binding or effect depend on what `model` is as
    /// a model: when it names an object that later becomes one
    /// ([`Engine::set_object_model`]), the reader runs again. A view
    /// calls it with its `model` value before it resolves the value
    /// (untracked) with [`Engine::model_from_value`], so the result does
    /// not depend on whether the view or the model completed first.
    ///
    /// The result counts the times the object's model was set (0 when
    /// `model` is no object or nothing tracks), for a reader that skips
    /// work when its `model` value is unchanged.
    pub fn track_model(&self, model: &Value) -> u64 {
        let Value::Object(obj) = model else { return 0 };
        if self.inner.tracking.get() == 0 {
            return 0;
        }
        let existing = {
            let store = self.inner.store.borrow();
            let Some(h) = store.objects.get(*obj) else {
                return 0;
            };
            h.ext.as_ref().and_then(|x| x.model_node)
        };
        let n = match existing {
            Some(n) => n,
            None => {
                let Ok(scope) = self.ensure_scope(*obj) else {
                    return 0;
                };
                let Ok(n) = self.inner.graph.property(scope, Value::Int(0)) else {
                    return 0;
                };
                if let Some(h) = self.inner.store.borrow_mut().objects.get_mut(*obj) {
                    h.ext_mut().model_node = Some(n);
                }
                n
            }
        };
        match self.inner.graph.try_get(n) {
            Some(Value::Int(i)) => i as u64,
            _ => 0,
        }
    }

    /// Makes `obj` the model `model`: `model: obj` in a view, a
    /// `Repeater` or an `Instantiator` shows its rows. The result is what
    /// the model reports its changes with.
    pub fn set_list_model(
        &self,
        obj: ObjectId,
        model: Rc<dyn LjosListModel>,
    ) -> Result<ModelSignals, EngineError> {
        let (model, signals) = list_model(model);
        self.set_object_model(obj, Some(model))?;
        Ok(signals)
    }

    /// Whether `obj` is a `ListModel`: its rows are written by role.
    pub fn is_list_model(&self, obj: ObjectId) -> bool {
        self.list_model_state(obj).is_some()
    }

    /// Each view, repeater or instantiator alive and the model it was
    /// last given, in no set order: what an inspector lists as the
    /// application's models. A number or an array is a model only there.
    pub fn shown_models(&self) -> Vec<(ObjectId, Rc<dyn ItemModel>)> {
        let shown = self.inner.shown.0.borrow();
        shown
            .iter()
            .filter(|(o, _)| self.is_alive(**o))
            .filter_map(|(o, m)| Some((*o, m.model.upgrade()?)))
            .collect()
    }

    /// The views that show the rows of `model`: those given it, and those
    /// given a model that hands on its delegates
    /// ([`ItemModel::delegates_from`]). In no set order.
    pub fn views_showing(&self, model: &dyn ItemModel) -> Vec<ObjectId> {
        let shows = |shown| models_behind(shown).any(|m| is_model(&m, model));
        let shown = self.shown_models().into_iter();
        shown.filter_map(|(v, m)| shows(m).then_some(v)).collect()
    }

    /// The row of `model` that `view` shows as its row `row`; none when it
    /// is no view of those rows ([`Engine::views_showing`]).
    pub fn row_shown(&self, view: ObjectId, model: &dyn ItemModel, row: usize) -> Option<usize> {
        let mut row = row;
        let mut before: Option<Rc<dyn ItemModel>> = None;
        for m in models_behind(self.shown_model(view)?) {
            if let Some(b) = &before {
                row = b.row_behind(row)?;
            }
            if is_model(&m, model) {
                return Some(row);
            }
            before = Some(m);
        }
        None
    }

    /// The model `view` was last given ([`Engine::shown_models`]).
    pub fn shown_model(&self, view: ObjectId) -> Option<Rc<dyn ItemModel>> {
        self.inner.shown.0.borrow().get(&view)?.model.upgrade()
    }

    pub(crate) fn note_shown_model(
        &self,
        view: ObjectId,
        model: Option<&Rc<dyn ItemModel>>,
        rows: Weak<dyn RowsView>,
    ) {
        let before = {
            let mut shown = self.inner.shown.0.borrow_mut();
            match model {
                Some(m) => shown.insert(
                    view,
                    ShownBy {
                        model: Rc::downgrade(m),
                        rows,
                    },
                ),
                None => shown.remove(&view),
            }
        };
        let before = before.and_then(|b| b.model.upgrade());
        if same_model(before.as_ref(), model) {
            return;
        }
        for m in before.iter().chain(model) {
            m.views_changed(self, view);
        }
    }

    /// The model `obj` is, when it is one.
    pub fn object_model(&self, obj: ObjectId) -> Option<Rc<dyn ItemModel>> {
        if let Some(state) = self.list_model_state(obj) {
            return Some(state);
        }
        if let Some(state) = self.sort_filter_state(obj) {
            return Some(state);
        }
        if let Some(state) = self.tree_model_state(obj) {
            return Some(state);
        }
        if let Some(state) = self.table_model_state(obj) {
            return Some(state);
        }
        let store = self.inner.store.borrow();
        store.objects.get(obj)?.ext.as_ref()?.model.clone()
    }

    /// Sends every write from QML or JS to a property of `obj` through
    /// `hook` first; true from it means the write is done.
    pub(crate) fn set_write_hook(&self, obj: ObjectId, hook: Option<WriteHook>) {
        let mut store = self.inner.store.borrow_mut();
        if let Some(h) = store.objects.get_mut(obj) {
            h.ext_mut().write_hook = hook;
        }
    }

    /// Gives `obj` the type `meta`, which must derive from the type it
    /// has: the properties it had keep their places and values, the new
    /// ones start at their defaults.
    pub(crate) fn extend_meta(&self, obj: ObjectId, meta: MetaRef) -> Result<(), EngineError> {
        {
            let mut store = self.inner.store.borrow_mut();
            let h = store
                .objects
                .get_mut(obj)
                .ok_or_else(|| EngineError::dead(obj))?;
            if MetaRef::ptr_eq(&h.meta, &meta) {
                return Ok(());
            }
            if !meta.inherits(&h.meta) {
                return Err(EngineError::WrongType {
                    ty: meta.name.to_string(),
                    expected: h.meta.name.to_string(),
                });
            }
            let mut dynamic = core::mem::take(&mut h.dynamic).into_vec();
            let had = dynamic.len();
            dynamic.resize(meta.dynamic_slots as usize, Value::Undefined);
            for p in &meta.properties {
                if let PropertyAccess::Dynamic { slot } = p.access
                    && slot as usize >= had
                {
                    dynamic[slot as usize] = p.ty.default_value();
                }
            }
            h.dynamic = dynamic.into_boxed_slice();
            h.meta = meta;
        }
        // The JS wrapper was made for the old type and does not know the
        // new names; the next use makes one that does. Only the wrapper
        // goes: connections made from JS stay.
        #[cfg(feature = "js")]
        {
            let js = self.inner.js.borrow().clone();
            if let Some(js) = js {
                js.host.drop_wrapper(crate::js::obj_to_u64(obj));
            }
        }
        Ok(())
    }

    /// Gives `obj` the type `meta`, laid out as the one it has but for the
    /// names of its own properties: a reload renamed one. What it holds
    /// stays in place. False when the layouts differ.
    pub(crate) fn rename_meta(&self, obj: ObjectId, meta: MetaRef) -> bool {
        {
            let mut store = self.inner.store.borrow_mut();
            let Some(h) = store.objects.get_mut(obj) else {
                return false;
            };
            if h.meta.properties.len() != meta.properties.len()
                || h.meta.signals.len() != meta.signals.len()
                || h.meta.methods.len() != meta.methods.len()
                || h.meta.dynamic_slots != meta.dynamic_slots
            {
                return false;
            }
            h.meta = meta;
        }
        // As with a type extended: the wrapper knows the old names.
        #[cfg(feature = "js")]
        {
            let js = self.inner.js.borrow().clone();
            if let Some(js) = js {
                js.host.drop_wrapper(crate::js::obj_to_u64(obj));
            }
        }
        true
    }

    /// Makes the row object a delegate sees row `row` of `model` through,
    /// owned by `owner`. `shape` is the model's; a row that is an object
    /// gets the shape of that object instead.
    pub(crate) fn make_row(
        &self,
        model: &Rc<dyn ItemModel>,
        shape: &Arc<RowShape>,
        row: usize,
        owner: Option<ObjectId>,
        row_is_model_data: bool,
    ) -> Result<RowObject, EngineError> {
        let source = model.row_object(row).filter(|o| self.is_alive(*o));
        let shape = match source.and_then(|o| self.meta_of(o)) {
            Some(m) => object_row_shape(&m),
            None => shape.clone(),
        };
        let data = self.create_with(shape.meta.clone(), Box::new(ModelRow::default()), owner)?;
        let set = |p: Option<PropIndex>, v: Value| {
            if let Some(p) = p {
                let _ = self.write_internal(data, p, v, WriteKind::Initial);
            }
        };
        set(shape.index, Value::Int(model.shown_index(row)));
        set(shape.model, Value::Object(data));
        // A row with no value of its own, as a row of a model of several
        // roles, is its own `modelData` where `row_is_model_data`:
        // `modelData.city` reads the role `model.city` does in Qt.
        let own = if row_is_model_data {
            Value::Object(data)
        } else {
            Value::Undefined
        };
        set(shape.model_data, model.model_data(self, row).unwrap_or(own));
        match source {
            Some(o) => {
                let from = self.meta_of(o);
                for (name, p) in &shape.roles {
                    if let Some(sp) = from.as_ref().and_then(|m| m.property_index(name)) {
                        let _ = self.set_alias(data, *p, o, Some(sp));
                    }
                }
            }
            None => {
                for (name, p) in &shape.roles {
                    set(Some(*p), model.data(self, row, name));
                }
                self.set_members(data, &shape, model, row, WriteKind::Initial);
                self.set_write_hook(data, Some(row_hook(model.clone(), shape.clone(), data)));
            }
        }
        Ok(RowObject {
            id: data,
            shape,
            aliased: source.is_some(),
            row_is_model_data,
        })
    }
}

impl Engine {
    /// `index` is `i` from now on in the delegate that sees its row through
    /// `row`: -1 when it has none any more.
    pub(crate) fn set_row_index(&self, row: &RowObject, i: i32) {
        let Some(index) = row.shape.index else {
            return;
        };
        let was = self.untrack(|| self.try_read(row.id, index).ok());
        let was = was.and_then(|v| v.as_number()).unwrap_or(-1.0);
        // Told together, so that what reads two of them runs once.
        self.batch(|| {
            let _ = self.write_internal(row.id, index, Value::Int(i), WriteKind::Imperative);
            let [at, column] = row.shape.place;
            if let Some(at) = at.filter(|_| was != f64::from(i)) {
                let _ = self.notify(row.id, at);
            }
            if let Some(column) = column.filter(|_| (was < 0.0) != (i < 0)) {
                let _ = self.notify(row.id, column);
            }
        });
    }

    /// Writes the members of row `row` of `model` on the row object
    /// `data` of type `shape`. A member the row lacks reads `undefined`.
    pub(crate) fn set_members(
        &self,
        data: ObjectId,
        shape: &RowShape,
        model: &Rc<dyn ItemModel>,
        row: usize,
        kind: WriteKind,
    ) {
        if shape.members.is_empty() {
            return;
        }
        let value = model.model_data(self, row).unwrap_or_default();
        for (name, p) in &shape.members {
            let v = self
                .untrack(|| self.js_member(&value, name))
                .unwrap_or_default();
            let _ = self.write_internal(data, *p, v, kind);
        }
    }

    /// The row a row object shows is about to leave its model. What an
    /// earlier change left to run runs now, with the row and the model as
    /// that change left them: in Qt it ran when that change came, and holds
    /// that result. Waiting for the removal would run it against a model
    /// without the row and with the row's old index.
    ///
    /// `delegate` is what was made for the row. Its bindings that have not
    /// run yet run too: in Qt they ran when the delegate was made.
    pub(crate) fn settle_row(&self, row: &RowObject, delegate: Option<ObjectId>) {
        // The roles of a row that is an object are the properties of an
        // object that is still there. A model of plain values (a number,
        // an array) has no roles, and its delegates keep `modelData`.
        if row.aliased || row.shape.roles.is_empty() {
            return;
        }
        let g = &self.inner.graph;
        if let Some(delegate) = delegate {
            let due: Vec<NodeId> = {
                let store = self.inner.store.borrow();
                let mut due = Vec::new();
                let mut stack = vec![delegate];
                while let Some(id) = stack.pop() {
                    let Some(h) = store.objects.get(id) else {
                        continue;
                    };
                    stack.extend(h.children.iter().copied());
                    due.extend(
                        h.nodes
                            .iter()
                            .filter(|n| g.state(*n) != Some(NodeState::Clean)),
                    );
                }
                due
            };
            for n in due {
                if g.is_bound(n) {
                    let _ = self.untrack(|| g.try_get(n));
                }
            }
        }
        let roles = row.shape.roles.iter().map(|(_, p)| *p);
        for prop in roles.chain(row.shape.model_data) {
            if !self.is_alive(row.id) {
                return;
            }
            let Some(n) = self.observed_node(row.id, prop) else {
                continue;
            };
            for reader in g.observers(n) {
                if g.kind(reader) == Some(NodeKind::Property)
                    && g.state(reader) != Some(NodeState::Clean)
                {
                    let _ = self.untrack(|| g.try_get(reader));
                }
            }
        }
    }

    /// The row a row object showed left its model: its roles and its
    /// `modelData` read `undefined` from here on.
    ///
    /// Nothing is told that they changed. Measured on Qt 6.11: a binding
    /// in the delegate that read a role keeps what it read, and no change
    /// handler runs; only a new read finds the role gone.
    ///
    /// Whatever was due in it ran in [`Self::settle_row`], before the row
    /// went.
    pub(crate) fn empty_row(&self, row: &RowObject) {
        if row.aliased || row.shape.roles.is_empty() {
            return;
        }
        let g = &self.inner.graph;
        let roles = row.shape.roles.iter().map(|(_, p)| *p);
        for prop in roles.chain(row.shape.model_data) {
            if !self.is_alive(row.id) {
                return;
            }
            let node = self.observed_node(row.id, prop);
            let quiet = match node {
                // Nobody has read it: the object's copy is the only one.
                None => true,
                Some(n) => g.replace_quietly(n, Value::Undefined).unwrap_or(false),
            };
            if quiet {
                self.store_value(row.id, prop, &Value::Undefined);
            } else {
                // Something sits on the property (nothing of the engine's
                // does): the usual write decides what becomes of it.
                let _ = self.write_internal(row.id, prop, Value::Undefined, WriteKind::Initial);
            }
        }
    }
}

/// What a view last made its delegates from, so that a model equal to it
/// ([`Engine::same_model`]) keeps them, as qml6's `setModel` returns
/// early on one.
#[derive(Debug, Default)]
pub struct ModelSeen(RefCell<Option<(Value, Vec<Value>)>>);

impl ModelSeen {
    /// Whether the view is to make its delegates again for `model` with
    /// `rest` (its delegate, what [`Engine::track_model`] gave, anything
    /// else that remakes them), and why: not when `model` is the model it
    /// has and `rest` is unchanged. Call it untracked.
    pub fn fresh(&self, e: &Engine, model: &Value, rest: Vec<Value>) -> Fresh {
        // Cloned out: the comparison runs scripts.
        let seen = self.0.borrow().clone();
        let fresh = match seen {
            Some((old, _)) if !e.same_model(&old, model) => Fresh::Model,
            Some((_, was)) if was == rest => return Fresh::Same,
            _ => Fresh::Remade,
        };
        let now = e.model_snapshot(model);
        *self.0.borrow_mut() = Some((now, rest));
        fresh
    }
}

/// What [`ModelSeen::fresh`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fresh {
    /// Nothing new: the delegates stay.
    Same,
    /// The first model, or the one the view has with something else that
    /// remakes the delegates.
    Remade,
    /// Another model in place of the one the view had.
    Model,
}

impl Fresh {
    /// Makes the delegates again with `f`. Those of another model are part
    /// of the change `prop` of `view` is making, as in Qt, whose
    /// `setModel` makes them: a `model` binding that reads what making them
    /// changes (the view's `count`, its parent's `children`) is a binding
    /// loop and keeps its value ([`Engine::as_change_of`]), instead of
    /// growing the model round after round. The first ones are not: they
    /// are made when the view is complete, after `model` was set.
    pub fn remake<R>(
        self,
        e: &Engine,
        view: ObjectId,
        prop: PropIndex,
        f: impl FnOnce() -> R,
    ) -> R {
        match self {
            Fresh::Model => e.as_change_of(view, prop, f),
            Fresh::Same | Fresh::Remade => f(),
        }
    }
}

/// `model`, the one whose delegates it hands on
/// ([`ItemModel::delegates_from`]), the one whose that one hands on, and so
/// on. Each comes once, also where models hand on each other's.
pub(crate) fn models_behind(model: Rc<dyn ItemModel>) -> impl Iterator<Item = Rc<dyn ItemModel>> {
    each_behind(model, |m| m.delegates_from())
}

/// `model`, the one it has its rows from ([`ItemModel::rows_from`]), the
/// one that one has them from, and so on. The last is the one that reads
/// when a view asks for more.
pub fn models_read(model: Rc<dyn ItemModel>) -> impl Iterator<Item = Rc<dyn ItemModel>> {
    each_behind(model, |m| m.rows_from())
}

/// Whether `model` is `reader`, or has its rows from it, however far back.
fn has_rows_from(model: &Rc<dyn ItemModel>, reader: &dyn ItemModel) -> bool {
    each_behind(model.clone(), |m| m.reads_from()).any(|m| is_model(&m, reader))
}

/// Who asks a [`RowsGuard`] for a model.
pub struct Reader<'a> {
    /// The model that is to read the one it is given.
    pub model: Rc<dyn ItemModel>,
    /// The object that is said to be given it.
    pub object: Option<ObjectId>,
    /// What that object is called when no type of the application's names
    /// it ([`Engine::warning_type_name`]).
    pub type_name: &'a str,
    /// What the model is to the object: `its model`.
    pub given: &'a str,
}

impl core::fmt::Debug for Reader<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Reader")
            .field("object", &self.object)
            .field("type_name", &self.type_name)
            .finish()
    }
}

/// Keeps a model that reads another from reading itself through it.
///
/// Whatever such a model is asked or told goes on to the one it reads, so
/// models that read each other would go round until the stack is full. A
/// model that takes every model it reads through a guard never does: the one
/// that would close the ring is refused.
#[derive(Default)]
pub struct RowsGuard(RefCell<Option<Refused>>);

/// The model a [`RowsGuard`] refused last, and the ear it has there.
struct Refused {
    model: Weak<dyn ItemModel>,
    heard: u64,
}

impl core::fmt::Debug for RowsGuard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let refuses = self.0.borrow().is_some();
        f.debug_tuple("RowsGuard").field(&refuses).finish()
    }
}

impl Drop for RowsGuard {
    fn drop(&mut self) {
        self.forget();
    }
}

impl RowsGuard {
    /// `model`, for `reader` to read; none when it has its rows from
    /// `reader`, which is warned of once. That one is offered to `take` when
    /// it has them from elsewhere.
    pub fn admit(
        &self,
        engine: &Engine,
        model: Option<Rc<dyn ItemModel>>,
        reader: Reader<'_>,
        take: impl Fn(&Engine, Rc<dyn ItemModel>) + 'static,
    ) -> Option<Rc<dyn ItemModel>> {
        let Some(own) = model.as_ref().filter(|m| has_rows_from(m, &*reader.model)) else {
            self.forget();
            return model;
        };
        let refused = self.0.borrow().as_ref().and_then(|r| r.model.upgrade());
        if refused.is_some_and(|r| is_model(&r, &**own)) {
            return None;
        }
        self.forget();
        let (weak, me) = (Rc::downgrade(own), Rc::downgrade(&reader.model));
        // Any change will do: a model that is given another says what that
        // made of its rows, which may be less than that all are new.
        let heard = own.subscribe(Rc::new(move |e: &Engine, _: &ModelChange| {
            if let (Some(m), Some(me)) = (weak.upgrade(), me.upgrade())
                && !has_rows_from(&m, &*me)
            {
                take(e, m);
            }
        }));
        *self.0.borrow_mut() = Some(Refused {
            model: Rc::downgrade(own),
            heard,
        });
        let at = reader.object.and_then(|o| engine.declared_at(o));
        let named = reader
            .object
            .map(|o| engine.warning_type_name(o, reader.type_name));
        engine.warn(format!(
            "{}QML {}: {} has its rows from this one, so it is not used",
            at.unwrap_or_default(),
            named.as_deref().unwrap_or(reader.type_name),
            reader.given,
        ));
        None
    }

    fn forget(&self) {
        let refused = self.0.borrow_mut().take();
        if let Some((m, id)) = refused.and_then(|r| Some((r.model.upgrade()?, r.heard))) {
            m.unsubscribe(id);
        }
    }
}

fn each_behind(
    model: Rc<dyn ItemModel>,
    next: fn(&dyn ItemModel) -> Option<Rc<dyn ItemModel>>,
) -> impl Iterator<Item = Rc<dyn ItemModel>> {
    let mut seen: smallvec::SmallVec<[Rc<dyn ItemModel>; 2]> = smallvec::smallvec![model.clone()];
    core::iter::successors(Some(model), move |m| {
        let next = next(&**m)?;
        if seen.iter().any(|s| is_model(s, &*next)) {
            return None;
        }
        seen.push(next.clone());
        Some(next)
    })
}

/// Whether `a` is the model `b`, not one like it.
pub(crate) fn is_model(a: &Rc<dyn ItemModel>, b: &dyn ItemModel) -> bool {
    core::ptr::addr_eq(Rc::as_ptr(a), core::ptr::from_ref(b))
}

pub(crate) fn same_model(a: Option<&Rc<dyn ItemModel>>, b: Option<&Rc<dyn ItemModel>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => is_model(a, &**b),
        (None, None) => true,
        _ => false,
    }
}

/// Two items of models as qml6 compares them: numbers by value (`NaN` is
/// nothing), and a number, a bool or a string by what the other reads as
/// (a string read as a whole number when the number is one).
fn loosely_equal(a: &Value, b: &Value) -> bool {
    fn number(v: &Value) -> Option<f64> {
        match v {
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            _ => v.as_number(),
        }
    }
    fn reads_as(s: &str, n: f64) -> bool {
        let s = s.trim();
        if n.fract() == 0.0 && n.abs() <= f64::from(i32::MAX) {
            s.parse::<i64>().is_ok_and(|i| i as f64 == n)
        } else {
            s.parse::<f64>().is_ok_and(|f| f == n)
        }
    }
    match (a, b) {
        (Value::String(s), Value::Bool(t)) | (Value::Bool(t), Value::String(s)) => {
            s.as_str() == if *t { "true" } else { "false" }
        }
        (Value::String(s), n) | (n, Value::String(s)) if n.as_number().is_some() => {
            number(n).is_some_and(|n| reads_as(s.as_str(), n))
        }
        _ => match (number(a), number(b)) {
            (Some(x), Some(y)) => x == y,
            _ => a.change_equals(b),
        },
    }
}

/// A write to a row object from QML or JS (`model.cost = 5`): it goes to
/// the model, whose change notification brings the value back.
pub(crate) fn row_hook(
    model: Rc<dyn ItemModel>,
    shape: Arc<RowShape>,
    data: ObjectId,
) -> WriteHook {
    Rc::new(move |e: &Engine, prop: PropIndex, v: &Value| {
        // Where the row is now: it moves, and the row object is told.
        let row = shape
            .index
            .and_then(|p| e.untrack(|| e.try_read(data, p)).ok())
            .and_then(|v| v.as_number())
            .and_then(|i| model.row_of_index(e, i as i32, e.owner(data)));
        let Some(row) = row else {
            return true;
        };
        if Some(prop) == shape.model_data {
            // A model of plain values keeps the write in the delegate, as
            // Qt does; a one-role model's `modelData` is that role.
            return match model.role_names().as_slice() {
                [role] => {
                    model.set_data(e, row, role, v);
                    true
                }
                _ => false,
            };
        }
        match shape.roles.iter().find(|(_, p)| *p == prop) {
            Some((name, _)) => {
                model.set_data(e, row, name, v);
                true
            }
            None => false,
        }
    })
}
