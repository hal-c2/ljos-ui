//! `ListModel` and `ListElement` (QtQml.Models).
//!
//! A `ListModel` is rows of role values. A role gets the type of the
//! first value it is given and keeps it, as in Qt: later values of
//! another type are refused (`set`, `append`) or converted
//! (`setProperty`), with Qt's warnings. With `dynamicRoles`, a role may
//! change type and a row reads a role it does not have as `undefined`.
//!
//! `ListElement`s are not objects with properties: the object creator
//! reads them from the IR ([`declare_rows`]) and they become rows. A list
//! of elements given to a role becomes a `ListModel` of its own.
//!
//! `get(i)` hands out a live object for the row: reading it reads the
//! row, writing it writes the row. It is made on first use and kept
//! until the row goes.
//!
//! What changes is said with `QAbstractItemModel`'s signals, as Qt's
//! `ListModel` says it (measured on Qt 6.11): a role is named by its
//! index among the model's roles, a clear is a removal of every row, and
//! the reset, layout, column and header signals are there but never sent.

#[cfg(not(feature = "std"))]
crate::float::float_methods!();
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::ops::Deref;

use crate::atom::Atom;
use crate::builtins::QtObject;
use crate::cx::Cx;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{ObjectId, PropIndex};
use crate::item_model::Items;
use crate::meta::MetaRef;
use crate::model::{
    ItemModel, ModelChange, ModelListener, ModelListeners, ModelRow, RowKey, RowKind, RowShape,
    row_shape,
};
use crate::object::LjosType;
use crate::types::Copied;
use crate::value::Value;
use crate::{LjosObject, WriteKind, ljos_impl};

/// `ListModel`.
#[derive(LjosObject)]
#[ljos(module = "QtQml.Models", name = "ListModel", extends = QtObject)]
pub struct ListModel {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly)]
    pub count: i32,
    /// Whether roles may change type and rows may have sparse roles.
    #[ljos(notify)]
    pub dynamic_roles: bool,
    #[ljos(skip)]
    state: Rc<ListState>,
}

impl Default for ListModel {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            count: 0,
            dynamic_roles: false,
            state: ListState::new(),
        }
    }
}

impl core::fmt::Debug for ListModel {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ListModel")
            .field("count", &self.count)
            .finish_non_exhaustive()
    }
}

/// `ListElement`: a row of the `ListModel` it is written in.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQml.Models", name = "ListElement", extends = QtObject)]
pub struct ListElement {
    #[ljos(base)]
    pub object: QtObject,
}

/// What a role holds. Set by the first value the role is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RoleKind {
    String,
    Number,
    Bool,
    /// A nested `ListModel`.
    List,
    /// An engine object.
    Object,
    /// Anything else (a JS object): kept as it is.
    Variant,
}

impl RoleKind {
    /// `None` for `null` and `undefined`, which make no role.
    fn of(engine: &Engine, v: &Value) -> Option<RoleKind> {
        Some(match v {
            Value::Undefined | Value::Null => return None,
            Value::String(_) | Value::Url(_) => RoleKind::String,
            Value::Int(_) | Value::Real(_) | Value::Enum(_) => RoleKind::Number,
            Value::Bool(_) => RoleKind::Bool,
            Value::List(_) => RoleKind::List,
            Value::Object(o) if is_list_model(engine, *o) => RoleKind::List,
            Value::Object(_) => RoleKind::Object,
            _ => RoleKind::Variant,
        })
    }

    /// Qt's name for the type, as its warnings print it.
    fn name(self) -> &'static str {
        match self {
            RoleKind::String => "String",
            RoleKind::Number => "Number",
            RoleKind::Bool => "Bool",
            RoleKind::List => "List",
            RoleKind::Object => "QObject",
            RoleKind::Variant => "VariantMap",
        }
    }

    /// What a row reads for a role it was never given.
    fn default(self) -> Value {
        match self {
            RoleKind::String => Value::string(""),
            RoleKind::Number => Value::Real(0.0),
            RoleKind::Bool => Value::Bool(false),
            RoleKind::List | RoleKind::Object | RoleKind::Variant => Value::Undefined,
        }
    }
}

fn is_list_model(engine: &Engine, obj: ObjectId) -> bool {
    engine
        .meta_of(obj)
        .is_some_and(|m| m.inherits(<ListModel as LjosType>::static_meta()))
}

#[derive(Debug)]
struct Role {
    name: Atom,
    kind: RoleKind,
}

/// Rows given together: one, as `append` and `insert` are mostly given
/// them, is held without a list of its own.
type NewRows<T> = smallvec::SmallVec<[T; 1]>;

struct ListRow {
    key: RowKey,
    /// By role; may be shorter than the role list, the rest being
    /// defaults.
    values: Vec<Value>,
    /// The object `get()` returned for the row.
    element: Option<ObjectId>,
    /// How many roles the model had when `element` was last brought up
    /// to date. Every change to the row's values brings it up to date, and
    /// a write to it goes through the row, so it is behind only when the
    /// model has gained roles since.
    synced: usize,
}

/// Who is setting a value, which decides what a type mismatch does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    /// `append`, `insert`, `set`: warn and leave the role alone.
    Object,
    /// `setProperty`: warn and convert.
    Property,
    /// A write to a `get()` object or from a delegate: leave it alone.
    Write,
}

/// The rows of a `ListModel`, shared with the views that show it.
pub(crate) struct ListState {
    this: Weak<ListState>,
    /// The `ListModel` object, once anything has reached the state
    /// through it.
    me: Cell<Option<ObjectId>>,
    roles: RefCell<Vec<Role>>,
    dynamic: Cell<bool>,
    /// The shape of a `get()` object for as many roles as it says. Roles
    /// are only added, so the count tells whether it is current.
    shape: RefCell<Option<(usize, Arc<RowShape>)>>,
    rows: RefCell<Vec<ListRow>>,
    next_key: Cell<RowKey>,
    listeners: ModelListeners,
}

