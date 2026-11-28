//! Item models on the web: what a property holds as a model, read with the
//! native `ItemModel` API. The rows stay in the runtime's model; reads go to
//! it, so a read inside a paint item's `read` is tracked as any other.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;

use super::store::{Atom, Call, ENGINE, Engine, ObjectId};
use super::value::Value;

/// As natively.
pub type RowKey = u64;

/// What changed in a model, as natively.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelChange {
    RowsAboutToBeInserted {
        first: usize,
        count: usize,
    },
    RowsAboutToBeRemoved {
        first: usize,
        count: usize,
    },
    RowsInserted {
        first: usize,
        count: usize,
    },
    RowsRemoved {
        first: usize,
        count: usize,
    },
    RowsMoved {
        from: usize,
        to: usize,
        count: usize,
    },
    DataChanged {
        first: usize,
        count: usize,
        roles: Vec<Atom>,
    },
    RolesChanged,
    ModelReset,
}

/// Receives a model's changes.
pub type ModelListener = Rc<dyn Fn(&Engine, &ModelChange)>;

/// A model's listeners, for a model written in Rust, as natively.
#[derive(Default)]
pub struct ModelListeners {
    next: Cell<u64>,
    all: RefCell<Vec<(u64, ModelListener)>>,
}

impl std::fmt::Debug for ModelListeners {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelListeners")
            .field("len", &self.all.borrow().len())
            .finish()
    }
}

impl ModelListeners {
    pub fn add(&self, listener: ModelListener) -> u64 {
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
    pub fn emit(&self, engine: &Engine, change: &ModelChange) {
        let all: Vec<ModelListener> = self.all.borrow().iter().map(|(_, l)| l.clone()).collect();
        for l in all {
            l(engine, change);
        }
    }
}

/// Rows of named roles, as natively, with what a view alone asks left out.
pub trait ItemModel {
    fn row_count(&self) -> usize;

    /// The roles a row has, in a stable order.
    fn role_names(&self) -> Vec<Atom>;

    /// `undefined` for a row or role the model does not have.
    fn data(&self, engine: &Engine, row: usize, role: &str) -> Value;

    /// False: the model is read-only, or refused the value.
    fn set_data(&self, engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        let _ = (engine, row, role, value);
        false
    }

    fn row_key(&self, row: usize) -> RowKey {
        row as RowKey
    }

    /// What `modelData` is in the row's delegate, for a model that has it.
    fn model_data(&self, engine: &Engine, row: usize) -> Option<Value> {
        let _ = (engine, row);
        None
    }

    /// The object the row is, for a model of objects.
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
}

/// The kinds of model the runtime's views show, told apart as they are: by
/// what the value has, not by its type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    None,
    Number,
    Chars,
    Array,
    /// A ListModel or another model of the runtime's: `$elements`.
    List,
    /// An ObjectModel: `$objects`.
    Objects,
    /// Anything with `count` and `get(i)`.
    Counted,
}

fn has(value: &JsValue, key: &str) -> bool {
    Reflect::has(value, &JsValue::from_str(key)).unwrap_or(false)
}

fn member(value: &JsValue, key: &str) -> JsValue {
    if !value.is_object() {
        return JsValue::UNDEFINED;
    }
    Reflect::get(value, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED)
}

fn kind_of(source: &JsValue) -> Kind {
    if source.as_f64().is_some() {
        return Kind::Number;
    }
    if source.as_string().is_some() {
        return Kind::Chars;
    }
    if Array::is_array(source) {
        return Kind::Array;
    }
    if !source.is_object() {
        return Kind::None;
    }
    let observed = member(source, "$observe").is_function();
    if observed && has(source, "$elements") {
        Kind::List
    } else if observed && has(source, "$objects") {
        Kind::Objects
    } else if member(source, "get").is_function() && has(source, "count") {
        Kind::Counted
    } else {
        Kind::None
    }
}

/// A runtime callback, given what a change says in up to three arguments.
type Heard = Closure<dyn FnMut(JsValue, JsValue, JsValue)>;

/// What a subscription holds on to: the closures the runtime calls, and
/// what undoes it.
struct Sub {
    _held: Vec<Heard>,
    undo: Vec<Function>,
}

struct JsModel {
    source: JsValue,
    kind: Kind,
    subs: RefCell<HashMap<u64, Sub>>,
    next: Cell<u64>,
}

impl JsModel {
    fn rows(&self) -> JsValue {
        match self.kind {
            Kind::List => member(&self.source, "$elements"),
            Kind::Objects => member(&self.source, "$objects"),
            _ => JsValue::UNDEFINED,
        }
    }

