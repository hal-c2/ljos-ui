//! Arrays as a script holds them.
//!
//! A `var` property declared in QML holds the script's own array: reading
//! it twice gives one array, `push` changes it in place, and nothing is
//! told of such a change because the property still holds the same array.
//! So an array in such a property is a [`Value::Js`] whose reference says
//! it is an array ([`ljos_js::JsRef::is_array`]), never a [`Value::List`].
//!
//! Everything native keeps lists: a property of a Rust type, an argument
//! of a native method or signal, a typed property. [`Engine::for_slot`] is
//! the one place that decides, on the way into a property, and
//! [`Engine::plain`] is what Rust code calls on a value it read from a
//! `var` property or got back from a QML function.
//!
//! An array made on the Rust side (a literal in tier 0, a list assigned
//! from native code) is not built in the JS heap until a script asks for
//! it, so a UI that never runs JS still never starts the JS host.

#[cfg(feature = "js")]
use crate::collections::HashSet;
#[cfg(feature = "js")]
use alloc::sync::Arc;

#[cfg(feature = "js")]
use ljos_js::{JsRef, JsValue};

use crate::atom::Atom;
use crate::engine::Engine;
use crate::ids::{ObjectId, PropIndex, SignalIndex};
#[cfg(feature = "js")]
use crate::js::u64_to_obj;
use crate::meta::PropertyAccess;
use crate::types::TypeTag;
#[cfg(feature = "js")]
use crate::value::JsHandle;
#[cfg(feature = "js")]
use crate::value::field_of;
use crate::value::{Value, of_object};

#[cfg(feature = "js")]
/// What a property is to an array on its way in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Slot {
    /// A `var` declared in QML: it holds the script's array.
    Var,
    /// Anything else: it holds a list of the entries.
    Other,
}

impl Engine {
    #[cfg(feature = "js")]
    /// `obj` and `prop` are the property itself, not an alias of it.
    pub(crate) fn slot_of(&self, obj: ObjectId, prop: PropIndex) -> Slot {
        if self.is_var(obj, prop) {
            Slot::Var
        } else {
            Slot::Other
        }
    }

    /// Whether the property (itself, not an alias of it) is a `var`
    /// declared in QML.
    pub(crate) fn is_var(&self, obj: ObjectId, prop: PropIndex) -> bool {
        let store = self.inner.store.borrow();
        store
            .objects
            .get(obj)
            .and_then(|h| h.meta.property(prop))
            .is_some_and(|p| {
                matches!(p.ty, TypeTag::Var) && matches!(p.access, PropertyAccess::Dynamic { .. })
            })
    }

    /// Whether the property (itself, not an alias of it) was declared in
    /// QML: `property var xs`, `property list<int> ints`.
    pub(crate) fn is_declared_in_qml(&self, obj: ObjectId, prop: PropIndex) -> bool {
        let (obj, prop) = self.redirect(obj, prop);
        let store = self.inner.store.borrow();
        store
            .objects
            .get(obj)
            .and_then(|h| h.meta.property(prop))
            .is_some_and(|p| matches!(p.access, PropertyAccess::Dynamic { .. }))
    }

    #[cfg(feature = "js")]
    /// The value as native code reads it: an array a script holds is a
    /// list of what it holds now, arrays inside it too. Anything else is
    /// the value itself. Use it on what a `var` property declared in QML
    /// holds and on what a function declared in QML returned.
    pub fn plain(&self, v: &Value) -> Value {
        let Value::Js(h) = v else {
            return v.clone();
        };
        if !h.0.is_array() {
            // The face of a list property is that list (list_faces.rs).
            return self.face_list(&h.0).unwrap_or_else(|| v.clone());
        }
        if let Some(items) = h.0.pending_items() {
            return Value::list(items.into_iter().map(|i| self.unscripted(i)).collect());
        }
        let r = h.0.clone();
        self.run_js("array", |s| {
            let items = s.array_items(&r)?;
            Ok(self.js_to_value(s, JsValue::Array(items), &TypeTag::Var))
        })
        .unwrap_or_else(|| Value::list(Vec::new()))
    }