impl ListState {
    fn new() -> Rc<ListState> {
        Rc::new_cyclic(|this| ListState {
            this: this.clone(),
            me: Cell::new(None),
            roles: RefCell::new(Vec::new()),
            dynamic: Cell::new(false),
            shape: RefCell::new(None),
            rows: RefCell::new(Vec::new()),
            next_key: Cell::new(0),
            listeners: ModelListeners::default(),
        })
    }

    /// The state of the `ListModel` `obj`.
    fn of(engine: &Engine, obj: ObjectId) -> Option<Rc<ListState>> {
        let (state, dynamic) = engine
            .with::<ListModel, _>(obj, |m| (m.state.clone(), m.dynamic_roles))
            .ok()?;
        state.me.set(Some(obj));
        state.dynamic.set(dynamic);
        Some(state)
    }

    fn len(&self) -> usize {
        self.rows.borrow().len()
    }

    /// About the bytes its rows hold: the table, each row's values and
    /// the text of each string. A nested model is an object of its own
    /// and counts its own.
    fn bytes(&self) -> usize {
        use core::mem::size_of;
        let rows = self.rows.borrow();
        size_of::<ListState>()
            + self.roles.borrow().capacity() * size_of::<Role>()
            + rows.capacity() * size_of::<ListRow>()
            + rows
                .iter()
                .map(|r| {
                    r.values.capacity() * size_of::<Value>()
                        + r.values
                            .iter()
                            .map(|v| match v {
                                Value::String(s) | Value::Url(s) => s.len(),
                                _ => 0,
                            })
                            .sum::<usize>()
                })
                .sum::<usize>()
    }

    fn names(&self) -> Vec<Atom> {
        self.roles.borrow().iter().map(|r| r.name.clone()).collect()
    }

    /// The shape of a `get()` object for the roles the model has now.
    fn element_shape(&self) -> Arc<RowShape> {
        let count = self.roles.borrow().len();
        if let Some((n, s)) = &*self.shape.borrow()
            && *n == count
        {
            return s.clone();
        }
        let shape = row_shape(RowKind::Element, &self.names());
        *self.shape.borrow_mut() = Some((count, shape.clone()));
        shape
    }

    fn role_index(&self, name: &str) -> Option<usize> {
        self.roles.borrow().iter().position(|r| r.name == name)
    }

    fn value(&self, row: usize, role: usize) -> Value {
        let rows = self.rows.borrow();
        match rows.get(row).and_then(|r| r.values.get(role)) {
            Some(v) => v.clone(),
            None if self.dynamic.get() => Value::Undefined,
            None => self
                .roles
                .borrow()
                .get(role)
                .map(|r| r.kind.default())
                .unwrap_or_default(),
        }
    }

    fn warn(&self, engine: &Engine, what: &str) {
        let me = self.me.get();
        let at = me.and_then(|o| engine.declared_at(o)).unwrap_or_default();
        let name = me.map_or_else(
            || "ListModel".to_owned(),
            |o| engine.warning_type_name(o, "ListModel"),
        );
        engine.warn(format!("{at}QML {name}: {what}"));
    }

    /// Where `value` goes when given to the role `name`, and as what:
    /// the role's index and the value to store, or `None` when the role
    /// is to be left alone. Makes the role when the model has none of
    /// that name.
    fn resolve(
        &self,
        engine: &Engine,
        name: &str,
        value: Value,
        source: Source,
    ) -> Option<(usize, Value)> {
        let existing = self.role_index(name);
        let Some(kind) = RoleKind::of(engine, &value) else {
            return match (&value, source, existing) {
                (Value::Null, Source::Object, _) => {
                    engine.warn(format!(
                        "<Unknown File>: {name} is null. Adding an object with a null member does \
                         not create a role for it."
                    ));
                    None
                }
                (Value::Null, Source::Property, _) => {
                    engine.warn(
                        "<Unknown File>: Can't create role for unsupported data type".to_owned(),
                    );
                    None
                }
                // `undefined` takes the role back to its default.
                (Value::Undefined, _, Some(i)) if self.dynamic.get() => Some((i, Value::Undefined)),
                (Value::Undefined, _, Some(i)) => Some((i, self.roles.borrow()[i].kind.default())),
                _ => None,
            };
        };
        let Some(i) = existing else {
            if source == Source::Write {
                return None;
            }
            let mut roles = self.roles.borrow_mut();
            roles.push(Role {
                name: Atom::intern(name),
                kind,
            });
            let i = roles.len() - 1;
            drop(roles);
            return Some((i, self.stored(engine, value)));
        };
        let has = self.roles.borrow()[i].kind;
        if has == kind {
            return Some((i, self.stored(engine, value)));
        }
        if self.dynamic.get() {
            self.roles.borrow_mut()[i].kind = kind;
            return Some((i, self.stored(engine, value)));
        }
        if source == Source::Write {
            return None;
        }
        engine.warn(format!(
            "<Unknown File>: Can't assign to existing role '{name}' of different type [{} -> {}]",
            kind.name(),
            has.name()
        ));
        if source == Source::Object {
            return None;
        }
        let converted = match has {
            RoleKind::String => Value::String(engine.to_js_string(&value)),
            RoleKind::Number => {
                let n = value.to_number();
                Value::Real(if n.is_nan() { 0.0 } else { n })
            }
            RoleKind::Bool => Value::Bool(value.to_boolean()),
            RoleKind::List | RoleKind::Object | RoleKind::Variant => return None,
        };
        Some((i, converted))
    }

    /// `value` as a row keeps it: numbers are JS numbers, and a list is
    /// a model of its own.
    fn stored(&self, engine: &Engine, value: Value) -> Value {
        match value {
            Value::Int(n) => Value::Real(f64::from(n)),
            Value::Enum(_) => Value::Real(value.to_number()),
            // A script reading the row is given a copy each time.
            Value::Map(_) => engine.copied_on_read(value),
            Value::List(items) => {
                let rows: Vec<Entries> = items
                    .iter()
                    .filter_map(|v| entries_of(engine, v.clone()))
                    .collect();
                match self.me.get() {
                    Some(me) => nested_model(engine, me, rows),
                    None => Value::Undefined,
                }
            }
            v => v,
        }
    }

