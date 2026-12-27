//! `SortFilterProxyModel` and its sorter and filter types
//! (QtQml.Models, since Qt 6.10; the surface here is Qt 6.11's, where
//! the source is set with `model` — Qt 6.12's documentation calls the
//! same property `sourceModel`, and both names work here and keep each
//! other up to date).
//!
//! The proxy is an [`ItemModel`] over the source's rows: it keeps the
//! order its rows appear in (a list of source row keys), built by
//! refusing the rows its filters refuse and sorting what is left with
//! its sorters. A change in the source or in a sorter or filter is
//! turned into the row insertions, removals, moves and data changes
//! that take the old order to the new one, so a view keeps the
//! delegates of the rows that stay. Two changes reset instead because
//! Qt makes the delegates again (seen on qml6 of Qt 6.11.2): the
//! source resetting, and the source moving rows.
//!
//! Not built: `FunctionFilter`/`FunctionSorter` (qml6 of Qt 6.11.2
//! dumps core on the documented example, so there is no oracle for
//! them), sorting and filtering by column of a table model (rows here
//! have roles, and the one column is every role), and
//! `dynamicSortFilter: false` holding the order until `invalidate`
//! (the property is read and written; the proxy stays dynamic). The
//! scenarios for those are `@backlog` in
//! `features/models/sort-filter-proxy-model.feature`.

use crate::collections::{HashMap, HashSet};
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::cmp::Ordering;

use crate::atom::Atom;
use crate::builtins::QtObject;
use crate::cx::Cx;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{ObjectId, PropIndex};
use crate::item_model::{Items, row_to_map};
use crate::item_selection::{invalid_index, make_index};
use crate::list::LjosList;
use crate::model::{
    ItemModel, ModelChange, ModelListener, ModelListeners, Reader, RowKey, RowsGuard, same_model,
};
use crate::value::Value;
use crate::{LjosObject, ljos_impl};

/// The role a sorter or filter works on when none is named (Qt's
/// display role, which a model of roles has only if it says so; the rows
/// of a list of texts or numbers show themselves).
fn display_role() -> Atom {
    Atom::intern("display")
}

/// What every filter carries. Abstract in Qt: it cannot be made in
/// QML, only the types that extend it.
#[derive(LjosObject)]
#[ljos(module = "QtQml.Models", name = "FilterBase", extends = QtObject, uncreatable)]
pub struct FilterBase {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub enabled: bool,
    #[ljos(notify)]
    pub inverted: bool,
    /// The column the filter works on; -1 is every column. Kept for
    /// the table models Ljós does not have yet: a list's rows are
    /// filtered by role, whatever this says.
    #[ljos(notify)]
    pub column: i32,
}

impl Default for FilterBase {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            enabled: true,
            inverted: false,
            column: -1,
        }
    }
}

impl core::fmt::Debug for FilterBase {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("FilterBase")
            .field("enabled", &self.enabled)
            .field("inverted", &self.inverted)
            .field("column", &self.column)
            .finish_non_exhaustive()
    }
}

#[ljos_impl]
impl FilterBase {
    #[ljos(signal, name = "invalidateModel")]
    fn invalidate_model();

    #[ljos(signal, name = "invalidateCache")]
    fn invalidate_cache(filter: Option<ObjectId>);

    /// Asks the proxy this filter belongs to to look at its rows
    /// again. (Qt takes an optional `updateCache`; there is no cache
    /// here separate from the order itself.)
    #[ljos(invokable)]
    fn invalidate(cx: &Cx, _update_cache: Value) -> Result<(), EngineError> {
        Self::emit_invalidate_model(cx)
    }
}

/// A filter that works on one role. Abstract in Qt.
#[derive(LjosObject)]
#[ljos(module = "QtQml.Models", name = "RoleFilter", extends = FilterBase, uncreatable)]
pub struct RoleFilter {
    #[ljos(base)]
    pub base: FilterBase,
    #[ljos(notify, rename = "roleName")]
    pub role_name: Atom,
}

impl Default for RoleFilter {
    fn default() -> Self {
        Self {
            base: FilterBase::default(),
            role_name: display_role(),
        }
    }
}

impl core::fmt::Debug for RoleFilter {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RoleFilter")
            .field("role_name", &self.role_name)
            .finish_non_exhaustive()
    }
}

/// `ValueFilter`: a row appears when its role holds `value`. With no
/// value given no row matches, as in Qt (the role is compared with an
/// invalid variant).
#[derive(LjosObject)]
#[ljos(module = "QtQml.Models", name = "ValueFilter", extends = RoleFilter)]
pub struct ValueFilter {
    #[ljos(base)]
    pub base: RoleFilter,
    /// Qt gives this property a reset: assigning `undefined` takes
    /// it back to having no value.
    #[ljos(notify, reset)]
    pub value: Value,
}

impl Default for ValueFilter {
    fn default() -> Self {
        Self {
            base: RoleFilter::default(),
            value: Value::Undefined,
        }
    }
}

impl core::fmt::Debug for ValueFilter {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ValueFilter")
            .field("value", &self.value)
            .finish_non_exhaustive()
    }
}

/// What every sorter carries. Abstract in Qt (named `Sorter` in the
/// Qt 6.12 documentation, `SorterBase` in Qt 6.11's type table).
#[derive(LjosObject)]
#[ljos(module = "QtQml.Models", name = "SorterBase", extends = QtObject, uncreatable)]
pub struct SorterBase {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub enabled: bool,
    /// `Qt::AscendingOrder` (0) or `Qt::DescendingOrder` (1). The enum
    /// is Qt's `SortOrder` (`crates/ljos_engine/src/qt_enums.rs`).
    #[ljos(notify, rename = "sortOrder", enumeration = "Qt.SortOrder")]
    pub sort_order: i32,
    /// The lower, the earlier the sorter decides. Qt 6.11.2 defaults
    /// this to the greatest `int` (read on qml6), not to the -1 the
    /// Qt 6.12 documentation says.
    #[ljos(notify)]
    pub priority: i32,
    /// The column the sorter works on; kept, as a filter's is.
    #[ljos(notify)]
    pub column: i32,
}