    #[cfg(feature = "js")]
    /// `v` on its way to a `ty` that an object is made into: one that takes
    /// its members (`{x, y}` a point's), a real, which any object makes a
    /// number for, a string or a url, which a Date or a `URL` is the text
    /// of, and an object, which a group (`rect.border`) is one of. The object
    /// is a script's, or for the first a record of compiled code or one of
    /// the program too, whichever tier or `var` it comes from; anything else
    /// is `v`.
    pub fn typed(&self, v: Value, ty: &TypeTag) -> Value {
        let read = |r: &JsRef, of: &TypeTag| {
            let r = r.clone();
            self.run_js("object", |s| {
                Ok(self.js_to_value(s, JsValue::Handle(r), of))
            })
        };
        let made = match &v {
            // `[3]` is the number 3, and an array is nothing else here.
            Value::Js(h) if h.0.is_array() && !matches!(ty, TypeTag::Real) => None,
            Value::Js(h)
                if ty.made_of_members()
                    || matches!(ty, TypeTag::Real | TypeTag::String | TypeTag::Url)
                    || crate::group_objects::takes_objects(ty) =>
            {
                read(&h.0, ty)
            }
            Value::Map(fields) => of_object(ty, &mut |name, of| match field_of(fields, name) {
                // An array or a Date in the record is the number a script
                // makes of it.
                Value::Js(h) => read(&h.0, of).unwrap_or_default(),
                v => v,
            }),
            Value::Object(id) => self.object_as(*id, ty),
            _ => None,
        };
        made.unwrap_or(v)
    }

    #[cfg(feature = "js")]
    /// How long the array a script holds is now. `None`: it could not be
    /// asked.
    pub(crate) fn array_len(&self, r: &JsRef) -> Option<usize> {
        if let Some(len) = r.with_pending(<[JsValue]>::len) {
            return Some(len);
        }
        self.run_js("array", |s| s.array_len(r))
    }

    #[cfg(feature = "js")]
    /// The entry of an array a script holds, `undefined` past its end.
    /// `None` for an array inside it, which a caller that reads by value
    /// would hold a copy of where the script holds the array itself.
    pub(crate) fn array_entry(&self, r: &JsRef, index: usize) -> Option<Value> {
        let pending = r.with_pending(|items| items.get(index).cloned());
        if let Some(entry) = pending {
            return match entry {
                Some(JsValue::Array(_)) => None,
                Some(entry) => Some(self.unscripted(entry)),
                None => Some(Value::Undefined),
            };
        }
        self.run_js("array", |s| {
            Ok(match s.array_entry(r, index)? {
                JsValue::Array(_) => None,
                entry => Some(self.js_to_value(s, entry, &TypeTag::Var)),
            })
        })
        .flatten()
    }

    #[cfg(feature = "js")]
    /// An entry of an array no script has seen, back as an engine value.
    /// Such an array was made by [`Engine::to_js`], so nothing in it needs
    /// the JS host to be read.
    fn unscripted(&self, v: JsValue) -> Value {
        match v {
            JsValue::Undefined => Value::Undefined,
            JsValue::Null => Value::Null,
            JsValue::Bool(b) => Value::Bool(b),
            JsValue::Number(n) => crate::types::number_value(n),
            JsValue::Double(n) => Value::Real(n),
            JsValue::String(s) => Value::String(s.into()),
            JsValue::Array(items) => {
                Value::list(items.into_iter().map(|i| self.unscripted(i)).collect())
            }
            JsValue::Object(id) => Value::Object(u64_to_obj(id)),
            v @ (JsValue::Color(_) | JsValue::InvalidColor(_)) => {
                Value::Color(crate::js::color_from_js(&v))
            }
            JsValue::Typed(kind, fields) => self.typed_from_js(kind, fields),
            JsValue::Handle(r) => self.plain(&Value::Js(JsHandle(r))),
            JsValue::LiveList { obj, prop } => self
                .untrack(|| self.live_list(obj, prop))
                .map_or_else(|| Value::list(Vec::new()), Value::List),
            // A record `to_js` made no script object for (records.rs keeps
            // one only for a record something else holds too): the record
            // again, not `undefined`, as a view reads it for `modelData`.
            JsValue::Map(fields) => {
                Value::map(fields.into_iter().map(|(k, v)| (k, self.unscripted(v))))
            }
        }
    }