    /// Puts `v` at `role` of a row's values, filling what is before it.
    fn put(&self, values: &mut Vec<Value>, role: usize, v: Value) {
        let roles = self.roles.borrow();
        while values.len() <= role {
            let d = if self.dynamic.get() {
                Value::Undefined
            } else {
                roles
                    .get(values.len())
                    .map(|r| r.kind.default())
                    .unwrap_or_default()
            };
            values.push(d);
        }
        values[role] = v;
    }

    /// Sends the signal `name` with what `args` makes, when anything
    /// listens: model indexes are made by script and most models are
    /// heard only by their views.
    fn tell(&self, engine: &Engine, name: &str, args: impl FnOnce(ObjectId) -> Vec<Value>) {
        let Some(me) = self.me.get().filter(|me| engine.any_connection(*me)) else {
            return;
        };
        let Some(s) = <ListModel as LjosType>::static_meta().signal_index(name) else {
            return;
        };
        if engine.signal_connected(me, s) {
            let _ = engine.emit(me, s, &args(me));
        }
    }

    /// `first` to `last`, under no parent, as the row signals give them.
    fn tell_rows(&self, engine: &Engine, name: &str, first: usize, count: usize) {
        self.tell(engine, name, |_| {
            vec![
                crate::item_selection::invalid_index(engine),
                Value::Int(first as i32),
                Value::Int((first + count) as i32 - 1),
            ]
        });
    }

    /// After a change: the count, the views, then the signal `tell`
    /// sends, as one batch so what depends on several of them runs once
    /// and `countChanged` comes last, as in Qt.
    fn changed(
        &self,
        engine: &Engine,
        had_roles: usize,
        change: Option<ModelChange>,
        tell: impl FnOnce(),
    ) {
        engine.batch(|| {
            if let Some(me) = self.me.get() {
                let _ = engine.write_internal(
                    me,
                    ListModel::COUNT.index,
                    Value::Int(self.len() as i32),
                    WriteKind::Imperative,
                );
            }
            if self.roles.borrow().len() != had_roles {
                self.listeners.emit(engine, &ModelChange::RolesChanged);
            }
            if let Some(c) = change {
                self.listeners.emit(engine, &c);
            }
            tell();
        });
    }

    fn make_rows<K: Deref<Target = str>, E: IntoIterator<Item = (K, Value)>>(
        &self,
        engine: &Engine,
        items: impl IntoIterator<Item = E>,
    ) -> NewRows<ListRow> {
        items
            .into_iter()
            .map(|entries| {
                let entries = entries.into_iter();
                let n = entries.size_hint().0;
                let mut values = Vec::with_capacity(self.roles.borrow().len().max(n));
                for (name, v) in entries {
                    if let Some((i, v)) = self.resolve(engine, &name, v, Source::Object) {
                        self.put(&mut values, i, v);
                    }
                }
                let key = self.next_key.get();
                self.next_key.set(key + 1);
                ListRow {
                    key,
                    values,
                    element: None,
                    synced: 0,
                }
            })
            .collect()
    }

    fn insert<K: Deref<Target = str>, E: IntoIterator<Item = (K, Value)>>(
        &self,
        engine: &Engine,
        at: usize,
        items: impl IntoIterator<Item = E>,
    ) {
        let had = self.roles.borrow().len();
        let rows = self.make_rows(engine, items);
        let count = rows.len();
        if count == 0 {
            return;
        }
        self.listeners.emit(
            engine,
            &ModelChange::RowsAboutToBeInserted { first: at, count },
        );
        self.tell_rows(engine, "rowsAboutToBeInserted", at, count);
        {
            let mut all = self.rows.borrow_mut();
            if at == all.len() {
                all.extend(rows);
            } else {
                all.splice(at..at, rows);
            }
        }
        self.changed(
            engine,
            had,
            Some(ModelChange::RowsInserted { first: at, count }),
            || self.tell_rows(engine, "rowsInserted", at, count),
        );
    }

    fn remove(&self, engine: &Engine, first: usize, count: usize) {
        self.listeners
            .emit(engine, &ModelChange::RowsAboutToBeRemoved { first, count });
        self.tell_rows(engine, "rowsAboutToBeRemoved", first, count);
        // A listener may have changed the model.
        let len = self.len();
        let first = first.min(len);
        let count = count.min(len - first);
        let gone: Vec<ListRow> = self.rows.borrow_mut().drain(first..first + count).collect();
        let roles = self.roles.borrow().len();
        self.changed(
            engine,
            roles,
            Some(ModelChange::RowsRemoved { first, count }),
            || {
                if count > 0 {
                    self.tell_rows(engine, "rowsRemoved", first, count);
                }
            },
        );
        for row in gone {
            self.drop_row(engine, row);
        }
    }

    /// What a row owned goes with it. Deferred: a handler may be running
    /// in one of them.
    fn drop_row(&self, engine: &Engine, row: ListRow) {
        if let Some(e) = row.element {
            engine.destroy(e);
        }
        for v in &row.values {
            if let Value::Object(o) = v
                && engine.owner(*o) == self.me.get()
                && is_list_model(engine, *o)
            {
                engine.destroy(*o);
            }
        }
    }

    fn move_rows(&self, engine: &Engine, from: usize, to: usize, count: usize) {
        // Qt names the row the moved ones go before, as it was.
        let before = if to > from { to + count } else { to };
        let tell = |name: &str| {
            self.tell(engine, name, |_| {
                let none = crate::item_selection::invalid_index(engine);
                vec![
                    none.clone(),
                    Value::Int(from as i32),
                    Value::Int((from + count) as i32 - 1),
                    none,
                    Value::Int(before as i32),
                ]
            });
        };
        tell("rowsAboutToBeMoved");
        {
            let mut rows = self.rows.borrow_mut();
            let moved: Vec<ListRow> = rows.drain(from..from + count).collect();
            rows.splice(to..to, moved);
        }
        let roles = self.roles.borrow().len();
        self.changed(
            engine,
            roles,
            Some(ModelChange::RowsMoved { from, to, count }),
            || tell("rowsMoved"),
        );
    }