impl Default for SorterBase {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            enabled: true,
            sort_order: 0,
            priority: i32::MAX,
            column: 0,
        }
    }
}

impl core::fmt::Debug for SorterBase {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SorterBase")
            .field("enabled", &self.enabled)
            .field("sort_order", &self.sort_order)
            .field("priority", &self.priority)
            .field("column", &self.column)
            .finish_non_exhaustive()
    }
}

#[ljos_impl]
impl SorterBase {
    #[ljos(signal, name = "invalidateModel")]
    fn invalidate_model();

    #[ljos(signal, name = "invalidateCache")]
    fn invalidate_cache(filter: Option<ObjectId>);

    #[ljos(invokable)]
    fn invalidate(cx: &Cx, _update_cache: Value) -> Result<(), EngineError> {
        Self::emit_invalidate_model(cx)
    }
}

/// `RoleSorter`: orders the rows by one role — numbers by value, text
/// by its characters, `true` after `false`, as Qt compares variants.
#[derive(LjosObject)]
#[ljos(module = "QtQml.Models", name = "RoleSorter", extends = SorterBase)]
pub struct RoleSorter {
    #[ljos(base)]
    pub base: SorterBase,
    #[ljos(notify, rename = "roleName")]
    pub role_name: Atom,
}

impl Default for RoleSorter {
    fn default() -> Self {
        Self {
            base: SorterBase::default(),
            role_name: display_role(),
        }
    }
}

impl core::fmt::Debug for RoleSorter {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RoleSorter")
            .field("role_name", &self.role_name)
            .finish_non_exhaustive()
    }
}

/// `StringSorter`: orders text as text. Only the case sensitivity is
/// honoured so far; `locale`, `numericMode` and `ignorePunctuation`
/// are read and written but do not change the order (collation is
/// what `ljos_i18n` will bring).
#[derive(LjosObject)]
#[ljos(module = "QtQml.Models", name = "StringSorter", extends = RoleSorter)]
pub struct StringSorter {
    #[ljos(base)]
    pub base: RoleSorter,
    /// `Qt::CaseInsensitive` (0) or `Qt::CaseSensitive` (1).
    #[ljos(notify, rename = "caseSensitivity", enumeration = "Qt.CaseSensitivity")]
    pub case_sensitivity: i32,
    #[ljos(notify, rename = "ignorePunctuation")]
    pub ignore_punctuation: bool,
    #[ljos(notify)]
    pub locale: Value,
    #[ljos(notify, rename = "numericMode")]
    pub numeric_mode: bool,
}

impl Default for StringSorter {
    fn default() -> Self {
        Self {
            base: RoleSorter::default(),
            case_sensitivity: 1,
            ignore_punctuation: false,
            locale: Value::Undefined,
            numeric_mode: false,
        }
    }
}

impl core::fmt::Debug for StringSorter {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("StringSorter")
            .field("case_sensitivity", &self.case_sensitivity)
            .finish_non_exhaustive()
    }
}

/// A sorter as the proxy reads it, in the order it decides.
struct SorterCfg {
    role: Atom,
    descending: bool,
    /// For a `StringSorter`: fold case before comparing.
    fold_case: bool,
}

/// A `ValueFilter` as the proxy reads it.
struct FilterCfg {
    role: Atom,
    value: Value,
    inverted: bool,
}

/// How the sorters and filters read the rows of a source.
///
/// A model of roles is asked for the role, and a role it does not have is
/// `undefined` in every row: that orders nothing, and is no value a filter
/// has, as in Qt. A source whose rows are values (an array, a number, a
/// list of objects, or a proxy of one) names no roles: the role is then what
/// the value has by that name, as a `textRole` reads it.
struct RoleReader<'a> {
    engine: &'a Engine,
    source: &'a dyn ItemModel,
    /// Whether the rows are values.
    values: bool,
    display: Atom,
}

impl<'a> RoleReader<'a> {
    fn of(engine: &'a Engine, source: &'a dyn ItemModel) -> Self {
        Self {
            engine,
            source,
            values: source.role_names().is_empty(),
            display: display_role(),
        }
    }

    fn role(&self, row: usize, role: &Atom) -> Value {
        if !self.values {
            return self.source.data(self.engine, row, role);
        }
        match self.engine.row_role(self.source, row, role) {
            // A sorter or filter that names no role works on what the row
            // shows: text, a number or a boolean shows itself.
            Value::Undefined if *role == self.display => self
                .source
                .model_data(self.engine, row)
                .filter(shows_itself)
                .unwrap_or_default(),
            v => v,
        }
    }
}

/// Whether `v` is a value with no parts to name: what a list of texts or of
/// numbers has in its rows.
fn shows_itself(v: &Value) -> bool {
    matches!(v, Value::String(_) | Value::Url(_) | Value::Bool(_)) || v.as_number().is_some()
}

/// The rows of a `SortFilterProxyModel`, shared with the views that
/// show it: the source and the order its rows appear in.
struct ProxyState {
    me: Cell<Option<ObjectId>>,
    source: RefCell<Option<(Rc<dyn ItemModel>, u64)>>,
    /// The source value last set, so a new one that is the same model
    /// by another road is no change.
    source_value: RefCell<Value>,
    /// Proxy row to source row key, in proxy order.
    order: RefCell<Vec<RowKey>>,
    /// Source row key to source row, for the rows of `order`.
    source_row: RefCell<HashMap<RowKey, usize>>,
    primary: Cell<Option<ObjectId>>,
    /// Sorters and filters already watched, so an effect that runs
    /// again does not watch them twice.
    watched: RefCell<HashSet<ObjectId>>,
    listeners: ModelListeners,
    /// The source each shared delegate was held in, so letting go of it
    /// reaches that source after the proxy took another.
    held: RefCell<HashMap<ObjectId, Rc<dyn ItemModel>>>,
    /// The views that take freed delegates, given to each source the
    /// proxy has in turn.
    takers: RefCell<HashMap<ObjectId, crate::DelegateFreed>>,
    /// What hears of the source's delegates, and the ear it has there.
    heard: Rc<crate::Listeners<crate::DelegateNews>>,
    hears: Cell<u64>,
    guard: RowsGuard,
}