    #[cfg(feature = "js")]
    /// A list as an array a script can hold, with an identity of its own.
    pub(crate) fn script_array(&self, items: &[Value]) -> Value {
        Value::Js(JsHandle(JsRef::array(
            items.iter().map(|i| self.to_js(i)).collect(),
        )))
    }

    #[cfg(feature = "js")]
    /// `v` with copies of the script's arrays and plain objects in it, as
    /// a sequence keeps what it is given ([`ljos_js::Scope::copied`]).
    fn copied(&self, v: Value) -> Value {
        if !crate::js::holds_js(&v) {
            return v;
        }
        let js = self.to_js(&v);
        self.run_js("copy", |s| {
            let made = s.copied(&js)?;
            Ok(self.js_to_value(s, made, &TypeTag::Var))
        })
        .unwrap_or(v)
    }

    #[cfg(feature = "js")]
    /// [`Engine::copied`] for the entries of a list going into the
    /// property, except those it holds already: a list a script changed in
    /// place (`push`) comes back with the entries it had, and they stay
    /// the ones a script may be holding.
    fn copied_entries(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        items: &Arc<Vec<Value>>,
    ) -> Arc<Vec<Value>> {
        if !items.iter().any(crate::js::holds_js) {
            return items.clone();
        }
        // Ids, which stay unique while `now` keeps the entries alive.
        let now = self.peek(obj, prop);
        let held: HashSet<u64> = match &now {
            Value::List(now) => now
                .iter()
                .filter_map(|e| match e {
                    Value::Js(h) => Some(h.0.id()),
                    _ => None,
                })
                .collect(),
            _ => HashSet::new(),
        };
        let kept = |e: &Value| matches!(e, Value::Js(h) if held.contains(&h.0.id()));
        let fresh: Vec<Value> = items.iter().filter(|e| !kept(e)).cloned().collect();
        let Value::List(fresh) = self.copied(Value::list(fresh)) else {
            return items.clone();
        };
        let mut fresh = fresh.iter();
        Arc::new(
            items
                .iter()
                .map(|e| {
                    if kept(e) {
                        e.clone()
                    } else {
                        fresh.next().cloned().unwrap_or(Value::Undefined)
                    }
                })
                .collect(),
        )
    }

    #[cfg(feature = "js")]
    /// What `v` is once it is in the property `prop` of `obj` (the
    /// property itself, not an alias of it): a `var` declared in QML holds
    /// an array, everything else a list.
    pub(crate) fn for_slot(&self, obj: ObjectId, prop: PropIndex, v: Value) -> Value {
        let v = match &v {
            Value::List(items) => {
                let items = self.copied_entries(obj, prop, items);
                match self.slot_of(obj, prop) {
                    Slot::Var => self.script_array(&items),
                    Slot::Other => Value::List(items),
                }
            }
            // A var's array is that array to another var; a list is given
            // a copy of it, entries and all.
            Value::Js(h) if h.0.is_array() => match self.slot_of(obj, prop) {
                // A copy of a typed list is copied again, entries and all, as
                // qml6 does. What compiled code and a binding without a script
                // give is such a copy too, whose entries are still the list's.
                Slot::Var => match (
                    h.0.kind(),
                    self.plain_if_kind(&v).map(|list| self.copied(list)),
                ) {
                    (Some(kind), Some(Value::List(items))) => Value::Js(JsHandle(
                        JsRef::array_of_kind(items.iter().map(|i| self.to_js(i)).collect(), kind),
                    )),
                    _ => v,
                },
                Slot::Other => self.copied(self.plain(&v)),
            },
            // A list property a script handed on: a `var` holds a list of
            // objects itself, and anything else is a copy of the entries it
            // has now, no longer that property's list.
            Value::Js(h) => match (self.face_list(&h.0), self.slot_of(obj, prop)) {
                (None, _) => v,
                (_, Slot::Var) if h.0.as_list().is_some() => v,
                (Some(list), Slot::Var) => match (self.held_face(&h.0), self.copied(list)) {
                    (Some(held), _) => held,
                    (None, Value::List(items)) => self
                        .face_copy(&h.0, &items)
                        .unwrap_or_else(|| self.script_array(&items)),
                    (None, list) => list,
                },
                (Some(list), Slot::Other) => self.copied(list),
            },
            Value::Object(o) => self.object_for_slot(obj, prop, *o),
            _ => v,
        };
        // A `list<T>` declared in QML makes each entry a `T`.
        self.for_list(obj, prop, v)
    }