    /// Gives `row` the values in `entries`. True when any was taken.
    fn set_fields<K: Deref<Target = str>>(
        &self,
        engine: &Engine,
        row: usize,
        entries: impl IntoIterator<Item = (K, Value)>,
        source: Source,
    ) -> bool {
        let had = self.roles.borrow().len();
        let mut changed = Vec::new();
        let mut ids = Vec::new();
        for (name, v) in entries {
            let Some((i, v)) = self.resolve(engine, &name, v, source) else {
                continue;
            };
            // A write of the value the role already has is still a
            // change Qt tells its views of (measured on Qt 6.11: a
            // DelegateChooser remakes the row's delegate), so there is
            // no same-value shortcut here. Bindings do not re-run for
            // it: the row objects' writes cut off at equality.
            let old = self.value(row, i);
            let new_obj = v.as_object();
            let mut values = match self.rows.borrow_mut().get_mut(row) {
                Some(r) => core::mem::take(&mut r.values),
                None => return false,
            };
            self.put(&mut values, i, v);
            if let Some(r) = self.rows.borrow_mut().get_mut(row) {
                r.values = values;
            }
            if let Value::Object(o) = old
                && Some(o) != new_obj
                && engine.owner(o) == self.me.get()
                && is_list_model(engine, o)
            {
                engine.destroy(o);
            }
            changed.push(Atom::intern(&name));
            ids.push(Value::Int(i as i32));
        }
        let any = !changed.is_empty();
        if any {
            self.sync_element(engine, row);
        }
        if any || self.roles.borrow().len() != had {
            self.changed(
                engine,
                had,
                any.then_some(ModelChange::DataChanged {
                    first: row,
                    count: 1,
                    roles: changed,
                }),
                || {
                    if any {
                        self.tell(engine, "dataChanged", |me| {
                            let at = crate::item_selection::make_index(
                                engine,
                                Some(me),
                                &[(row as i32, 0)],
                            );
                            vec![at.clone(), at, Value::list(ids)]
                        });
                    }
                },
            );
        }
        any
    }

    fn clear(&self, engine: &Engine) {
        let count = self.len();
        if count == 0 {
            return;
        }
        self.listeners.emit(
            engine,
            &ModelChange::RowsAboutToBeRemoved { first: 0, count },
        );
        self.tell_rows(engine, "rowsAboutToBeRemoved", 0, count);
        let gone: Vec<ListRow> = core::mem::take(&mut *self.rows.borrow_mut());
        if gone.is_empty() {
            return;
        }
        let roles = self.roles.borrow().len();
        self.changed(
            engine,
            roles,
            Some(ModelChange::RowsRemoved {
                first: 0,
                count: gone.len(),
            }),
            || self.tell_rows(engine, "rowsRemoved", 0, gone.len()),
        );
        for row in gone {
            self.drop_row(engine, row);
        }
    }

    /// The live object for `row`, made on first use.
    fn element(&self, engine: &Engine, row: usize) -> Value {
        let (existing, key, synced) = match self.rows.borrow().get(row) {
            Some(r) => (r.element, r.key, r.synced),
            None => return Value::Undefined,
        };
        if let Some(e) = existing.filter(|e| engine.is_alive(*e)) {
            if synced != self.roles.borrow().len() {
                self.sync_element(engine, row);
            }
            return Value::Object(e);
        }
        let shape = self.element_shape();
        let Ok(e) = engine.create_with(
            shape.meta.clone(),
            Box::new(ModelRow::default()),
            self.me.get(),
        ) else {
            return Value::Undefined;
        };
        let this = self.this.clone();
        engine.set_write_hook(
            e,
            Some(Rc::new(
                move |engine: &Engine, prop: PropIndex, v: &Value| {
                    let Some(state) = this.upgrade() else {
                        return true;
                    };
                    let name = engine
                        .meta_of(e)
                        .and_then(|m| m.property(prop).map(|p| p.name.to_string()));
                    let row = state.rows.borrow().iter().position(|r| r.key == key);
                    if let (Some(name), Some(row)) = (name, row) {
                        state.set_fields(engine, row, vec![(name, v.clone())], Source::Write);
                    }
                    true
                },
            )),
        );
        if let Some(r) = self.rows.borrow_mut().get_mut(row) {
            r.element = Some(e);
        }
        self.sync_element(engine, row);
        Value::Object(e)
    }

    /// Brings the `get()` object of `row` up to date with the row, and
    /// with the roles the model has gained since it was made.
    fn sync_element(&self, engine: &Engine, row: usize) {
        let element = self.rows.borrow().get(row).and_then(|r| r.element);
        let Some(e) = element.filter(|e| engine.is_alive(*e)) else {
            return;
        };
        let shape = self.element_shape();
        let current = engine
            .meta_of(e)
            .is_some_and(|m| MetaRef::ptr_eq(&m, &shape.meta));
        if !current && engine.extend_meta(e, shape.meta.clone()).is_err() {
            return;
        }
        for (name, p) in &shape.roles {
            if let Some(i) = self.role_index(name) {
                let _ = engine.write_internal(e, *p, self.value(row, i), WriteKind::Imperative);
            }
        }
        let count = self.roles.borrow().len();
        if let Some(r) = self.rows.borrow_mut().get_mut(row) {
            r.synced = count;
        }
    }
}

impl ItemModel for ListState {
    fn row_count(&self) -> usize {
        self.len()
    }

    fn role_names(&self) -> Vec<Atom> {
        self.names()
    }

