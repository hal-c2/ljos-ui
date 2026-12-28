//! A `list<T>` property declared in QML, as a script holds it.
//!
//! What a script reads from such a property is the property's list, not an
//! array of its own: `numbers.push(3)` and `numbers[0] = 1` change the
//! property and tell of the change, and a variable given the list reads
//! what the property holds later. That is the opposite of an array in a
//! `var` (script_arrays.rs), which is the script's own and tells nothing.
//!
//! The engine keeps a list as it keeps any value, so the script is given a
//! face: one JS object per property, made the first time a script reads
//! it, that asks the engine for the list before every read and gives it
//! the whole list back after every change.
//!
//! Stored in a `var` or sent with a signal, a list of objects stays the
//! property's list, own or native, as it does on Qt: what is held is the
//! property ([`JsRef::list`]), and a binding that reads the entries through
//! it does not follow them. A list of values is the entries it had. Given
//! to another list, either is.
//!
//! A list of a native type (`children`, `data`) is not given a face but a
//! [`JsValue::LiveList`]: a new list object on every read that asks the
//! engine for its length and entries when they are read, so that a loop
//! over `children[i]` costs one entry per step, not a copy of the list.

#[cfg(not(feature = "std"))]
crate::float::float_methods!();
use alloc::format;
#[cfg(feature = "js")]
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
#[cfg(feature = "js")]
use core::cell::{Cell, RefCell};

#[cfg(feature = "js")]
use crate::collections::FxHashMap;

#[cfg(feature = "js")]
use ljos_js::rquickjs;
#[cfg(feature = "js")]
use ljos_js::{HostError, HostFn, JsRef, JsValue, Scope};
#[cfg(feature = "js")]
use ljos_reactive::WriteKind;

use crate::atom::Atom;
use crate::engine::Engine;
#[cfg(feature = "js")]
use crate::error::EngineError;
use crate::ids::{ObjectId, PropIndex};
#[cfg(feature = "js")]
use crate::js::{JsState, obj_to_u64, u64_to_obj};
use crate::log::LogLevel;
use crate::meta::{MetaObject, PropertyAccess, PropertyFlags, PropertyInfo};
use crate::types::TypeTag;
use crate::value::Value;

#[cfg(feature = "js")]
/// The faces given out, by property and by the reference a script holds.
#[derive(Default)]
pub(crate) struct ListFaces {
    by_prop: RefCell<FxHashMap<(ObjectId, PropIndex), Face>>,
    /// [`JsRef::id`] of a face to its property. The table above holds the
    /// reference, so the id stays that face's.
    by_ref: RefCell<FxHashMap<u64, (ObjectId, PropIndex)>>,
    /// How many entries scripts have read of native lists.
    live_entries: Cell<u64>,
}

#[cfg(feature = "js")]
struct Face {
    face: JsRef,
    /// The list the face's array was last filled from. Held, not only
    /// compared, so that another list cannot come to be at its address.
    seen: Option<Value>,
}

#[cfg(feature = "js")]
impl ListFaces {
    pub(crate) fn forget(&self, objects: &[ObjectId]) {
        if self.by_prop.borrow().is_empty() {
            return;
        }
        self.by_prop
            .borrow_mut()
            .retain(|(o, _), _| !objects.contains(o));
        self.by_ref
            .borrow_mut()
            .retain(|_, (o, _)| !objects.contains(o));
    }

    fn of(&self, r: &JsRef) -> Option<(ObjectId, PropIndex)> {
        self.by_ref.borrow().get(&r.id()).copied()
    }
}

/// What an entry of a list declared in QML is made into.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Int,
    Real,
    String,
    Bool,
    Url,
    /// A type whose values are refused or taken as a property of it does.
    Typed,
    /// An object of the type, or `null` for anything else.
    Object,
    /// `list<var>`: the entry as it comes.
    Any,
}

fn entry_kind(elem: &Atom) -> (Entry, TypeTag) {
    let ty = TypeTag::parse(elem);
    let kind = match ty {
        TypeTag::Int => Entry::Int,
        TypeTag::Real => Entry::Real,
        TypeTag::String => Entry::String,
        TypeTag::Bool => Entry::Bool,
        TypeTag::Url => Entry::Url,
        TypeTag::Color
        | TypeTag::Point
        | TypeTag::Size
        | TypeTag::Rect
        | TypeTag::Font
        | TypeTag::Vector2d
        | TypeTag::Vector3d
        | TypeTag::Vector4d
        | TypeTag::Quaternion => Entry::Typed,
        TypeTag::Object(None) => Entry::Object,
        // A type of objects by QML's own rule for their names. What is
        // left (`matrix4x4`, an enum written `Text.WrapMode`) names values.
        TypeTag::Object(Some(ref name))
            if name.starts_with(char::is_uppercase) && !name.contains('.') =>
        {
            Entry::Object
        }
        _ => Entry::Any,
    };
    (kind, ty)
}

/// Where an entry comes from: Qt makes it of the list's type by one set
/// of rules for an array assigned whole and by another for a value a
/// script puts into the list (`push`, `list[0] = v`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// An entry of an array assigned to the property: JavaScript's own
    /// conversions, so `2.7` is `2` in a list of `int` and `null` is
    /// `"null"` in a list of `string`.
    Array,
    /// A value put into the list, or assigned as the whole of it: `2.7`
    /// is `3`, and what does not convert is the type's zero.
    Put,
}

/// An entry of a list of objects of the type `ty`: the object, or `null`
/// where it is anything else, with Qt's warning of an object of another
/// type. `put` is what was done to the list, in the warning's words.
fn object_entry(e: &Engine, ty: &TypeTag, put: &str, v: &Value) -> Value {
    let Value::Object(id) = as_object(e, v) else {
        return Value::Null;
    };
    let TypeTag::Object(Some(name)) = ty else {
        return Value::Object(id);
    };
    // One that is gone stays as well.
    if e.meta_of(id).is_none_or(|meta| meta.inherits_name(name)) {
        return Value::Object(id);
    }
    warn_of_class(e, put, id, &e.class_named(name));
    Value::Null
}