impl ProxyState {
    fn new() -> Rc<ProxyState> {
        Rc::new(ProxyState {
            me: Cell::new(None),
            source: RefCell::new(None),
            source_value: RefCell::new(Value::Undefined),
            order: RefCell::new(Vec::new()),
            source_row: RefCell::new(HashMap::new()),
            primary: Cell::new(None),
            watched: RefCell::new(HashSet::new()),
            listeners: ModelListeners::default(),
            held: RefCell::new(HashMap::new()),
            takers: RefCell::new(HashMap::new()),
            heard: Rc::default(),
            hears: Cell::new(0),
            guard: RowsGuard::default(),
        })
    }

    fn model(&self) -> Option<Rc<dyn ItemModel>> {
        self.source.borrow().as_ref().map(|s| s.0.clone())
    }

    /// The source `object` was held in, else the one there is now.
    fn holding(&self, object: ObjectId) -> Option<Rc<dyn ItemModel>> {
        self.held
            .borrow()
            .get(&object)
            .cloned()
            .or_else(|| self.model())
    }

    /// The sorters and filters, read where they are. What is in the
    /// lists that is not one (a sorter type that is not built) does
    /// nothing.
    fn config(&self, engine: &Engine) -> (Vec<FilterCfg>, Vec<SorterCfg>) {
        let Some(me) = self.me.get() else {
            return (Vec::new(), Vec::new());
        };
        let Ok((filters, sorters)) = engine.untrack(|| {
            engine
                .with::<SortFilterProxyModel, _>(me, |p| (p.filters.objects(), p.sorters.objects()))
        }) else {
            return (Vec::new(), Vec::new());
        };
        let filters = filters
            .iter()
            .filter_map(|o| filter_cfg(engine, *o))
            .collect();
        let mut sorters: Vec<(i32, usize, ObjectId, SorterCfg)> = sorters
            .iter()
            .enumerate()
            .filter_map(|(i, o)| sorter_cfg(engine, *o).map(|(p, c)| (p, i, *o, c)))
            .collect();
        // The primary sorter decides first, then the lower priority,
        // then the order they are written in.
        let primary = self.primary.get();
        sorters.sort_by_key(|(p, i, o, _)| (Some(*o) != primary, *p, *i));
        (filters, sorters.into_iter().map(|(_, _, _, c)| c).collect())
    }

    /// The order the source's rows appear in under the sorter and
    /// filter configuration `engine` reads now.
    fn build(&self, engine: &Engine) -> (Vec<RowKey>, HashMap<RowKey, usize>) {
        let Some(source) = self.model() else {
            return (Vec::new(), HashMap::new());
        };
        let (filters, sorters) = self.config(engine);
        let read = RoleReader::of(engine, &*source);
        let mut rows: Vec<usize> = (0..source.row_count())
            .filter(|&r| {
                filters.iter().all(|f| {
                    let v = read.role(r, &f.role);
                    v.strict_equals(&f.value) != f.inverted
                })
            })
            .collect();
        if !sorters.is_empty() {
            // Read each row's values once, not once per comparison.
            let values: HashMap<usize, Vec<Value>> = rows
                .iter()
                .map(|&r| (r, sorters.iter().map(|s| read.role(r, &s.role)).collect()))
                .collect();
            let flip_tail = sorters.first().is_some_and(|s| s.descending);
            rows.sort_by(|&a, &b| {
                for (i, s) in sorters.iter().enumerate() {
                    let c = compare(&values[&a][i], &values[&b][i], s.fold_case);
                    if c != Ordering::Equal {
                        return if s.descending { c.reverse() } else { c };
                    }
                }
                // Rows the sorters cannot tell apart keep their source
                // order, turned around when the deciding sorter runs
                // descending: a descending order in Qt is the
                // ascending one reversed, equal rows included (seen
                // on qml6 of Qt 6.11.2).
                if flip_tail { b.cmp(&a) } else { a.cmp(&b) }
            });
        }
        let order: Vec<RowKey> = rows.iter().map(|&r| source.row_key(r)).collect();
        let at: HashMap<RowKey, usize> = rows.iter().map(|&r| (source.row_key(r), r)).collect();
        (order, at)
    }

    fn set_order(&self, order: Vec<RowKey>, at: HashMap<RowKey, usize>) {
        *self.order.borrow_mut() = order;
        *self.source_row.borrow_mut() = at;
    }