    /// A row's value: an element, an object, an array's item.
    fn row(&self, row: usize) -> JsValue {
        if row >= self.row_count() {
            return JsValue::UNDEFINED;
        }
        match self.kind {
            Kind::Array => Array::from(&self.source).get(row as u32),
            Kind::List | Kind::Objects => Array::from(&self.rows()).get(row as u32),
            Kind::Counted => member(&self.source, "get")
                .dyn_into_function()
                .and_then(|get| get.call1(&self.source, &JsValue::from(row as u32)).ok())
                .unwrap_or(JsValue::UNDEFINED),
            Kind::Chars => self
                .source
                .as_string()
                .and_then(|s| s.chars().nth(row))
                .map_or(JsValue::UNDEFINED, |c| JsValue::from_str(&c.to_string())),
            Kind::Number => JsValue::from(row as u32),
            Kind::None => JsValue::UNDEFINED,
        }
    }

    fn connect(&self, signal: &str, held: &mut Vec<Heard>, undo: &mut Vec<Function>, f: Heard) {
        let emitted = member(&self.source, signal);
        let (Some(connect), Some(disconnect)) = (
            member(&emitted, "connect").dyn_into_function(),
            member(&emitted, "disconnect").dyn_into_function(),
        ) else {
            return;
        };
        let handler: &JsValue = f.as_ref();
        if connect.call1(&emitted, handler).is_err() {
            return;
        }
        let handler = handler.clone();
        let stop = Closure::once_into_js(move || {
            let _ = disconnect.call1(&emitted, &handler);
        });
        undo.push(stop.into());
        held.push(f);
    }
}

trait IntoFunction {
    fn dyn_into_function(self) -> Option<Function>;
}

impl IntoFunction for JsValue {
    fn dyn_into_function(self) -> Option<Function> {
        self.is_function().then(|| Function::from(self))
    }
}

fn count_of(value: &JsValue) -> usize {
    value.as_f64().map_or(0, |n| n.max(0.0) as usize)
}

fn keys_of(value: &JsValue) -> Vec<Atom> {
    if !value.is_object() || Array::is_array(value) {
        return Vec::new();
    }
    Object::keys(&Object::from(value.clone()))
        .iter()
        .filter_map(|k| k.as_string())
        .map(|k| Atom::from(k.as_str()))
        .collect()
}

fn listened(listener: &ModelListener, change: ModelChange) {
    let _call = Call::enter();
    listener(&ENGINE, &change);
}

impl ItemModel for JsModel {
    fn row_count(&self) -> usize {
        match self.kind {
            Kind::None => 0,
            Kind::Number => self
                .source
                .as_f64()
                .map_or(0, |n| n.max(0.0).floor() as usize),
            Kind::Chars => self.source.as_string().map_or(0, |s| s.chars().count()),
            Kind::Array => Array::from(&self.source).length() as usize,
            // `count` is a property, so that a paint item that reads it is
            // painted again when rows come and go.
            Kind::List | Kind::Counted => match member(&self.source, "count").as_f64() {
                Some(n) => count_of(&JsValue::from(n)),
                None => Array::from(&self.rows()).length() as usize,
            },
            Kind::Objects => Array::from(&self.rows()).length() as usize,
        }
    }

    fn role_names(&self) -> Vec<Atom> {
        match self.kind {
            Kind::List => Array::from(&member(&self.source, "$roles"))
                .iter()
                .filter_map(|r| r.as_string())
                .map(|r| Atom::from(r.as_str()))
                .collect(),
            Kind::Array | Kind::Counted | Kind::Objects if self.row_count() > 0 => {
                keys_of(&self.row(0))
            }
            _ => Vec::new(),
        }
    }

    fn data(&self, _engine: &Engine, row: usize, role: &str) -> Value {
        let value = self.row(row);
        if role.is_empty() || (role == "modelData" && !matches!(self.kind, Kind::List)) {
            return Value(value);
        }
        Value(member(&value, role))
    }

    fn set_data(&self, _engine: &Engine, row: usize, role: &str, value: &Value) -> bool {
        if self.kind != Kind::List {
            return false;
        }
        let Some(set) = member(&self.source, "setProperty").dyn_into_function() else {
            return false;
        };
        let _call = Call::enter();
        let args = Array::of3(
            &JsValue::from(row as u32),
            &JsValue::from_str(role),
            &value.0,
        );
        set.apply(&self.source, &args).is_ok()
    }

    fn model_data(&self, _engine: &Engine, row: usize) -> Option<Value> {
        match self.kind {
            Kind::None | Kind::List => None,
            _ => Some(Value(self.row(row))),
        }
    }