/// `v`, or the object it is where a script has another for it: a group
/// (`rect.border`).
fn as_object(e: &Engine, v: &Value) -> Value {
    e.typed(v.clone(), &TypeTag::Object(None))
}

/// Qt's warning of the object `id`, which was `put` in a list that holds
/// objects of the C++ class `class` and is none.
fn warn_of_class(e: &Engine, put: &str, id: ObjectId, class: &str) {
    let Some(meta) = e.meta_of(id) else {
        return;
    };
    let called = match e.untrack(|| e.read_by_name(id, "objectName")) {
        Value::String(called) if !called.is_empty() => format!(", name = \"{called}\""),
        _ => String::new(),
    };
    e.log(
        LogLevel::Warning,
        "qt.qml.list.incompatible",
        format!(
            "Cannot {put} {}(0x{:x}{called}) {} a QML list of {class}*",
            e.printed_class(&meta),
            e.printed_address(id),
            if put == "append" { "to" } else { "into" },
        ),
    );
}

impl PropertyInfo {
    /// Whether the native list this is lets no object of the type `meta` in.
    /// The type it holds is known by its module as well: another module's
    /// may be called the same (`Menu` of Qt.labs.platform and of Controls).
    fn refuses(&self, meta: &MetaObject) -> bool {
        self.list_field().is_some()
            && self.holds.as_ref().is_some_and(|name| {
                *name != "QtObject" && !meta.is_native_type(self.holds_in(), name)
            })
    }

    /// The class a warning gives the type this list holds.
    fn class_held(&self) -> String {
        let module = self.holds_in().map_or("", |m| m.as_str());
        let name = self.holds.as_ref().map_or("", |n| n.as_str());
        crate::js_common::qt_class_in(module, name)
    }
}

/// An entry as Qt makes it for a list of the type. Nothing is refused, as
/// a property of the type would refuse it.
fn entry(e: &Engine, kind: Entry, ty: &TypeTag, from: Origin, v: &Value) -> Value {
    match (kind, from) {
        (Entry::Any, _) => v.clone(),
        (Entry::Object, _) => object_entry(e, ty, "append", v),
        (Entry::Int, Origin::Array) => Value::Int(match v {
            Value::Int(i) => *i,
            v => crate::number::to_int32(v.to_number()),
        }),
        (Entry::Int, Origin::Put) => Value::Int(match v {
            Value::Int(i) => *i,
            Value::Enum(e) => e.value,
            Value::Bool(b) => i32::from(*b),
            // To the nearest, a half away from zero, then as JavaScript
            // makes any number 32 bits.
            Value::Real(r) if r.is_finite() => crate::number::to_int32(r.round()),
            // A whole number in decimal, or nothing.
            Value::String(s) => s.trim().parse().unwrap_or(0),
            _ => 0,
        }),
        (Entry::Real, Origin::Array) => Value::Real(v.to_number()),
        (Entry::Real, Origin::Put) => Value::Real(match v {
            Value::Int(i) => f64::from(*i),
            Value::Enum(e) => f64::from(e.value),
            Value::Real(r) => *r,
            Value::Bool(b) => f64::from(u8::from(*b)),
            Value::String(s) => s.trim().parse().unwrap_or(f64::NAN),
            Value::Null => 0.0,
            _ => f64::NAN,
        }),
        (Entry::String, Origin::Array) => match v {
            Value::String(_) => v.clone(),
            v => Value::String(e.to_js_string(v)),
        },
        (Entry::String, Origin::Put) => match v {
            Value::String(_) => v.clone(),
            Value::Url(s) => Value::String(s.clone()),
            Value::Int(_) | Value::Enum(_) | Value::Bool(_) => Value::String(v.to_js_string()),
            // A double the short way, a colour's name, a font's text.
            Value::Real(_) | Value::Color(_) | Value::Font(_) => TypeTag::String
                .coerce(v)
                .unwrap_or(Value::String(Atom::EMPTY)),
            _ => Value::String(Atom::EMPTY),
        },
        (Entry::Bool, _) => Value::Bool(v.to_boolean()),
        (Entry::Url, _) => match v {
            Value::Url(_) => v.clone(),
            Value::String(s) => Value::Url(s.clone()),
            _ => Value::Url(Atom::EMPTY),
        },
        // Qt 6.11: an object of the program makes an entry of an array that
        // is assigned, and one that is pushed or put is the empty value. A
        // script's object makes one either way.
        (Entry::Typed, Origin::Put) if matches!(v, Value::Object(_)) => ty.default_value(),
        (Entry::Typed, _) => ty
            .coerce(&e.typed(v.clone(), ty))
            .unwrap_or_else(|_| ty.default_value()),
    }
}