    #[cfg(feature = "js")]
    /// [`Engine::plain`] of a copy of a typed list ([`JsRef::kind`]), and
    /// `None` of anything else, which is not read.
    fn plain_if_kind(&self, v: &Value) -> Option<Value> {
        match v {
            Value::Js(h) if h.0.kind().is_some() => Some(self.plain(v)),
            _ => None,
        }
    }

    #[cfg(feature = "js")]
    /// `v` for a parameter that takes it as its caller passes it
    /// ([`TypeTag::AsPassed`]): [`Engine::plain`], but that a script's
    /// array stays one. A `var`'s copy of a typed list is a list, as it is
    /// to qml6.
    pub(crate) fn as_passed(&self, v: &Value) -> Value {
        match v {
            Value::Js(h) if h.0.is_array() && h.0.kind().is_none() => v.clone(),
            _ => self.plain(v),
        }
    }

    #[cfg(feature = "js")]
    /// Arguments for native code: see [`Engine::plain`].
    pub(crate) fn plain_args<'a>(&self, args: &'a [Value]) -> alloc::borrow::Cow<'a, [Value]> {
        if args
            .iter()
            .any(|a| matches!(a, Value::Js(h) if h.0.is_array() || self.is_face(&h.0)))
        {
            alloc::borrow::Cow::Owned(args.iter().map(|a| self.plain(a)).collect())
        } else {
            alloc::borrow::Cow::Borrowed(args)
        }
    }
}

impl Engine {
    /// What the `var` of an animation gives a property of type `ty`: a
    /// PropertyAnimation's `to`, a PropertyAction's `value`. `None` where the
    /// type refuses it.
    // Qt 6.11: an object's members are not read here, unlike in a binding, a
    // state or a script's write: it makes the type's empty value, and so do
    // an array, a Date, a `URL` and a RegExp.
    pub fn typed_for_animation(&self, v: &Value, ty: &TypeTag) -> Option<Value> {
        let is_object = ty.made_of_members()
            && match v {
                Value::Map(_) | Value::List(_) | Value::Object(_) => true,
                // Told without reading it: a getter would run.
                Value::Js(_) => !self.is_callable(v),
                _ => false,
            };
        if is_object {
            return of_object(ty, &mut |_, _| Value::Undefined);
        }
        ty.coerce(v).ok()
    }

    /// The value of the type `ty` that the object `id` makes: its own
    /// properties of the names of the type's members, read once and not
    /// followed. `None` for a type no object makes, and of an object that
    /// is gone.
    // Qt 6.11: `property point p: someItem` is the item's x and y, without
    // a word.
    pub(crate) fn object_as(&self, id: ObjectId, ty: &TypeTag) -> Option<Value> {
        if !ty.made_of_members() || !self.is_alive(id) {
            return None;
        }
        let font = matches!(ty, TypeTag::Font);
        self.untrack(|| {
            of_object(ty, &mut |name, of| {
                // Qt 6.11: a font takes no `families` of an object of the
                // scene, and `size` is a name of Ljós's own.
                if font && matches!(name, "families" | "size") {
                    return Value::Undefined;
                }
                let Some(prop) = self.find_property(id, name) else {
                    return Value::Undefined;
                };
                // Qt 6.11: a text is read as Qt reads one, not as
                // JavaScript does ("0x10" is no number, "false" is false).
                match (of, self.plain(&self.read(id, prop))) {
                    (TypeTag::Bool, Value::String(s)) => {
                        let no = s.is_empty() || s == "0" || s.eq_ignore_ascii_case("false");
                        Value::Bool(!no)
                    }
                    (TypeTag::String, Value::Null) => Value::String(Atom::EMPTY),
                    (TypeTag::Data, v) => self.deep_copy(&v),
                    (_, v) if font => v,
                    (_, Value::String(s)) => s.trim().parse().map_or(Value::Undefined, Value::Real),
                    (_, v @ (Value::Bool(_) | Value::Int(_) | Value::Real(_) | Value::Enum(_))) => {
                        v
                    }
                    _ => Value::Undefined,
                }
            })
        })
    }