    fn row_object(&self, row: usize) -> Option<ObjectId> {
        match self.kind {
            Kind::Objects => Value(self.row(row)).as_object(),
            _ => None,
        }
    }

    fn subscribe(&self, listener: ModelListener) -> u64 {
        if !matches!(self.kind, Kind::List | Kind::Objects) {
            return 0;
        }
        let mut held = Vec::new();
        let mut undo = Vec::new();
        let told = |change: fn(usize, usize, usize) -> ModelChange| {
            let listener = listener.clone();
            Closure::<dyn FnMut(JsValue, JsValue, JsValue)>::new(
                move |a: JsValue, b: JsValue, c: JsValue| {
                    let (a, b, c) = (count_of(&a), count_of(&b), count_of(&c));
                    listened(&listener, change(a, b, c));
                },
            )
        };
        let inserted = told(|first, count, _| ModelChange::RowsInserted { first, count });
        let removed = told(|first, count, _| ModelChange::RowsRemoved { first, count });
        let moved = told(|from, to, count| ModelChange::RowsMoved { from, to, count });
        let role = told(|_, _, _| ModelChange::RolesChanged);
        let observer = Object::new();
        for (name, f) in [
            ("inserted", &inserted),
            ("removed", &removed),
            ("moved", &moved),
            ("role", &role),
        ] {
            let _ = Reflect::set(&observer, &JsValue::from_str(name), f.as_ref());
        }
        let observe = member(&self.source, "$observe").dyn_into_function();
        if let Some(stop) = observe
            .and_then(|o| o.call1(&self.source, &observer).ok())
            .and_then(JsValue::dyn_into_function)
        {
            undo.push(stop);
        }
        held.extend([inserted, removed, moved, role]);
        // A row's roles changing is the model's `dataChanged` signal:
        // (topLeft, bottomRight, role numbers), numbers into `$roles`.
        let source = self.source.clone();
        let listener_data = listener.clone();
        let data = Closure::<dyn FnMut(JsValue, JsValue, JsValue)>::new(
            move |top: JsValue, bottom: JsValue, roles: JsValue| {
                let first = count_of(&member(&top, "row"));
                let last = count_of(&member(&bottom, "row")).max(first);
                let names = Array::from(&member(&source, "$roles"));
                let roles = if Array::is_array(&roles) {
                    Array::from(&roles)
                        .iter()
                        .filter_map(|i| i.as_f64())
                        .filter_map(|i| names.get(i as u32).as_string())
                        .map(|n| Atom::from(n.as_str()))
                        .collect()
                } else {
                    Vec::new()
                };
                listened(
                    &listener_data,
                    ModelChange::DataChanged {
                        first,
                        count: last - first + 1,
                        roles,
                    },
                );
            },
        );
        self.connect("dataChanged", &mut held, &mut undo, data);
        let listener_reset = listener.clone();
        let reset = Closure::<dyn FnMut(JsValue, JsValue, JsValue)>::new(
            move |_: JsValue, _: JsValue, _: JsValue| {
                listened(&listener_reset, ModelChange::ModelReset);
            },
        );
        self.connect("modelReset", &mut held, &mut undo, reset);
        let id = self.next.get() + 1;
        self.next.set(id);
        self.subs.borrow_mut().insert(id, Sub { _held: held, undo });
        id
    }

    fn unsubscribe(&self, id: u64) {
        let Some(sub) = self.subs.borrow_mut().remove(&id) else {
            return;
        };
        for stop in &sub.undo {
            let _ = stop.call0(&JsValue::NULL);
        }
    }
}

impl Drop for JsModel {
    fn drop(&mut self) {
        for (_, sub) in self.subs.get_mut().drain() {
            for stop in &sub.undo {
                let _ = stop.call0(&JsValue::NULL);
            }
        }
    }
}

impl Engine {
    /// The model a property's value is, as a view would show it: nothing
    /// for null, a count for a number, a string's characters, an array's
    /// items, a ListModel's (or another of the runtime's models') rows, an
    /// ObjectModel's objects, and the rows of anything with `count` and
    /// `get(i)`. A DelegateModel is its `model`.
    pub fn model_from_value(&self, v: &Value, _view: Option<ObjectId>) -> Rc<dyn ItemModel> {
        let mut source = v.0.clone();
        if source.is_object() && has(&source, "$delegates") {
            source = member(&source, "model");
        }
        Rc::new(JsModel {
            kind: kind_of(&source),
            source,
            subs: RefCell::default(),
            next: Cell::new(0),
        })
    }
}