    /// Builds the new order and tells the listeners what takes the
    /// old one to it: removals first (from the end, so the rows
    /// before a run keep their numbers while it is told), then
    /// moves, then insertions where they belong.
    fn refresh(&self, engine: &Engine) {
        let (new, at) = self.build(engine);
        let old = self.order.borrow().clone();
        *self.source_row.borrow_mut() = at;
        if old == new {
            return;
        }
        let new_set: HashSet<RowKey> = new.iter().copied().collect();
        let old_set: HashSet<RowKey> = old.iter().copied().collect();
        engine.batch(|| {
            let mut work = old;
            // The runs of `work` that are not in `new`, last first.
            let mut runs: Vec<(usize, usize)> = Vec::new();
            let mut i = 0;
            while i < work.len() {
                if new_set.contains(&work[i]) {
                    i += 1;
                    continue;
                }
                let first = i;
                while i < work.len() && !new_set.contains(&work[i]) {
                    i += 1;
                }
                runs.push((first, i - first));
            }
            for (first, count) in runs.into_iter().rev() {
                self.listeners
                    .emit(engine, &ModelChange::RowsAboutToBeRemoved { first, count });
                work.drain(first..first + count);
                *self.order.borrow_mut() = work.clone();
                self.listeners
                    .emit(engine, &ModelChange::RowsRemoved { first, count });
            }
            let common: Vec<RowKey> = new
                .iter()
                .copied()
                .filter(|k| old_set.contains(k))
                .collect();
            for i in 0..work.len() {
                if work[i] == common[i] {
                    continue;
                }
                let Some(j) = work[i + 1..].iter().position(|k| *k == common[i]) else {
                    continue;
                };
                let from = i + 1 + j;
                let key = work.remove(from);
                work.insert(i, key);
                *self.order.borrow_mut() = work.clone();
                self.listeners.emit(
                    engine,
                    &ModelChange::RowsMoved {
                        from,
                        to: i,
                        count: 1,
                    },
                );
            }
            for (at, key) in new.iter().enumerate() {
                if old_set.contains(key) {
                    continue;
                }
                self.listeners.emit(
                    engine,
                    &ModelChange::RowsAboutToBeInserted {
                        first: at,
                        count: 1,
                    },
                );
                work.insert(at.min(work.len()), *key);
                *self.order.borrow_mut() = work.clone();
                self.listeners.emit(
                    engine,
                    &ModelChange::RowsInserted {
                        first: at,
                        count: 1,
                    },
                );
            }
            *self.order.borrow_mut() = new;
        });
    }

    /// A change of the source, told in the proxy's rows.
    fn on_source_change(self: &Rc<Self>, engine: &Engine, change: &ModelChange) {
        match change {
            // The change itself follows; a view is told then.
            ModelChange::RowsAboutToBeInserted { .. }
            | ModelChange::RowsAboutToBeRemoved { .. } => {}
            // Qt makes a view's delegates again for both (seen on
            // qml6 of Qt 6.11.2: a source move through the proxy
            // recreates every delegate, read straight from the
            // source it keeps them).
            ModelChange::ModelReset | ModelChange::RowsMoved { .. } => {
                let (order, at) = self.build(engine);
                self.set_order(order, at);
                self.listeners.emit(engine, &ModelChange::ModelReset);
            }
            ModelChange::RolesChanged => {
                self.refresh(engine);
                self.listeners.emit(engine, &ModelChange::RolesChanged);
            }
            ModelChange::DataChanged {
                first,
                count,
                roles,
            } => {
                let was: HashSet<RowKey> = self.order.borrow().iter().copied().collect();
                let keys: Vec<RowKey> = match self.model() {
                    Some(m) => (*first..first + count).map(|r| m.row_key(r)).collect(),
                    None => Vec::new(),
                };
                self.refresh(engine);
                // A row that stayed is read again; one the refresh
                // inserted was made with the new values, and one it
                // removed is gone.
                let order = self.order.borrow().clone();
                for key in keys.iter().filter(|k| was.contains(*k)) {
                    if let Some(at) = order.iter().position(|k| k == key) {
                        self.listeners.emit(
                            engine,
                            &ModelChange::DataChanged {
                                first: at,
                                count: 1,
                                roles: roles.clone(),
                            },
                        );
                    }
                }
            }
            _ => self.refresh(engine),
        }
    }

    /// The source the rows are read from. A model the engine knows
    /// (`ListModel`, another proxy, a model written in Rust); a plain
    /// object is none, as Qt takes only an item model.
    fn set_source(self: &Rc<Self>, engine: &Engine, value: &Value) {
        let same = self.source_value.borrow().change_equals(value);
        if same && self.source.borrow().is_some() {
            return;
        }
        *self.source_value.borrow_mut() = value.clone();
        let model = match value {
            Value::Object(o) if engine.is_alive(*o) => engine.object_model(*o),
            Value::Undefined | Value::Null | Value::Object(_) => None,
            other => Some(engine.model_from_value(other, self.me.get())),
        };
        self.take_source(engine, model);
    }

    /// Reads the rows from `model`, but for this proxy itself and one that
    /// has its rows from it (Qt 6.12.1 crashes on those).
    fn take_source(self: &Rc<Self>, engine: &Engine, model: Option<Rc<dyn ItemModel>>) {
        let reader = Reader {
            model: self.clone(),
            object: self.me.get(),
            type_name: "SortFilterProxyModel",
            given: "its model",
        };
        let weak = Rc::downgrade(self);
        let model = self.guard.admit(engine, model, reader, move |e, m| {
            if let Some(state) = weak.upgrade() {
                state.take_source(e, Some(m));
            }
        });
        let weak = Rc::downgrade(self);
        let subscribed = model.map(|m| {
            let id = m.subscribe(Rc::new(move |e: &Engine, c: &ModelChange| {
                if let Some(state) = weak.upgrade() {
                    state.on_source_change(e, c);
                }
            }));
            (m, id)
        });
        let before = self.model();
        let takers: Vec<_> = self
            .takers
            .borrow()
            .iter()
            .map(|(h, t)| (*h, t.clone()))
            .collect();
        if let Some((m, id)) = self.source.replace(subscribed) {
            m.unsubscribe(id);
            m.unlisten_to_delegates(self.hears.take());
            for (holder, _) in &takers {
                m.take_freed_delegates(*holder, None);
            }
        }
        if let Some(m) = self.model() {
            for (holder, take) in takers {
                m.take_freed_delegates(holder, Some(take));
            }
            self.hear_delegates(&m);
        }
        let (order, at) = self.build(engine);
        self.set_order(order, at);
        self.listeners.emit(engine, &ModelChange::ModelReset);
        self.tell_sources(engine, before);
    }

    /// Tells the source the proxy had `before` and the one it has now of
    /// the proxy's views, which went from the one and came to the other.
    fn tell_sources(&self, engine: &Engine, before: Option<Rc<dyn ItemModel>>) {
        let now = self.model();
        if same_model(before.as_ref(), now.as_ref()) {
            return;
        }
        for view in engine.views_showing(self) {
            if let Some(m) = &before {
                m.wants_none_back(engine, view);
            }
            for m in before.iter().chain(&now) {
                m.views_changed(engine, view);
            }
        }
    }