    fn data(&self, _: &Engine, row: usize, role: &str) -> Value {
        match self.role_index(role) {
            Some(i) if row < self.len() => self.value(row, i),
            _ => Value::Undefined,
        }
    }

    fn set_data(&self, engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        row < self.len()
            && self.set_fields(
                engine,
                row,
                vec![(role.to_owned(), value.clone())],
                Source::Write,
            )
    }

    fn set_converted(&self, engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        if row >= self.len() || self.role_index(role).is_none() {
            return false;
        }
        let value = match value {
            Value::Undefined => Value::Null,
            v => v.clone(),
        };
        let Some((i, value)) = self.resolve(engine, role, value, Source::Property) else {
            return false;
        };
        // Qt says a number or a bool that stays is no change, and a text
        // that does is one.
        if matches!(value, Value::Real(_) | Value::Bool(_))
            && value.strict_equals(&self.value(row, i))
        {
            return false;
        }
        self.set_fields(engine, row, [(role, value)], Source::Write)
    }

    fn row_key(&self, row: usize) -> RowKey {
        self.rows.borrow().get(row).map_or(RowKey::MAX, |r| r.key)
    }

    fn model_data(&self, _: &Engine, row: usize) -> Option<Value> {
        // Qt gives the delegates of a one-role model that role as
        // `modelData`.
        (self.roles.borrow().len() == 1 && row < self.len()).then(|| self.value(row, 0))
    }

    fn subscribe(&self, listener: ModelListener) -> u64 {
        self.listeners.add(listener)
    }

    fn unsubscribe(&self, id: u64) {
        self.listeners.remove(id);
    }
}

/// The roles and values of an object given to `append` and the like:
/// read as the call crossed ([`Copied`]), or still a script's.
fn entries_of(engine: &Engine, v: Value) -> Option<Entries> {
    match v {
        Value::Map(fields) => Some(Entries::Map(fields)),
        Value::Js(_) => Some(Entries::Read(
            engine
                .js_object_entries(&v)
                .into_iter()
                .map(|(k, v)| (Atom::from(k), v))
                .collect(),
        )),
        _ => None,
    }
}

/// The fields of an object given to `append` and the like. The map a
/// call crossed with is read where it is: the caller holds it too.
enum Entries {
    Map(Arc<Vec<(Atom, Value)>>),
    Read(Vec<(Atom, Value)>),
}

impl IntoIterator for Entries {
    type Item = (Atom, Value);
    type IntoIter = EntriesIter;

    fn into_iter(self) -> EntriesIter {
        match self {
            Entries::Map(fields) => match Arc::try_unwrap(fields) {
                Ok(fields) => EntriesIter::Read(fields.into_iter()),
                Err(fields) => EntriesIter::Map(fields, 0),
            },
            Entries::Read(fields) => EntriesIter::Read(fields.into_iter()),
        }
    }
}

enum EntriesIter {
    Map(Arc<Vec<(Atom, Value)>>, usize),
    Read(alloc::vec::IntoIter<(Atom, Value)>),
}

impl Iterator for EntriesIter {
    type Item = (Atom, Value);

    fn next(&mut self) -> Option<(Atom, Value)> {
        match self {
            EntriesIter::Map(fields, at) => {
                let field = fields.get(*at)?.clone();
                *at += 1;
                Some(field)
            }
            EntriesIter::Read(fields) => fields.next(),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            EntriesIter::Map(fields, at) => {
                let n = fields.len() - *at;
                (n, Some(n))
            }
            EntriesIter::Read(fields) => fields.size_hint(),
        }
    }
}

/// An index argument: JS numbers are truncated, as Qt does.
fn index_of(v: &Value) -> Option<i64> {
    let n = v.as_number()?;
    n.is_finite().then(|| n.trunc() as i64)
}

/// Gives the `ListModel` `model` the rows it is declared with. Nothing
/// is told: nobody can be listening yet.
pub(crate) fn declare_rows<K: Deref<Target = str>, E: IntoIterator<Item = (K, Value)>>(
    engine: &Engine,
    model: ObjectId,
    rows: Vec<E>,
) {
    let Some(state) = ListState::of(engine, model) else {
        return;
    };
    let rows = state.make_rows(engine, rows);
    state.rows.borrow_mut().extend(rows);
    let _ = engine.write_internal(
        model,
        ListModel::COUNT.index,
        Value::Int(state.len() as i32),
        WriteKind::Initial,
    );
}

/// A `ListModel` holding `rows`, owned by the model `owner`: what a list
/// in a role is.
pub(crate) fn nested_model<K: Deref<Target = str>, E: IntoIterator<Item = (K, Value)>>(
    engine: &Engine,
    owner: ObjectId,
    rows: Vec<E>,
) -> Value {
    match engine.create_native_incomplete(ListModel::default(), Some(owner)) {
        Ok(id) => {
            declare_rows(engine, id, rows);
            Value::Object(id)
        }
        Err(_) => Value::Undefined,
    }
}

/// What the functions of every item model work on.
fn items<'e>(cx: &Cx<'e>) -> Items<'e> {
    let state = ListState::of(cx.engine, cx.this).unwrap_or_else(ListState::new);
    Items::of(cx, state, false)
}

#[ljos_impl]
impl ListModel {
    #[ljos(signal, name = "dataChanged")]
    fn data_changed(top_left: Value, bottom_right: Value, roles: Value);

    #[ljos(signal, name = "headerDataChanged")]
    fn header_data_changed(orientation: i32, first: i32, last: i32);

    #[ljos(signal, name = "layoutAboutToBeChanged")]
    fn layout_about_to_be_changed(parents: Value, hint: i32);

    #[ljos(signal, name = "layoutChanged")]
    fn layout_changed(parents: Value, hint: i32);

    #[ljos(signal, name = "modelAboutToBeReset")]
    fn model_about_to_be_reset();

    #[ljos(signal, name = "modelReset")]
    fn model_reset();

    #[ljos(signal, name = "rowsAboutToBeInserted")]
    fn rows_about_to_be_inserted(parent: Value, first: i32, last: i32);