/// The entries one value assigned to the property is: a string is its
/// characters (their codes in a list of `int`), anything else one entry.
/// `None`: what the property's own type makes of it (nothing of
/// `undefined`, a list of an object).
fn entries_of_one(e: &Engine, kind: Entry, ty: &TypeTag, v: &Value) -> Option<Vec<Value>> {
    let var = matches!(ty, TypeTag::Var);
    if kind == Entry::Any && !var {
        return None;
    }
    if kind == Entry::Object {
        return match v {
            Value::Object(_) => Some(vec![object_entry(e, ty, "append", v)]),
            _ => None,
        };
    }
    match v {
        Value::Undefined | Value::List(_) => None,
        Value::String(s) if !matches!(kind, Entry::Url | Entry::Typed) => Some(
            s.encode_utf16()
                .map(|unit| match kind {
                    Entry::Int => Value::Int(i32::from(unit)),
                    Entry::Real => Value::Real(0.0),
                    Entry::Bool => Value::Bool(true),
                    _ => Value::String(Atom::from(String::from_utf16_lossy(&[unit]))),
                })
                .collect(),
        ),
        one => Some(vec![match (kind, one) {
            // A value a list of reals cannot take as a number is a zero,
            // as qml6 converts the one value assigned; what is pushed is
            // made a number as JavaScript makes it.
            (Entry::Real, v)
                if !matches!(
                    v,
                    Value::Int(_) | Value::Real(_) | Value::Enum(_) | Value::Bool(_)
                ) =>
            {
                Value::Real(0.0)
            }
            // Qt 6.11: nor does a list make its one entry of an object's
            // fields.
            (Entry::Typed, Value::Js(_) | Value::Map(_)) => ty.default_value(),
            _ => entry(e, kind, ty, Origin::Put, one),
        }]),
    }
}

/// The object and the property whose list `v` is, held as a `var` holds
/// one ([`Engine::held_list_value`]).
#[cfg(feature = "js")]
pub(crate) fn held_list(v: &Value) -> Option<(ObjectId, PropIndex)> {
    let Value::Js(h) = v else { return None };
    let (obj, prop) = h.0.as_list()?;
    Some((u64_to_obj(obj), PropIndex(prop)))
}

/// Without the JS engine no value holds a property's list.
#[cfg(not(feature = "js"))]
pub(crate) fn held_list(_v: &Value) -> Option<(ObjectId, PropIndex)> {
    None
}

impl Engine {
    /// The property a `list<T>` declared in QML is, behind any alias of
    /// it; `None` for anything else.
    pub(crate) fn script_list(
        &self,
        obj: ObjectId,
        prop: PropIndex,
    ) -> Option<(ObjectId, PropIndex)> {
        let (obj, prop) = self.redirect(obj, prop);
        self.list_entries(obj, prop).map(|_| (obj, prop))
    }

    /// Whether a `.ljos` file declares the list property `prop` (the
    /// property itself) of `obj`.
    fn declared_in_ljos(&self, obj: ObjectId, prop: PropIndex) -> bool {
        self.inner
            .store
            .borrow()
            .objects
            .get(obj)
            .and_then(|h| h.meta.property(prop))
            .is_some_and(|p| p.flags.contains(PropertyFlags::LJOS_LIST))
    }

    /// What the entries of such a list are made into. The type itself
    /// says so but for one name: that of an enum its object's type has,
    /// whose keys are numbers.
    fn list_kind(&self, obj: ObjectId, elem: &Atom) -> (Entry, TypeTag) {
        let (kind, ty) = entry_kind(elem);
        let of_enum = kind == Entry::Object
            && self
                .inner
                .store
                .borrow()
                .objects
                .get(obj)
                .is_some_and(|h| h.meta.enumeration(elem).is_some());
        (if of_enum { Entry::Any } else { kind }, ty)
    }

    /// The entry type of the `list<T>` declared in QML that `prop` (the
    /// property itself) is.
    fn list_entries(&self, obj: ObjectId, prop: PropIndex) -> Option<Atom> {
        let store = self.inner.store.borrow();
        let p = store.objects.get(obj)?.meta.property(prop)?;
        match (&p.ty, &p.access) {
            (TypeTag::List(Some(elem)), PropertyAccess::Dynamic { .. }) => Some(elem.clone()),
            _ => None,
        }
    }

    /// Whether the property `prop` of `obj` is a list a native type keeps
    /// and a file may give another.
    fn takes_native_list(&self, obj: ObjectId, prop: PropIndex) -> bool {
        let store = self.inner.store.borrow();
        store
            .objects
            .get(obj)
            .and_then(|h| h.meta.property(prop))
            .is_some_and(|p| p.list_field().is_some() && !p.is_fixed())
    }

    /// What is on its way into the property `prop` of `obj` (the property
    /// itself), when that is a `list<T>` declared in QML: each entry is
    /// made of the list's type, a single value is a list of it, and a
    /// list of the entries the property holds already is the list it
    /// holds, so that it is no change. A `list<var>` is a new list every
    /// time, as an array in a `var` is.
    pub(crate) fn for_list(&self, obj: ObjectId, prop: PropIndex, v: Value) -> Value {
        let Some(elem) = self.list_entries(obj, prop) else {
            return match v {
                Value::List(_) | Value::Object(_) | Value::Js(_) => {
                    self.for_native_list(obj, prop, v)
                }
                v => v,
            };
        };
        let (kind, ty) = self.list_kind(obj, &elem);
        let v = if kind == Entry::Object {
            self.typed(v, &TypeTag::Object(None))
        } else {
            v
        };
        // Not a read: this runs inside the property's own binding too.
        let now = &self.peek(obj, prop);
        if let (Value::List(a), Value::List(b)) = (&v, now)
            && Arc::ptr_eq(a, b)
        {
            return v;
        }
        let made: Vec<Value> = match &v {
            Value::List(items) => items
                .iter()
                .map(|i| entry(self, kind, &ty, Origin::Array, i))
                .collect(),
            // Qt 6.11: a value that is no object, given as the whole list,
            // is a list of `null`. A list a `.ljos` file declares refuses it,
            // but for `null`, which a `.qml` file may give it and which
            // empties it.
            Value::Undefined | Value::Object(_) | Value::Js(_) if kind == Entry::Object => {
                match entries_of_one(self, kind, &ty, &v) {
                    Some(made) => made,
                    None => return v,
                }
            }
            _ if kind == Entry::Object && !self.declared_in_ljos(obj, prop) => vec![Value::Null],
            one => match entries_of_one(self, kind, &ty, one) {
                Some(made) => made,
                None => return v,
            },
        };
        if !matches!(ty, TypeTag::Var)
            && let Value::List(held) = now
            && held.len() == made.len()
            && held.iter().zip(&made).all(|(a, b)| a.change_equals(b))
        {
            return now.clone();
        }
        Value::list(made)
    }