    /// Passes on what `source` says of its delegates, once something
    /// listens here. The views that show the proxy are its own to tell of.
    fn hear_delegates(&self, source: &Rc<dyn ItemModel>) {
        if self.heard.is_empty() || self.hears.get() != 0 {
            return;
        }
        let heard = Rc::downgrade(&self.heard);
        let id = source.listen_to_delegates(Rc::new(move |e: &Engine, news| {
            if let Some(heard) = heard.upgrade()
                && !matches!(news, crate::DelegateNews::Views(_))
            {
                heard.emit(e, news);
            }
        }));
        self.hears.set(id);
    }

    /// Watches the sorters and filters not watched yet, so a change
    /// of any of their properties is a change of the order.
    fn watch_helpers(self: &Rc<Self>, engine: &Engine, helpers: &[ObjectId], names: &[&str]) {
        for &o in helpers {
            if !engine.is_alive(o) || !self.watched.borrow_mut().insert(o) {
                continue;
            }
            for name in names {
                let Ok(prop) = engine.property_index(o, name) else {
                    continue;
                };
                let weak = Rc::downgrade(self);
                let _ = engine.watch(o, prop, move |e, _| {
                    if let Some(state) = weak.upgrade() {
                        state.refresh(e);
                    }
                });
            }
        }
    }
}

impl ItemModel for ProxyState {
    fn row_count(&self) -> usize {
        self.order.borrow().len()
    }

    fn role_names(&self) -> Vec<Atom> {
        self.model().map_or_else(Vec::new, |m| m.role_names())
    }

    fn data(&self, engine: &Engine, row: usize, role: &str) -> Value {
        let key = self.order.borrow().get(row).copied();
        let at = key.and_then(|k| self.source_row.borrow().get(&k).copied());
        match (self.model(), at) {
            (Some(m), Some(at)) => m.data(engine, at, role),
            _ => Value::Undefined,
        }
    }

    fn set_data(&self, engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        let key = self.order.borrow().get(row).copied();
        let at = key.and_then(|k| self.source_row.borrow().get(&k).copied());
        match (self.model(), at) {
            (Some(m), Some(at)) => m.set_data(engine, at, role, value),
            _ => false,
        }
    }

    fn set_converted(&self, engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        match (self.model(), self.source_at(row)) {
            (Some(m), Some(at)) => m.set_converted(engine, at, role, value),
            _ => false,
        }
    }

    fn rows_from(&self) -> Option<Rc<dyn ItemModel>> {
        self.model()
    }

    fn row_key(&self, row: usize) -> RowKey {
        self.order.borrow().get(row).copied().unwrap_or(RowKey::MAX)
    }

    fn model_data(&self, engine: &Engine, row: usize) -> Option<Value> {
        let key = self.order.borrow().get(row).copied()?;
        let at = self.source_row.borrow().get(&key).copied()?;
        self.model()?.model_data(engine, at)
    }

    fn row_object(&self, row: usize) -> Option<ObjectId> {
        let key = self.order.borrow().get(row).copied()?;
        let at = self.source_row.borrow().get(&key).copied()?;
        self.model()?.row_object(at)
    }

    fn subscribe(&self, listener: ModelListener) -> u64 {
        self.listeners.add(listener)
    }

    fn unsubscribe(&self, id: u64) {
        self.listeners.remove(id);
    }

    fn delegate_source(&self) -> crate::model::DelegateSource {
        // The source's own say in its delegates (an `ObjectModel`'s
        // items, a `DelegateModel`'s component) goes through. It may
        // come after the view: without one there may yet be a delegate.
        self.model()
            .map_or(crate::model::DelegateSource::Component(None), |m| {
                m.delegate_source()
            })
    }

    fn delegate_allocated(&self, engine: &Engine, row: usize, object: ObjectId) {
        if let (Some(m), Some(at)) = (self.model(), self.source_at(row)) {
            m.delegate_allocated(engine, at, object);
        }
    }

    fn delegate_made(&self, engine: &Engine, row: usize, object: ObjectId) {
        if let (Some(m), Some(at)) = (self.model(), self.source_at(row)) {
            m.delegate_made(engine, at, object);
        }
    }

    fn delegate_retained(&self, engine: &Engine, object: ObjectId) -> bool {
        self.holding(object)
            .is_some_and(|m| m.delegate_retained(engine, object))
    }

    fn delegate_gone(&self, engine: &Engine, object: ObjectId) {
        if let Some(m) = self.model() {
            m.delegate_gone(engine, object);
        }
    }

    fn shared_delegate(&self, engine: &Engine, row: usize) -> Option<(ObjectId, bool)> {
        self.model()?.shared_delegate(engine, self.source_at(row)?)
    }

    fn hold_delegate(
        &self,
        engine: &Engine,
        row: usize,
        object: ObjectId,
        holder: ObjectId,
        shows: bool,
    ) {
        if let (Some(m), Some(at)) = (self.model(), self.source_at(row)) {
            m.hold_delegate(engine, at, object, holder, shows);
            self.held.borrow_mut().insert(object, m);
        }
    }

    fn let_go_delegate(
        &self,
        engine: &Engine,
        object: ObjectId,
        holder: ObjectId,
    ) -> crate::model::LetGo {
        let Some(m) = self.holding(object) else {
            return crate::model::LetGo::Last;
        };
        let let_go = m.let_go_delegate(engine, object, holder);
        if let_go == crate::model::LetGo::Last {
            self.held.borrow_mut().remove(&object);
        }
        let_go
    }

    fn take_freed_delegates(&self, holder: ObjectId, take: Option<crate::DelegateFreed>) {
        match &take {
            Some(t) => self.takers.borrow_mut().insert(holder, t.clone()),
            None => self.takers.borrow_mut().remove(&holder),
        };
        if let Some(m) = self.model() {
            m.take_freed_delegates(holder, take);
        }
    }