    #[ljos(signal, name = "rowsInserted")]
    fn rows_inserted(parent: Value, first: i32, last: i32);

    #[ljos(signal, name = "rowsAboutToBeRemoved")]
    fn rows_about_to_be_removed(parent: Value, first: i32, last: i32);

    #[ljos(signal, name = "rowsRemoved")]
    fn rows_removed(parent: Value, first: i32, last: i32);

    #[ljos(signal, name = "rowsAboutToBeMoved")]
    fn rows_about_to_be_moved(
        source_parent: Value,
        source_start: i32,
        source_end: i32,
        destination_parent: Value,
        destination_row: i32,
    );

    #[ljos(signal, name = "rowsMoved")]
    fn rows_moved(
        source_parent: Value,
        source_start: i32,
        source_end: i32,
        destination_parent: Value,
        destination_row: i32,
    );

    #[ljos(signal, name = "columnsAboutToBeInserted")]
    fn columns_about_to_be_inserted(parent: Value, first: i32, last: i32);

    #[ljos(signal, name = "columnsInserted")]
    fn columns_inserted(parent: Value, first: i32, last: i32);

    #[ljos(signal, name = "columnsAboutToBeRemoved")]
    fn columns_about_to_be_removed(parent: Value, first: i32, last: i32);

    #[ljos(signal, name = "columnsRemoved")]
    fn columns_removed(parent: Value, first: i32, last: i32);

    #[ljos(signal, name = "columnsAboutToBeMoved")]
    fn columns_about_to_be_moved(
        source_parent: Value,
        source_start: i32,
        source_end: i32,
        destination_parent: Value,
        destination_column: i32,
    );

    #[ljos(signal, name = "columnsMoved")]
    fn columns_moved(
        source_parent: Value,
        source_start: i32,
        source_end: i32,
        destination_parent: Value,
        destination_column: i32,
    );

    /// The model index of the row: what a selection model or a view is
    /// handed; the invalid index out of range.
    #[ljos(invokable)]
    fn index(cx: &Cx, row: Value, column: Value, parent: Value) -> Result<Value, EngineError> {
        items(cx).index(&row, &column, &parent)
    }

    #[ljos(invokable, reads_only, name = "hasIndex")]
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
    #[ljos(invokable, reads_only, name = "rowCount")]
    fn row_count(cx: &Cx, parent: Value) -> Result<i32, EngineError> {
        items(cx).row_count(&parent)
    }

    #[ljos(invokable, reads_only, name = "columnCount")]
    fn column_count(cx: &Cx, parent: Value) -> Result<i32, EngineError> {
        items(cx).column_count(&parent)
    }

    #[ljos(invokable, reads_only, name = "hasChildren")]
    fn has_children(cx: &Cx, parent: Value) -> Result<bool, EngineError> {
        items(cx).has_children(&parent)
    }

    /// The value of a role of the row `index` names. A role is its name or
    /// its number; the first one when left out.
    #[ljos(invokable, reads_only)]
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
    #[ljos(invokable, reads_only)]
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

    /// The row at `index` as a live object; `undefined` out of range.
    #[ljos(invokable, reads_only)]
    fn get(cx: &Cx, index: Value) -> Value {
        let Some(state) = ListState::of(cx.engine, cx.this) else {
            return Value::Undefined;
        };
        match index_of(&index) {
            Some(i) if i >= 0 && (i as usize) < state.len() => state.element(cx.engine, i as usize),
            _ => Value::Undefined,
        }
    }

    /// Adds a row from a JS object, or one per object of an array.
    #[ljos(invokable)]
    fn append(cx: &Cx, item: Copied) {
        let Some(state) = ListState::of(cx.engine, cx.this) else {
            return;
        };
        match rows_of(cx.engine, item.0) {
            Some(rows) => state.insert(cx.engine, state.len(), rows),
            None => state.warn(cx.engine, "append: value is not an object"),
        }
    }

    #[ljos(invokable)]
    fn insert(cx: &Cx, index: Value, item: Copied) {
        let Some(state) = ListState::of(cx.engine, cx.this) else {
            return;
        };
        let at = index_of(&index).unwrap_or(-1);
        if at < 0 || at as usize > state.len() {
            state.warn(cx.engine, &format!("insert: index {at} out of range"));
            return;
        }
        match rows_of(cx.engine, item.0) {
            Some(rows) => state.insert(cx.engine, at as usize, rows),
            None => state.warn(cx.engine, "insert: value is not an object"),
        }
    }

    /// Removes `count` rows (one when not given) from `index`.
    #[ljos(invokable)]
    fn remove(cx: &Cx, index: Value, count: Value) {
        let Some(state) = ListState::of(cx.engine, cx.this) else {
            return;
        };
        let first = index_of(&index).unwrap_or(-1);
        let n = match count {
            Value::Undefined => 1,
            c => index_of(&c).unwrap_or(0),
        };
        let len = state.len() as i64;
        if first < 0 || n <= 0 || first + n > len {
            state.warn(
                cx.engine,
                &format!(
                    "remove: indices [{first} - {}] out of range [0 - {len}]",
                    first + n
                ),
            );
            return;
        }
        state.remove(cx.engine, first as usize, n as usize);
    }

    /// Moves `count` rows from `from` so that the first of them ends up
    /// at `to`.
    #[ljos(invokable, name = "move")]
    fn move_rows(cx: &Cx, from: Value, to: Value, count: Value) {
        let Some(state) = ListState::of(cx.engine, cx.this) else {
            return;
        };
        let (from, to, n) = (
            index_of(&from).unwrap_or(-1),
            index_of(&to).unwrap_or(-1),
            index_of(&count).unwrap_or(-1),
        );
        let len = state.len() as i64;
        if n < 0 || from < 0 || to < 0 || from + n > len || to + n > len {
            state.warn(cx.engine, "move: out of range");
            return;
        }
        if n == 0 || from == to {
            return;
        }
        state.move_rows(cx.engine, from as usize, to as usize, n as usize);
    }