    /// [`Engine::for_list`] for the list a native type keeps: only objects
    /// of the type it says it holds
    /// ([`PropertyInfo::holds`](crate::PropertyInfo::holds)) stay in it.
    /// Another one is warned about, as Qt does, and it, a `null` and what is
    /// no object are a `null` in a list that has them
    /// ([`PropertyFlags::NULLS`]) and nowhere in any other.
    fn for_native_list(&self, obj: ObjectId, prop: PropIndex, v: Value) -> Value {
        let scripted = |v: &Value| matches!(v, Value::Js(_));
        let v = match &v {
            Value::List(items)
                if items.iter().any(scripted) && self.takes_native_list(obj, prop) =>
            {
                Value::list(items.iter().map(|i| as_object(self, i)).collect())
            }
            Value::Js(_) if self.takes_native_list(obj, prop) => as_object(self, &v),
            _ => v,
        };
        // No object, which the property's own type has its word about.
        if scripted(&v) {
            return v;
        }
        let (refused, class, nulls) = {
            let store = self.inner.store.borrow();
            let Some(p) = store.objects.get(obj).and_then(|h| h.meta.property(prop)) else {
                return v;
            };
            if p.list_field().is_none() || p.is_fixed() {
                return v;
            }
            let nulls = p.flags.contains(PropertyFlags::NULLS);
            let any = p.flags.contains(PropertyFlags::TAKES_ANY);
            let refuses =
                |o: ObjectId| !any && store.objects.get(o).is_some_and(|h| p.refuses(&h.meta));
            let fits = |v: &Value| match v {
                Value::Object(o) => !refuses(*o),
                Value::Null => nulls,
                _ => false,
            };
            // Nearly every list: it goes in as it is.
            if match &v {
                Value::List(items) => items.iter().all(fits),
                one => fits(one),
            } {
                return v;
            }
            let given = match &v {
                Value::List(items) => items.as_slice(),
                one => core::slice::from_ref(one),
            };
            let objects = given.iter().filter_map(Value::as_object);
            let refused: Vec<ObjectId> = objects.filter(|o| refuses(*o)).collect();
            (refused, p.class_held(), nulls)
        };
        for o in &refused {
            warn_of_class(self, "append", *o, &class);
        }
        let given = match &v {
            Value::List(items) => items.as_slice(),
            one => core::slice::from_ref(one),
        };
        Value::list(
            given
                .iter()
                .map(|i| match i {
                    Value::Object(o) if !refused.contains(o) => Value::Object(*o),
                    _ => Value::Null,
                })
                .filter(|i| nulls || matches!(i, Value::Object(_)))
                .collect(),
        )
    }

    /// What the list property `prop` of `obj` (the property itself) has in
    /// it once `item` is `put` there ("append", "insert"): the object, a
    /// `null`, or `None` when it takes neither. An object of another type
    /// than the list holds is warned about. A list declared in QML takes
    /// what it is given here: [`Engine::for_list`] makes its entries.
    pub(crate) fn list_entry_of(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        put: &str,
        item: Option<ObjectId>,
    ) -> Option<Value> {
        let (class, nulls) = {
            let store = self.inner.store.borrow();
            let p = store.objects.get(obj)?.meta.property(prop)?;
            if let Some(o) = item
                && !store.objects.get(o).is_some_and(|h| p.refuses(&h.meta))
            {
                return Some(Value::Object(o));
            }
            (
                p.class_held(),
                p.list_field().is_none() || p.flags.contains(PropertyFlags::NULLS),
            )
        };
        if let Some(o) = item {
            warn_of_class(self, put, o, &class);
        }
        nulls.then_some(Value::Null)
    }

    #[cfg(feature = "js")]
    /// The property whose list `r` is: held itself, or by its face.
    pub(crate) fn face_of(&self, r: &JsRef) -> Option<(ObjectId, PropIndex)> {
        if let Some((obj, prop)) = r.as_list() {
            return Some((u64_to_obj(obj), PropIndex(prop)));
        }
        if r.is_array() {
            return None;
        }
        self.inner.js.borrow().as_ref()?.lists.of(r)
    }

    #[cfg(feature = "js")]
    /// Whether `r` is the list of a property.
    pub(crate) fn is_face(&self, r: &JsRef) -> bool {
        self.face_of(r).is_some()
    }

    #[cfg(feature = "js")]
    /// The face `r` as a `var` holds it when its list is one of objects:
    /// the property's list, a new value each time, so that being given it
    /// again is a change. `None` for a list of values, and for no face.
    pub(crate) fn held_face(&self, r: &JsRef) -> Option<Value> {
        let (obj, prop) = self.face_of(r)?;
        self.held_list_value(obj, prop)
    }

    #[cfg(feature = "js")]
    /// The list the property `prop` of `obj` holds as a `var` holds it,
    /// when it is a list of objects, own or native.
    pub(crate) fn held_list_value(&self, obj: ObjectId, prop: PropIndex) -> Option<Value> {
        let (obj, prop) = self.redirect(obj, prop);
        let of_objects = match self.list_entries(obj, prop) {
            Some(elem) => self.list_kind(obj, &elem).0 == Entry::Object,
            None => self.is_native_list(obj, prop),
        };
        of_objects.then(|| Value::Js(crate::value::JsHandle(JsRef::list(obj_to_u64(obj), prop.0))))
    }