    fn pass_on_delegate(&self, engine: &Engine, object: ObjectId, wants_back: Option<ObjectId>) {
        if let Some(m) = self.holding(object) {
            m.pass_on_delegate(engine, object, wants_back);
        }
    }

    fn wants_none_back(&self, engine: &Engine, holder: ObjectId) {
        if let Some(m) = self.model() {
            m.wants_none_back(engine, holder);
        }
    }

    fn views_changed(&self, engine: &Engine, view: ObjectId) {
        self.heard.emit(engine, &crate::DelegateNews::Views(view));
        if let Some(m) = self.model() {
            m.views_changed(engine, view);
        }
    }

    fn delegates_from(&self) -> Option<Rc<dyn ItemModel>> {
        self.model()
    }

    fn row_behind(&self, row: usize) -> Option<usize> {
        self.source_at(row)
    }

    fn recall_delegates(&self, engine: &Engine) {
        if let Some(m) = self.model() {
            m.recall_delegates(engine);
        }
    }

    fn listen_to_delegates(&self, listener: crate::DelegateListener) -> u64 {
        let id = self.heard.add(listener);
        if let Some(m) = self.model() {
            self.hear_delegates(&m);
        }
        id
    }

    fn unlisten_to_delegates(&self, id: u64) {
        self.heard.remove(id);
    }

    fn shows_delegate(&self, engine: &Engine, object: ObjectId, holder: ObjectId) -> bool {
        self.holding(object)
            .is_none_or(|m| m.shows_delegate(engine, object, holder))
    }

    fn delegate_shower(&self, engine: &Engine, object: ObjectId) -> Option<ObjectId> {
        self.holding(object)?.delegate_shower(engine, object)
    }

    fn shows_row_with(&self, object: ObjectId) -> bool {
        self.model().is_some_and(|m| m.shows_row_with(object))
    }

    fn keeps_delegate_data(&self) -> bool {
        self.model().is_some_and(|m| m.keeps_delegate_data())
    }

    fn keep_delegate_data(&self, object: ObjectId, data: Rc<dyn core::any::Any>) {
        if let Some(m) = self.holding(object) {
            m.keep_delegate_data(object, data);
        }
    }

    fn delegate_data(&self, object: ObjectId) -> Option<Rc<dyn core::any::Any>> {
        self.holding(object)?.delegate_data(object)
    }
}

impl ProxyState {
    fn source_at(&self, row: usize) -> Option<usize> {
        let key = self.order.borrow().get(row).copied()?;
        self.source_row.borrow().get(&key).copied()
    }

    /// The row here of the source's row `at`, unless it is filtered out.
    fn row_of_source(&self, at: usize) -> Option<usize> {
        let source = self.model()?;
        if at >= source.row_count() {
            return None;
        }
        let key = source.row_key(at);
        self.order.borrow().iter().position(|k| *k == key)
    }

    fn source_object(&self) -> Option<ObjectId> {
        self.source_value.borrow().as_object()
    }
}

/// The `ValueFilter` `obj` as a configuration, or none when it is
/// disabled or not one.
fn filter_cfg(engine: &Engine, obj: ObjectId) -> Option<FilterCfg> {
    let f = engine
        .untrack(|| {
            engine.with::<ValueFilter, _>(obj, |f| {
                (
                    f.base.base.enabled,
                    f.base.base.inverted,
                    f.base.role_name.clone(),
                    f.value.clone(),
                )
            })
        })
        .ok()?;
    f.0.then_some(FilterCfg {
        role: f.2,
        value: f.3,
        inverted: f.1,
    })
}

/// The sorter `obj` and its priority, or none when it is disabled or
/// not a sorter that is built.
fn sorter_cfg(engine: &Engine, obj: ObjectId) -> Option<(i32, SorterCfg)> {
    if let Ok(s) = engine.untrack(|| {
        engine.with::<StringSorter, _>(obj, |s| {
            (
                s.base.base.enabled,
                s.base.base.sort_order,
                s.base.base.priority,
                s.base.role_name.clone(),
                s.case_sensitivity == 0,
            )
        })
    }) {
        return s.0.then_some((
            s.2,
            SorterCfg {
                role: s.3,
                descending: s.1 == 1,
                fold_case: s.4,
            },
        ));
    }
    let s = engine
        .untrack(|| {
            engine.with::<RoleSorter, _>(obj, |s| {
                (
                    s.base.enabled,
                    s.base.sort_order,
                    s.base.priority,
                    s.role_name.clone(),
                )
            })
        })
        .ok()?;
    s.0.then_some((
        s.2,
        SorterCfg {
            role: s.3,
            descending: s.1 == 1,
            fold_case: false,
        },
    ))
}