    /// Changes the roles of the row at `index` that `item` names. At
    /// `count` it appends.
    #[ljos(invokable)]
    fn set(cx: &Cx, index: Value, item: Copied) {
        let Some(state) = ListState::of(cx.engine, cx.this) else {
            return;
        };
        let at = index_of(&index).unwrap_or(-1);
        if at < 0 || at as usize > state.len() {
            state.warn(cx.engine, &format!("set: index {at} out of range"));
            return;
        }
        let Some(entries) = entries_of(cx.engine, item.0) else {
            state.warn(cx.engine, "set: value is not an object");
            return;
        };
        if at as usize == state.len() {
            state.insert(cx.engine, at as usize, vec![entries]);
        } else {
            state.set_fields(cx.engine, at as usize, entries, Source::Object);
        }
    }

    #[ljos(invokable, name = "setProperty")]
    fn set_property(cx: &Cx, index: Value, property: Value, value: Value) {
        let Some(state) = ListState::of(cx.engine, cx.this) else {
            return;
        };
        let at = index_of(&index).unwrap_or(-1);
        if at < 0 || at as usize >= state.len() {
            state.warn(cx.engine, &format!("set: index {at} out of range"));
            return;
        }
        let name = cx.engine.to_js_string(&property).to_string();
        state.set_fields(
            cx.engine,
            at as usize,
            vec![(name, value)],
            Source::Property,
        );
    }

    #[ljos(invokable)]
    fn clear(cx: &Cx) {
        if let Some(state) = ListState::of(cx.engine, cx.this) {
            state.clear(cx.engine);
        }
    }

    /// The `ListElement`s were read from the IR; the objects made for
    /// them have nothing left to do.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let element = <ListElement as LjosType>::static_meta();
        for c in cx.engine.children(cx.this) {
            if cx.engine.meta_of(c).is_some_and(|m| m.inherits(element)) {
                cx.engine.destroy(c);
            }
        }
        Ok(())
    }
}

/// The rows an argument of `append` or `insert` stands for.
fn rows_of(engine: &Engine, item: Value) -> Option<NewRows<Entries>> {
    match item {
        Value::List(items) => items
            .iter()
            .map(|v| entries_of(engine, v.clone()))
            .collect(),
        v => entries_of(engine, v).map(|e| smallvec::smallvec![e]),
    }
}

impl Engine {
    /// The state of the `ListModel` `obj`, for a view.
    pub(crate) fn list_model_state(&self, obj: ObjectId) -> Option<Rc<dyn ItemModel>> {
        ListState::of(self, obj).map(|s| s as Rc<dyn ItemModel>)
    }

    /// The rows of the `ListModel` `obj` and about the bytes they hold;
    /// `None` for an object that is no `ListModel`.
    pub fn list_model_memory(&self, obj: ObjectId) -> Option<(usize, usize)> {
        let state = self.with::<ListModel, _>(obj, |m| m.state.clone()).ok()?;
        Some((state.len(), state.bytes()))
    }
}

/// A role's value as a dev reload carries it.
#[derive(Clone, Debug, PartialEq)]
pub enum CarriedCell {
    Plain(Value),
    /// A nested model, by its rows.
    Nested(CarriedRows),
}

/// A model's rows as a dev reload carries them: by role name, as the
/// model made from the new file starts with no roles.
pub type CarriedRows = Vec<Vec<(String, CarriedCell)>>;

fn carried_rows(engine: &Engine, state: &ListState) -> CarriedRows {
    let names = state.names();
    (0..state.len())
        .map(|row| {
            let mut cells = Vec::with_capacity(names.len());
            for (role, name) in names.iter().enumerate() {
                let cell = match state.value(row, role) {
                    Value::Undefined | Value::Null => continue,
                    Value::Object(o) => match ListState::of(engine, o) {
                        Some(nested) if is_list_model(engine, o) => {
                            CarriedCell::Nested(carried_rows(engine, &nested))
                        }
                        // An object of the old tree means nothing in the
                        // new one.
                        _ => continue,
                    },
                    v => CarriedCell::Plain(v),
                };
                cells.push((name.to_string(), cell));
            }
            cells
        })
        .collect()
}

pub(crate) fn restored_rows(
    engine: &Engine,
    model: ObjectId,
    rows: CarriedRows,
) -> Vec<Vec<(String, Value)>> {
    rows.into_iter()
        .map(|cells| {
            cells
                .into_iter()
                .map(|(name, cell)| {
                    let v = match cell {
                        CarriedCell::Plain(v) => v,
                        CarriedCell::Nested(rows) => {
                            let rows = restored_rows(engine, model, rows);
                            nested_model(engine, model, rows)
                        }
                    };
                    (name, v)
                })
                .collect()
        })
        .collect()
}

/// The rows a script appended, removed or changed go on across a dev
/// reload. (When the file's `ListElement`s were edited, the engine does
/// not ask: the file wins.)
impl crate::Migrate for ListModel {
    const VERSION: u32 = 1;
    type State = CarriedRows;

    fn snapshot(engine: &Engine, obj: ObjectId) -> Option<CarriedRows> {
        let state = ListState::of(engine, obj)?;
        Some(carried_rows(engine, &state))
    }

    fn migrate(
        engine: &Engine,
        obj: ObjectId,
        _from: u32,
        rows: CarriedRows,
    ) -> Result<(), String> {
        let state = ListState::of(engine, obj).ok_or("not a ListModel")?;
        // The usual case, and views are not told of rows going and
        // coming.
        if carried_rows(engine, &state) == rows {
            return Ok(());
        }
        state.clear(engine);
        let rows = restored_rows(engine, obj, rows);
        state.insert(engine, 0, rows);
        Ok(())
    }
}

/// Past this many pairs of old and new rows the rows are not matched: the
/// file's replace them.
const MOST_MATCHED: usize = 1 << 22;