    #[cfg(feature = "js")]
    /// How many entries the property's list a `var` holds has now. `None`
    /// when `r` is no such list.
    pub(crate) fn held_len(&self, r: &JsRef) -> Option<usize> {
        let (obj, prop) = r.as_list()?;
        Some(self.live_list_with(obj, prop, <[Value]>::len).unwrap_or(0))
    }

    #[cfg(feature = "js")]
    /// The entry at `index` of the property's list a `var` holds,
    /// `undefined` past its end. `None` when `r` is no such list, and for
    /// an object that is gone, which a script decides on.
    pub(crate) fn held_entry(&self, r: &JsRef, index: usize) -> Option<Value> {
        let (obj, prop) = r.as_list()?;
        let entry = self.live_list_with(obj, prop, |items| items.get(index).cloned());
        match entry.flatten() {
            Some(Value::Object(o)) if !self.is_alive(o) => None,
            Some(v) => Some(v),
            None => Some(Value::Undefined),
        }
    }

    #[cfg(feature = "js")]
    /// What a `var` is given of the list the property `prop` of `obj` holds,
    /// as [`Engine::for_slot`] has it of a script's: that list when it is one
    /// of objects, and else a copy that knows its entries' type
    /// ([`Engine::face_copy`]). `None` for a list QML does not declare.
    pub(crate) fn kept_list_value(&self, obj: ObjectId, prop: PropIndex) -> Option<Value> {
        if let Some(held) = self.held_list_value(obj, prop) {
            return Some(held);
        }
        let (obj, prop) = self.redirect(obj, prop);
        let elem = self.list_entries(obj, prop)?;
        // Read again: the run has its numbers as doubles.
        let items = self.live_list(obj_to_u64(obj), prop.0)?;
        Some(self.typed_copy(obj, &elem, &items))
    }

    #[cfg(feature = "js")]
    /// [`Engine::kept_list_value`] for the entries the property had when a
    /// run read them or a signal took them along. They are made the list's
    /// type again, as a run has its numbers as doubles. `None` as well for
    /// a list of objects, which is held itself.
    pub(crate) fn sent_list_value(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        items: &[Value],
    ) -> Option<Value> {
        let (obj, prop) = self.redirect(obj, prop);
        let elem = self.list_entries(obj, prop)?;
        let (kind, ty) = self.list_kind(obj, &elem);
        if kind == Entry::Object {
            return None;
        }
        let items: Vec<Value> = (items.iter())
            .map(|i| entry(self, kind, &ty, Origin::Array, i))
            .collect();
        Some(self.typed_copy(obj, &elem, &items))
    }

    #[cfg(feature = "js")]
    /// What a script is given for `v` by what calls it, compiled code or a
    /// signal: a list of values either read from a property is a copy of
    /// that `list<>`, and no array.
    pub(crate) fn arg_to_js(&self, v: &Value) -> JsValue {
        match (self.inner.aot.lists_noted()).and_then(|l| l.handed_to_script(self, v)) {
            Some(copy) => self.to_js(&copy),
            None => self.to_js(v),
        }
    }

    #[cfg(not(feature = "js"))]
    /// A value holds no property's list without the JS engine: a `var` has
    /// the entries.
    pub(crate) fn held_list_value(&self, _obj: ObjectId, _prop: PropIndex) -> Option<Value> {
        None
    }

    #[cfg(not(feature = "js"))]
    /// See [`Engine::held_list_value`].
    pub(crate) fn kept_list_value(&self, _obj: ObjectId, _prop: PropIndex) -> Option<Value> {
        None
    }

    #[cfg(not(feature = "js"))]
    /// See [`Engine::held_list_value`].
    pub(crate) fn sent_list_value(
        &self,
        _obj: ObjectId,
        _prop: PropIndex,
        _items: &[Value],
    ) -> Option<Value> {
        None
    }

    #[cfg(feature = "js")]
    /// The list a face stands for, as it is now; `None` when `r` is not a
    /// face.
    pub(crate) fn face_list(&self, r: &JsRef) -> Option<Value> {
        let (obj, prop) = self.face_of(r)?;
        Some(match self.untrack(|| self.try_read(obj, prop)) {
            Ok(v @ Value::List(_)) => v,
            _ => Value::List(Arc::default()),
        })
    }

    #[cfg(feature = "js")]
    /// What a `var` is given of the list of values a face stands for: a
    /// copy, an array of the script's own, that makes what is put into it
    /// with `push`, `unshift`, `splice` or `fill` an entry of the list's
    /// type, as qml6's copy of a typed list does. `None` when `r` is no
    /// face.
    pub(crate) fn face_copy(&self, r: &JsRef, items: &[Value]) -> Option<Value> {
        let (obj, prop) = self.face_of(r)?;
        let elem = self.list_entries(obj, prop)?;
        Some(self.typed_copy(obj, &elem, items))
    }

    #[cfg(feature = "js")]
    /// A script's array of `items`, which came out of the `list<elem>` that
    /// is a property of `obj`.
    fn typed_copy(&self, obj: ObjectId, elem: &Atom, items: &[Value]) -> Value {
        let items = items.iter().map(|i| self.to_js(i)).collect();
        Value::Js(crate::value::JsHandle(match self.list_kind(obj, elem).0 {
            Entry::Object => JsRef::array(items),
            // Any value is an entry of it as it comes.
            Entry::Any => JsRef::array_of_kind(items, "var"),
            _ => JsRef::array_of_kind(items, elem),
        }))
    }