    /// `v` on its way to a `ty`, where an object is the value it makes
    /// ([`Engine::object_as`]).
    pub(crate) fn made_of_object(&self, v: Value, ty: &TypeTag) -> Value {
        match v {
            Value::Object(id) => self.object_as(id, ty).unwrap_or(v),
            v => v,
        }
    }

    /// The type of the property an alias or `prop` itself leads to, when
    /// an object gives it its members.
    pub(crate) fn fields_type(&self, obj: ObjectId, prop: PropIndex) -> Option<TypeTag> {
        let (obj, prop) = self.redirect(obj, prop);
        let store = self.inner.store.borrow();
        let p = store.objects.get(obj)?.meta.property(prop)?;
        p.ty.made_of_members().then(|| p.ty.clone())
    }

    /// What the property is given of the object `o`: the value it makes, or
    /// the object, which is the property's too now if scripts made it.
    fn object_for_slot(&self, obj: ObjectId, prop: PropIndex, o: ObjectId) -> Value {
        let made = (self.fields_type(obj, prop)).and_then(|ty| self.object_as(o, &ty));
        made.unwrap_or_else(|| {
            self.held_by_property(o);
            Value::Object(o)
        })
    }

    /// The arguments `args` of `signal` of `obj`, each object among them
    /// that goes to a value type as the value it makes. Whether there was
    /// one.
    pub(crate) fn objects_in_args(
        &self,
        obj: ObjectId,
        signal: SignalIndex,
        args: &mut [Value],
    ) -> bool {
        let mut any = false;
        for (i, arg) in args.iter_mut().enumerate() {
            let Value::Object(id) = *arg else { continue };
            let ty = {
                let store = self.inner.store.borrow();
                let params = (store.objects.get(obj))
                    .and_then(|h| h.meta.signal(signal))
                    .map(|s| &s.params);
                params
                    .and_then(|p| p.get(i))
                    .filter(|(_, ty)| ty.made_of_members())
                    .map(|(_, ty)| ty.clone())
            };
            if let Some(made) = ty.and_then(|ty| self.object_as(id, &ty)) {
                *arg = made;
                any = true;
            }
        }
        any
    }
}

/// Without the JS engine no script holds an array: every list is the
/// engine's own, so what native code reads is the value itself.
#[cfg(not(feature = "js"))]
impl Engine {
    /// The value as native code reads it: without the JS engine, the
    /// value itself.
    pub fn plain(&self, v: &Value) -> Value {
        v.clone()
    }

    /// `v` as its caller passes it: without the JS engine, `v` itself.
    pub(crate) fn as_passed(&self, v: &Value) -> Value {
        v.clone()
    }

    /// `v` on its way to a `ty`: what a type that an object gives its
    /// members makes of a record or an object of the program, and anything
    /// else itself.
    pub fn typed(&self, v: Value, ty: &TypeTag) -> Value {
        match &v {
            Value::Map(_) if ty.made_of_members() => ty.coerce(&v).unwrap_or(v),
            Value::Object(id) => self.object_as(*id, ty).unwrap_or(v),
            _ => v,
        }
    }

    /// What `v` is once it is in the property `prop` of `obj`: a list
    /// stays a list, an object is held by the property unless it makes a
    /// value for it, and a `list<T>` declared in QML makes each entry a `T`.
    pub(crate) fn for_slot(&self, obj: ObjectId, prop: PropIndex, v: Value) -> Value {
        let v = match v {
            Value::Object(o) => self.object_for_slot(obj, prop, o),
            v => v,
        };
        self.for_list(obj, prop, v)
    }

    /// Arguments for native code, as they are.
    pub(crate) fn plain_args<'a>(&self, args: &'a [Value]) -> alloc::borrow::Cow<'a, [Value]> {
        alloc::borrow::Cow::Borrowed(args)
    }
}