/// Takes the `ListModel` `model`, declared with the rows `old`, to the
/// rows `new` an edit of its `ListElement`s declares, by its own inserts,
/// removes, moves and sets: a view keeps the delegates of the rows that
/// stay, as when a script changes the model. Rows a script changed since
/// are the file's again, as a full reload has them.
pub(crate) fn reload_rows(engine: &Engine, model: ObjectId, old: CarriedRows, new: CarriedRows) {
    let Some(state) = ListState::of(engine, model) else {
        return;
    };
    let (old, new) = (stored_rows(old), stored_rows(new));
    if old == new {
        return;
    }
    let live = carried_rows(engine, &state);
    let held = live.len() == old.len() && live.iter().zip(&old).all(|(l, o)| holds(engine, l, o));
    engine.batch(|| {
        if !held || old.len().saturating_mul(new.len()) > MOST_MATCHED {
            state.clear(engine);
            let rows = restored_rows(engine, model, new);
            state.insert(engine, 0, rows);
            return;
        }
        let to = matched_rows(&old, &new);
        let kept: Vec<bool> = {
            let mut k = vec![false; old.len()];
            for i in to.iter().flatten() {
                k[*i] = true;
            }
            k
        };
        // By the old row each live row was, from the last.
        let mut cur: Vec<Option<usize>> = (0..old.len()).map(Some).collect();
        for i in (0..old.len()).rev().filter(|&i| !kept[i]) {
            state.remove(engine, i, 1);
            cur.remove(i);
        }
        for (j, row) in new.iter().enumerate() {
            let Some(i) = to[j] else {
                let rows = restored_rows(engine, model, vec![row.clone()]);
                state.insert(engine, j, rows);
                cur.insert(j, None);
                continue;
            };
            let Some(at) = cur.iter().position(|c| *c == Some(i)) else {
                continue;
            };
            if at != j {
                state.move_rows(engine, at, j, 1);
                let c = cur.remove(at);
                cur.insert(j, c);
            }
            if old[i] == *row {
                continue;
            }
            // What changed, and a role no longer given back to its
            // default.
            let changed = row.iter().filter(|c| !old[i].contains(c)).cloned();
            let entries: Vec<_> = restored_rows(engine, model, vec![changed.collect()])
                .pop()
                .unwrap_or_default()
                .into_iter()
                .chain(
                    old[i]
                        .iter()
                        .filter(|(n, _)| !row.iter().any(|(m, _)| m == n))
                        .map(|(n, _)| (n.clone(), Value::Undefined)),
                )
                .collect();
            state.set_fields(engine, j, entries, Source::Object);
        }
    });
}

/// `rows` as a model stores them: numbers as JS numbers, no role given
/// `undefined` or `null`, and the roles of a row in name order.
fn stored_rows(rows: CarriedRows) -> CarriedRows {
    rows.into_iter()
        .map(|cells| {
            let mut cells: Vec<(String, CarriedCell)> = cells
                .into_iter()
                .filter_map(|(name, cell)| {
                    let cell = match cell {
                        CarriedCell::Plain(Value::Undefined | Value::Null) => return None,
                        CarriedCell::Plain(v @ (Value::Int(_) | Value::Enum(_))) => {
                            CarriedCell::Plain(Value::Real(v.to_number()))
                        }
                        CarriedCell::Plain(v) => CarriedCell::Plain(v),
                        CarriedCell::Nested(rows) => CarriedCell::Nested(stored_rows(rows)),
                    };
                    Some((name, cell))
                })
                .collect();
            cells.sort_by(|a, b| a.0.cmp(&b.0));
            cells
        })
        .collect()
}

/// Whether the live row `live` is the declared `row`: each role it
/// declares has its value, and any other has its default.
fn holds(engine: &Engine, live: &[(String, CarriedCell)], row: &[(String, CarriedCell)]) -> bool {
    let live = stored_rows(vec![live.to_vec()]).pop().unwrap_or_default();
    row.iter().all(|c| live.contains(c))
        && live.iter().all(|(name, cell)| {
            row.iter().any(|(n, _)| n == name)
                || matches!(cell, CarriedCell::Plain(v)
                    if RoleKind::of(engine, v).is_some_and(|k| k.default() == *v))
        })
}

/// Per new row, the old row it goes on as: the most rows that keep their
/// order, then one of the same values elsewhere (moved), then one in the
/// same gap between those that stay (given other values). `None` for one
/// inserted.
fn matched_rows(old: &CarriedRows, new: &CarriedRows) -> Vec<Option<usize>> {
    let (n, m) = (old.len(), new.len());
    // Longest common run, from the ends.
    let mut len = vec![0u32; (n + 1) * (m + 1)];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            len[at(i, j)] = if old[i] == new[j] {
                len[at(i + 1, j + 1)] + 1
            } else {
                len[at(i + 1, j)].max(len[at(i, j + 1)])
            };
        }
    }
    let mut to = vec![None; m];
    let mut used = vec![false; n];
    let mut anchors = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if old[i] == new[j] {
            to[j] = Some(i);
            used[i] = true;
            anchors.push((i, j));
            i += 1;
            j += 1;
        } else if len[at(i + 1, j)] >= len[at(i, j + 1)] {
            i += 1;
        } else {
            j += 1;
        }
    }
    for j in 0..m {
        if to[j].is_none()
            && let Some(i) = (0..n).find(|&i| !used[i] && old[i] == new[j])
        {
            to[j] = Some(i);
            used[i] = true;
        }
    }
    for (j, t) in to.iter_mut().enumerate() {
        if t.is_some() {
            continue;
        }
        let lo = anchors
            .iter()
            .rev()
            .find(|a| a.1 < j)
            .map_or(0, |a| a.0 + 1);
        let hi = anchors.iter().find(|a| a.1 > j).map_or(n, |a| a.0);
        if let Some(i) = (lo..hi).find(|&i| !used[i]) {
            *t = Some(i);
            used[i] = true;
        }
    }
    to
}