    #[cfg(feature = "js")]
    /// The face of the list property `prop` of `obj` (the property itself,
    /// see [`Engine::script_list`]), made the first time.
    pub(crate) fn list_face(
        &self,
        scope: &Scope<'_>,
        js: &JsState,
        obj: ObjectId,
        prop: PropIndex,
    ) -> rquickjs::Result<JsValue> {
        if let Some(f) = js.lists.by_prop.borrow().get(&(obj, prop)) {
            return Ok(JsValue::Handle(f.face.clone()));
        }
        let make: rquickjs::Function = scope.globals().get("__ljos_list")?;
        let wrapper = scope.wrapper(obj_to_u64(obj))?;
        let objects = self
            .list_entries(obj, prop)
            .is_some_and(|elem| self.list_kind(obj, &elem).0 == Entry::Object);
        let v: rquickjs::Value = make.call((wrapper, prop.0, objects))?;
        let face = scope.keep(v);
        js.lists.by_ref.borrow_mut().insert(face.id(), (obj, prop));
        js.lists.by_prop.borrow_mut().insert(
            (obj, prop),
            Face {
                face: face.clone(),
                seen: None,
            },
        );
        Ok(JsValue::Handle(face))
    }

    #[cfg(feature = "js")]
    /// What a script is given of the property `prop` of `obj` when that
    /// is a list of a native type: a list of the property the read ends
    /// at, past any alias. `None` for any other property.
    pub(crate) fn native_list(&self, obj: ObjectId, prop: PropIndex) -> Option<JsValue> {
        let (obj, prop) = self.redirect(obj, prop);
        self.is_native_list(obj, prop).then(|| JsValue::LiveList {
            obj: obj_to_u64(obj),
            prop: prop.0,
        })
    }

    #[cfg(feature = "js")]
    /// Whether `prop` (the property itself) is a list of a native type.
    fn is_native_list(&self, obj: ObjectId, prop: PropIndex) -> bool {
        let store = self.inner.store.borrow();
        store
            .objects
            .get(obj)
            .and_then(|h| h.meta.property(prop))
            .is_some_and(|p| p.list_field().is_some())
    }

    #[cfg(feature = "js")]
    /// What the list a [`JsValue::LiveList`] reads holds now. A binding
    /// follows the property it was read from, not this: a list held in a
    /// `var` is not followed.
    pub(crate) fn live_list(&self, obj: u64, prop: u32) -> Option<Arc<Vec<Value>>> {
        match self.untrack(|| self.try_read(u64_to_obj(obj), PropIndex(prop))) {
            Ok(Value::List(items)) => Some(items),
            _ => None,
        }
    }

    #[cfg(feature = "js")]
    /// What `f` makes of that list, read as [`live_list`](Self::live_list)
    /// reads it. A list held in a node is looked at where it is: a script
    /// that walks `children[i]` reads one entry, and the length, many times.
    pub(crate) fn live_list_with<R>(
        &self,
        obj: u64,
        prop: u32,
        f: impl FnOnce(&[Value]) -> R,
    ) -> Option<R> {
        let (id, p) = (u64_to_obj(obj), PropIndex(prop));
        let node = {
            let mut store = self.inner.store.borrow_mut();
            let h = store.objects.get_mut(id)?;
            let meta = h.meta.property(p)?;
            if meta.is_alias() || h.makes_on_read(p) {
                None
            } else if let Some(n) = h.node(p) {
                Some(n)
            } else if let Some(items) = crate::list::held_entries(h, p) {
                return Some(f(items));
            } else {
                None
            }
        };
        match node {
            Some(n) => self
                .untrack(|| {
                    self.inner.graph.try_get_with(n, |v| match v {
                        Value::List(items) => Some(f(items)),
                        _ => None,
                    })
                })
                .flatten(),
            None => self.live_list(obj, prop).map(|items| f(&items)),
        }
    }

    #[cfg(feature = "js")]
    /// Entry `index` of that list, as a script is given it.
    pub(crate) fn live_list_entry(&self, obj: u64, prop: u32, index: u32) -> Option<JsValue> {
        let v = self.live_list_with(obj, prop, |items| items.get(index as usize).cloned())??;
        if let Some(js) = self.inner.js.borrow().as_ref() {
            js.lists.live_entries.set(js.lists.live_entries.get() + 1);
        }
        Some(self.to_js(&v))
    }

    /// How many entries scripts have read of native lists of objects: one
    /// per entry read, however long the list.
    #[doc(hidden)]
    #[cfg(feature = "js")]
    pub fn native_list_entries(&self) -> u64 {
        self.inner
            .js
            .borrow()
            .as_ref()
            .map_or(0, |js| js.lists.live_entries.get())
    }

    /// No script reads anything without the JS engine.
    #[doc(hidden)]
    #[cfg(not(feature = "js"))]
    pub fn native_list_entries(&self) -> u64 {
        0
    }

    #[cfg(feature = "js")]
    /// Gives the list back to the property after a script changed it. A
    /// binding on the property stays, as it does on Qt: the list is the
    /// binding's again when what it reads changes.
    fn store_list(&self, obj: ObjectId, prop: PropIndex, v: Value) -> Result<(), EngineError> {
        let bound = self
            .node_if_any(obj, prop)
            .is_some_and(|n| self.inner.graph.is_bound(n));
        let how = if bound {
            WriteKind::Animation
        } else {
            WriteKind::Imperative
        };
        self.write(obj, prop, v, how)
    }