/// Two role values in sorting order: numbers by value (a `NaN` before
/// any other number, as Qt compares them), text by its characters,
/// `false` before `true`, and values of different kinds by kind —
/// a missing role first, then booleans, numbers, then text.
fn compare(a: &Value, b: &Value, fold_case: bool) -> Ordering {
    if a.strict_equals(b) {
        return Ordering::Equal;
    }
    let rank = |v: &Value| match v {
        Value::Undefined | Value::Null => 0,
        Value::Bool(_) => 1,
        v if v.as_number().is_some() => 2,
        _ => 3,
    };
    let (ra, rb) = (rank(a), rank(b));
    if ra != rb {
        return ra.cmp(&rb);
    }
    match (a, b) {
        (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
        _ if a.as_number().is_some() => {
            let (x, y) = (a.to_number(), b.to_number());
            match (x.is_nan(), y.is_nan()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Less,
                (false, true) => Ordering::Greater,
                _ => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
            }
        }
        _ => {
            let (x, y) = (a.to_js_string(), b.to_js_string());
            if fold_case {
                x.to_lowercase().cmp(&y.to_lowercase())
            } else {
                x.cmp(&y)
            }
        }
    }
}

/// `SortFilterProxyModel`: the rows of its `model`, filtered by its
/// `filters` and sorted by its `sorters`.
///
/// There is no `count` property (qml6 reads `undefined`), as Qt's is
/// an item model and not a `ListModel`; a view's count is the count
/// to read. `rowCount()` is there, as on Qt's item models.
#[derive(LjosObject)]
#[ljos(module = "QtQml.Models", name = "SortFilterProxyModel", extends = QtObject)]
pub struct SortFilterProxyModel {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub model: Value,
    /// The name Qt 6.12's documentation gives `model`; the two keep
    /// each other up to date.
    #[ljos(notify, rename = "sourceModel")]
    pub source_model: Value,
    #[ljos(notify, list, readonly, holds = "FilterBase")]
    pub filters: LjosList,
    #[ljos(notify, list, readonly, holds = "SorterBase")]
    pub sorters: LjosList,
    /// Read and written; the proxy does not yet hold its order when
    /// this is false (see the module's notes).
    #[ljos(notify, rename = "dynamicSortFilter")]
    pub dynamic_sort_filter: bool,
    /// Tree models only; kept, as a filter's `column` is.
    #[ljos(notify, rename = "recursiveFiltering")]
    pub recursive_filtering: bool,
    #[ljos(notify, rename = "autoAcceptChildRows")]
    pub auto_accept_child_rows: bool,
    #[ljos(skip)]
    state: Rc<ProxyState>,
}

/// What `model` and `sourceModel` tell a change of the one that is what
/// the other gave it by.
#[derive(Default)]
struct Mirror {
    /// The one being written now, whose change was not told yet.
    giving: Cell<Option<PropIndex>>,
    /// The one written before, whose change is still to come, and what it
    /// then held.
    given: Cell<Option<(PropIndex, Value)>>,
}

impl Mirror {
    /// Whether `v`, which `prop` changed to, is what the other gave it.
    /// Told once.
    fn came(&self, prop: PropIndex, v: &Value) -> bool {
        if self.giving.get() == Some(prop) {
            self.giving.set(None);
            return true;
        }
        match self.given.take() {
            Some((to, was)) if to == prop => was.change_equals(v),
            other => {
                self.given.set(other);
                false
            }
        }
    }
}

impl Default for SortFilterProxyModel {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            model: Value::Undefined,
            source_model: Value::Undefined,
            filters: LjosList::default(),
            sorters: LjosList::default(),
            dynamic_sort_filter: true,
            recursive_filtering: false,
            auto_accept_child_rows: false,
            state: ProxyState::new(),
        }
    }
}

impl core::fmt::Debug for SortFilterProxyModel {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SortFilterProxyModel")
            .field("rows", &self.state.row_count())
            .finish_non_exhaustive()
    }
}

impl Engine {
    /// The model the `SortFilterProxyModel` `obj` is. Asked by
    /// [`Engine::object_model`] as it asks for a `ListModel`'s state:
    /// a view completed before the proxy (completion runs last-made
    /// first) must already get the proxy's rows, empty until the
    /// proxy completes and sets its source, which it is then told of
    /// as a reset.
    pub(crate) fn sort_filter_state(&self, obj: ObjectId) -> Option<Rc<dyn ItemModel>> {
        state_of(self, obj).map(|s| s as Rc<dyn ItemModel>)
    }
}

/// The state of the `SortFilterProxyModel` `obj`.
fn state_of(engine: &Engine, obj: ObjectId) -> Option<Rc<ProxyState>> {
    let state = engine
        .with::<SortFilterProxyModel, _>(obj, |p| p.state.clone())
        .ok()?;
    state.me.set(Some(obj));
    Some(state)
}

const SORTER_PROPS: &[&str] = &[
    "enabled",
    "sortOrder",
    "priority",
    "column",
    "roleName",
    "caseSensitivity",
    "ignorePunctuation",
    "numericMode",
    "locale",
];
const FILTER_PROPS: &[&str] = &["enabled", "inverted", "column", "roleName", "value"];

/// What the functions of every item model work on.
fn items<'e>(cx: &Cx<'e>) -> Items<'e> {
    let state = state_of(cx.engine, cx.this).unwrap_or_else(ProxyState::new);
    Items::of(cx, state, true)
}

#[ljos_impl]
impl SortFilterProxyModel {
    #[ljos(signal, name = "primarySorterChanged")]
    fn primary_sorter_changed();

    /// Looks at the filters and sorters against the source again.
    #[ljos(invokable)]
    fn invalidate(cx: &Cx) {
        if let Some(state) = state_of(cx.engine, cx.this) {
            state.refresh(cx.engine);
        }
    }

    /// Looks at the sorters against the source again. (Nothing is
    /// cached separately from the order, so this is [`invalidate`].)
    #[ljos(invokable, name = "invalidateSorter")]
    fn invalidate_sorter(cx: &Cx) {
        Self::invalidate(cx);
    }

    /// The sorter that decides first, ahead of every priority;
    /// `null` gives the say back to the priorities.
    #[ljos(invokable, name = "setPrimarySorter")]
    fn set_primary_sorter(cx: &Cx, sorter: Value) -> Result<(), EngineError> {
        if let Some(state) = state_of(cx.engine, cx.this) {
            state.primary.set(sorter.as_object());
            state.refresh(cx.engine);
        }
        Self::emit_primary_sorter_changed(cx)
    }