    #[cfg(feature = "js")]
    pub(crate) fn install_list_globals(&self, js: &JsState) -> Result<(), EngineError> {
        let target = |args: &[JsValue]| match args {
            [JsValue::Object(o), JsValue::Number(p), ..] => {
                Some((u64_to_obj(*o), PropIndex(*p as u32)))
            }
            _ => None,
        };
        let weak = Rc::downgrade(&self.inner);
        // What the property holds, when that is not what the face was
        // last filled from; `undefined` when it is.
        let w = weak.clone();
        let sync: HostFn = Rc::new(move |_scope, args| {
            let (Some(inner), Some((obj, prop))) = (w.upgrade(), target(args)) else {
                return Ok(JsValue::Undefined);
            };
            let engine = Engine::from_inner(inner);
            // The read of the property is what a binding follows, not this
            // one: a list held in a `var` is not followed.
            let Ok(now @ Value::List(_)) = engine.untrack(|| engine.try_read(obj, prop)) else {
                // The object is gone, and a list of objects with it. A face
                // of a list of values keeps what it had.
                return Ok(match args.get(2) {
                    Some(JsValue::Bool(true)) => JsValue::Array(Vec::new()),
                    _ => JsValue::Undefined,
                });
            };
            let Some(js) = engine.inner.js.borrow().clone() else {
                return Ok(JsValue::Undefined);
            };
            let mut faces = js.lists.by_prop.borrow_mut();
            let Some(face) = faces.get_mut(&(obj, prop)) else {
                return Ok(JsValue::Undefined);
            };
            if let (Some(Value::List(a)), Value::List(b)) = (&face.seen, &now)
                && Arc::ptr_eq(a, b)
            {
                return Ok(JsValue::Undefined);
            }
            face.seen = Some(now.clone());
            drop(faces);
            Ok(engine.to_js(&now))
        });
        // The face's array after a change: the property is given it, and
        // the face what the property made of it.
        let w = weak;
        let store: HostFn = Rc::new(move |scope, args| {
            let (Some(inner), Some((obj, prop))) = (w.upgrade(), target(args)) else {
                return Ok(JsValue::Undefined);
            };
            let engine = Engine::from_inner(inner);
            let Some(elem) = engine.list_entries(obj, prop) else {
                return Ok(JsValue::Undefined);
            };
            let (kind, of) = engine.list_kind(obj, &elem);
            let ty = TypeTag::List(Some(elem));
            let put = match args.get(5) {
                Some(JsValue::String(put)) => put.as_str(),
                _ => "insert",
            };
            let given = args.get(2).cloned().unwrap_or(JsValue::Array(Vec::new()));
            // What the script put in is made of the list's type here, by
            // the rules for that; what was in the list is of it already.
            let holes: Vec<usize> = match args.get(3) {
                Some(JsValue::Array(at)) => at
                    .iter()
                    .filter_map(|i| i.as_number().map(|n| n as usize))
                    .collect(),
                _ => Vec::new(),
            };
            let v = match engine.js_to_value(scope, given, &ty) {
                Value::List(items) => Value::list(
                    items
                        .iter()
                        .enumerate()
                        .map(|(n, i)| {
                            if !matches!(of, TypeTag::Var) && holes.binary_search(&n).is_ok() {
                                of.default_value()
                            } else if kind == Entry::Object {
                                object_entry(&engine, &of, put, i)
                            } else {
                                entry(&engine, kind, &of, Origin::Put, i)
                            }
                        })
                        .collect(),
                ),
                other => other,
            };
            let done = engine.store_list(obj, prop, v);
            let now = engine.untrack(|| engine.try_read(obj, prop)).ok();
            let js = engine.inner.js.borrow().clone();
            if let Some(js) = js
                && let Some(face) = js.lists.by_prop.borrow_mut().get_mut(&(obj, prop))
            {
                // A refused change is undone: the face is filled again from
                // the property when next read.
                face.seen = if done.is_ok() { now.clone() } else { None };
            }
            done.map_err(|e| match e {
                // As Qt's engine throws it (Qt 6.11.2).
                EngineError::ReadOnly(_) if matches!(args.get(4), Some(JsValue::Bool(true))) => {
                    HostError::type_error("Cannot insert into a readonly container")
                }
                EngineError::ReadOnly(_) => HostError::type_error("Type error"),
                e => HostError::msg(e.to_string()),
            })?;
            Ok(now.map_or(JsValue::Undefined, |v| engine.to_js(&v)))
        });
        // What `push` and its like put into a copy of a typed list
        // (`Engine::face_copy`): entries of the list's type.
        let w = Rc::downgrade(&self.inner);
        let convert: HostFn = Rc::new(move |scope, args| {
            let (Some(inner), [JsValue::String(elem), given, rest @ ..]) = (w.upgrade(), args)
            else {
                return Ok(JsValue::Undefined);
            };
            let engine = Engine::from_inner(inner);
            let elem = Atom::intern(elem);
            let (kind, of) = entry_kind(&elem);
            // Asked for the type's zero, which fills what was never written.
            if matches!(rest, [JsValue::Bool(true), ..]) {
                return Ok(engine.to_js(&of.default_value()));
            }
            let ty = TypeTag::List(Some(elem));
            Ok(match engine.js_to_value(scope, given.clone(), &ty) {
                Value::List(items) => JsValue::Array(
                    items
                        .iter()
                        .map(|i| engine.to_js(&entry(&engine, kind, &of, Origin::Put, i)))
                        .collect(),
                ),
                _ => JsValue::Array(Vec::new()),
            })
        });
        // Whether a script may put what it is given into a list of
        // objects: an object of any type, or `null`. The name of a type,
        // which may hold the object it attaches, is neither.
        let takes: HostFn =
            Rc::new(|scope, args| Ok(JsValue::Bool(args.iter().all(|a| scope.is_entry(a)))));
        js.host
            .set_global_function("__ljos_listTakes", takes)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_listConvert", convert)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_listSync", sync)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_listStore", store)
            .map_err(EngineError::js)?;
        js.host
            .eval_script("lists", LISTS)
            .map_err(EngineError::js)?;
        Ok(())
    }
}

#[cfg(feature = "js")]
/// The face itself. Its array is filled from the property before anything
/// is read from it, and a function of `Array.prototype` runs on that array
/// rather than through the face, so that `push` is one change and `join`
/// asks the engine once.
pub(crate) const LISTS: &str = r##"
(function () {
  "use strict";
  const g = globalThis;
  const sync = g.__ljos_listSync, store = g.__ljos_listStore, takes = g.__ljos_listTakes;
  const proto = Array.prototype;
  const changing = new Set([
    "push", "pop", "shift", "unshift", "splice", "sort", "reverse", "fill", "copyWithin",
  ]);
  const isIndex = (key) => typeof key === "string" && /^(0|[1-9]\d*)$/.test(key);
  // A copy of a typed list in a var: an array whose every entry is one of
  // the list's type, as one put into the list would be. It has no holes:
  // an index past the end, a longer length or a delete make the type's zero.
  const convert = g.__ljos_listConvert;
  const zeros = new Map();
  const zero = (elem) => {
    if (!zeros.has(elem)) zeros.set(elem, convert(elem, [], true));
    return zeros.get(elem);
  };
  g.__ljos_arrayMade = function (t, elem) {
    // Nothing is converted for a list<var>: the array itself will do.
    if (elem === "var") return t;
    const of = (items) => convert(elem, items);
    const fillHoles = () => {
      for (let i = 0; i < t.length; i++) if (!(i in t)) t[i] = zero(elem);
    };
    const methods = new Map();
    let face;
    const method = (name, f) => {
      let m = methods.get(name);
      if (m === undefined) {
        // Run on the array itself, so that what is moved is not made again.
        m = name === "push" || name === "unshift"
          ? function (...items) { return f.apply(t, of(items)); }
          : name === "splice"
          ? function (start, count, ...items) {
              const out = arguments.length < 3 ? f.apply(t, arguments) : f.call(t, start, count, ...of(items));
              fillHoles();
              return out;
            }
          : name === "fill"
          ? function (value, ...range) { f.call(t, of([value])[0], ...range); fillHoles(); return face; }
          : function (...args) {
              const out = f.apply(t, args);
              if (changing.has(name)) fillHoles();
              return out === t ? face : out;
            };
        methods.set(name, m);
      }
      return m;
    };
    face = new Proxy(t, {
      get(_, key) {
        const v = t[key];
        return typeof v === "function" && typeof key === "string" && key !== "constructor"
          && proto[key] === v ? method(key, v) : v;
      },
      set(_, key, value) {
        if (isIndex(key)) t[key] = of([value])[0];
        else t[key] = value;
        if (key === "length" || isIndex(key)) fillHoles();
        return true;
      },
      deleteProperty(_, key) {
        if (isIndex(key) && key in t) t[key] = zero(elem);
        else delete t[key];
        return true;
      },
    });
    return face;
  };
  // Qt 6.11: a list of objects takes objects and null. A function of the
  // list that is given anything else throws before it changes the list.
  const refuse = (value, at) => {
    throw new TypeError(value === undefined
      ? "Value is undefined and could not be converted to an object"
      : `Cannot assign to read-only property "${at}"`);
  };
  const check = (name, t, args) => {
    if (name === "fill") {
      if (takes(args[0])) return;
      const at = proto.fill.call(t.map(() => false), true, args[1], args[2]).indexOf(true);
      if (at >= 0) refuse(args[0], at);
    } else if (name === "push" || name === "unshift" || name === "splice") {
      if (!takes(...(name === "splice" ? args.slice(2) : args))) throw new TypeError("Type error");
    }
  };
  g.__ljos_list = function (object, prop, objects) {
    const t = [];
    const fill = (now) => {
      if (now === undefined) return;
      t.length = 0;
      for (let i = 0; i < now.length; i++) t[i] = now[i];
    };
    const read = () => fill(sync(object, prop, objects));
    // An entry never written is told apart from an `undefined` put there:
    // a list of reals makes the one 0 and the other NaN.
    const holes = () => {
      const at = [];
      for (let i = 0; i < t.length; i++) if (!(i in t)) at.push(i);
      return at;
    };
    const write = (at, put) => fill(store(object, prop, t, holes(), at, put));
    const methods = new Map();
    const method = (name, f) => {
      let m = methods.get(name);
      if (m === undefined) {
        m = name === "push"
          ? function (...args) {
              read();
              if (objects) check(name, t, args);
              let out = t.length;
              for (const arg of args) {
                out = f.call(t, arg);
                write(false, "append");
              }
              return out;
            }
          : changing.has(name)
          ? function (...args) {
              read();
              if (objects) check(name, t, args);
              let out;
              try { out = f.apply(t, args); }
              finally { write(false, name === "unshift" || name === "splice" ? name : "insert"); }
              return out;
            }
          : function (...args) { read(); return f.apply(t, args); };
        methods.set(name, m);
      }
      return m;
    };
    return new Proxy(t, {
      get(_, key) {
        if (objects && key === Symbol.toStringTag) return "QML List";
        read();
        const v = t[key];
        return typeof v === "function" && typeof key === "string" && key !== "constructor"
          && proto[key] === v ? method(key, v) : v;
      },
      set(_, key, value) {
        read();
        if (objects && isIndex(key) && !takes(value)) {
          // The entry stays as it is, and the list is as long as one
          // before it asks for.
          if (Number(key) > t.length) { t.length = Number(key); write(true); }
          if (value === undefined) refuse(value, key);
          return true;
        }
        t[key] = value;
        if (key === "length" || isIndex(key)) write(isIndex(key));
        return true;
      },
      has(_, key) { read(); return key in t; },
      // An entry taken away is the type's zero: a list has no holes. One
      // of a list of objects stays.
      deleteProperty(_, key) {
        read();
        if (!objects && isIndex(key) && key in t) { t[key] = undefined; write(); }
        return true;
      },
      ownKeys() { read(); return Reflect.ownKeys(t); },
      getOwnPropertyDescriptor(_, key) { read(); return Reflect.getOwnPropertyDescriptor(t, key); },
      defineProperty() { return false; },
    });
  };
})();
"##;