    /// The source's index of the item `index` names here.
    #[ljos(invokable, name = "mapToSource")]
    fn map_to_source(cx: &Cx, index: Value) -> Result<Value, EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let row = row_to_map(e, &index, Some(me), "mapToSource")?;
        let there = state_of(e, me).and_then(|s| Some((s.source_object()?, s.source_at(row?)?)));
        Ok(match there {
            Some((source, row)) => make_index(e, Some(source), &[(row as i32, 0)]),
            None => invalid_index(e),
        })
    }

    /// The index here of the item `index` names in the source; the invalid
    /// index for one that is filtered out.
    #[ljos(invokable, name = "mapFromSource")]
    fn map_from_source(cx: &Cx, index: Value) -> Result<Value, EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let Some(state) = state_of(e, me) else {
            return Ok(invalid_index(e));
        };
        let row = row_to_map(e, &index, state.source_object(), "mapFromSource")?;
        Ok(match row.and_then(|r| state.row_of_source(r)) {
            Some(row) => make_index(e, Some(me), &[(row as i32, 0)]),
            None => invalid_index(e),
        })
    }

    /// The model index of the row: what a selection model or a view is
    /// handed; the invalid index out of range.
    #[ljos(invokable)]
    fn index(cx: &Cx, row: Value, column: Value, parent: Value) -> Result<Value, EngineError> {
        items(cx).index(&row, &column, &parent)
    }

    #[ljos(invokable, name = "hasIndex")]
    fn has_index(cx: &Cx, row: Value, column: Value, parent: Value) -> Result<bool, EngineError> {
        items(cx).has_index(&row, &column, &parent)
    }

    #[ljos(invokable)]
    fn parent(cx: &Cx, index: Value) -> Result<Value, EngineError> {
        items(cx).parent(&index)
    }

    #[ljos(invokable)]
    fn sibling(cx: &Cx, row: Value, column: Value, index: Value) -> Result<Value, EngineError> {
        items(cx).sibling(&row, &column, &index)
    }

    /// How many rows there are; none under a row.
    #[ljos(invokable, name = "rowCount")]
    fn row_count(cx: &Cx, parent: Value) -> Result<i32, EngineError> {
        items(cx).row_count(&parent)
    }

    #[ljos(invokable, name = "columnCount")]
    fn column_count(cx: &Cx, parent: Value) -> Result<i32, EngineError> {
        items(cx).column_count(&parent)
    }

    #[ljos(invokable, name = "hasChildren")]
    fn has_children(cx: &Cx, parent: Value) -> Result<bool, EngineError> {
        items(cx).has_children(&parent)
    }

    /// The value of a role of the row `index` names. A role is its name or
    /// its number; the first one when left out.
    #[ljos(invokable)]
    fn data(cx: &Cx, index: Value, role: Value) -> Result<Value, EngineError> {
        items(cx).data(&index, &role)
    }

    /// Gives a role of the row `index` names a value; false when it was
    /// not taken.
    #[ljos(invokable, name = "setData")]
    fn set_data(cx: &Cx, index: Value, value: Value, role: Value) -> Result<bool, EngineError> {
        items(cx).set_data(&index, &value, &role)
    }

    /// The `Qt.ItemFlags` of the row `index` names.
    #[ljos(invokable)]
    fn flags(cx: &Cx, index: Value) -> Result<i32, EngineError> {
        items(cx).flags(&index)
    }

    /// The indexes of the rows from `start` on whose `role` has `value`,
    /// compared the way `flags` (`Qt.MatchFlags`) says: one, or `hits` of
    /// them, -1 for all.
    #[ljos(invokable, name = "match")]
    fn find(
        cx: &Cx,
        start: Value,
        role: Value,
        value: Value,
        hits: Value,
        flags: Value,
    ) -> Result<Value, EngineError> {
        items(cx).find(&start, &role, &value, &hits, &flags)
    }

    /// From completion on the object is a model, and it follows its
    /// `model`, its lists, and every sorter and filter in them.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let Some(state) = state_of(e, me) else {
            return Ok(());
        };
        e.set_object_model(me, Some(state.clone()))?;
        // `model` and `sourceModel` are the one property by two names, so
        // what the object was made with is both's.
        let model = e.get(me, SortFilterProxyModel::MODEL)?;
        let source = e.get(me, SortFilterProxyModel::SOURCE_MODEL)?;
        if !matches!(model, Value::Undefined) {
            e.set_internal(me, SortFilterProxyModel::SOURCE_MODEL, model)?;
        } else if !matches!(source, Value::Undefined) {
            e.set_internal(me, SortFilterProxyModel::MODEL, source)?;
        }
        // From then on a change of the one is given to the other. An
        // array of objects is copied as it is written, so what one was
        // given never equals what it came from. The change that is only
        // that copy arriving is let be, or each name would hand the other
        // its copy without end, and end a binding on it.
        let mirror: Rc<Mirror> = Rc::default();
        for (from, to) in [
            (
                SortFilterProxyModel::MODEL.index,
                SortFilterProxyModel::SOURCE_MODEL,
            ),
            (
                SortFilterProxyModel::SOURCE_MODEL.index,
                SortFilterProxyModel::MODEL,
            ),
        ] {
            let mirror = mirror.clone();
            e.watch(me, from, move |e, v| {
                if mirror.came(from, v) {
                    return;
                }
                let now = || e.untrack(|| e.get(me, to)).unwrap_or_default();
                if now().change_equals(v) {
                    return;
                }
                mirror.giving.set(Some(to.index));
                let _ = e.set_internal(me, to, v.clone());
                // Its change is told inside the write, or, in a batch or a
                // flush that is going on, later.
                if mirror.giving.take() == Some(to.index) {
                    mirror.given.set(Some((to.index, now())));
                }
            })?;
        }
        let shown = state.clone();
        e.effect_in(me, move |e| {
            let model = e.get(me, SortFilterProxyModel::MODEL).unwrap_or_default();
            let filters = e.get(me, SortFilterProxyModel::FILTERS).unwrap_or_default();
            let sorters = e.get(me, SortFilterProxyModel::SORTERS).unwrap_or_default();
            // A read for the tracking only: the values are read where
            // they are kept, in `config`.
            let _ = (&filters, &sorters);
            e.track_model(&model);
            e.untrack(|| {
                shown.set_source(e, &model);
                let (filters, sorters) = e
                    .with::<SortFilterProxyModel, _>(me, |p| {
                        (p.filters.objects(), p.sorters.objects())
                    })
                    .unwrap_or_default();
                shown.watch_helpers(e, &filters, FILTER_PROPS);
                shown.watch_helpers(e, &sorters, SORTER_PROPS);
                shown.refresh(e);
            });
        })?;
        Ok(())
    }
}
