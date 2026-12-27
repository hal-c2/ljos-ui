//! The lists of properties a run of the compiled tiers read.
//!
//! Tier 0, tier 1 and compiled code read a list property as its entries.
//! A `var` given that property's list holds the list itself when its
//! entries are objects (list_faces.rs), so a run notes where the lists it
//! read came from, and what it gives a `var` is that property's list again.

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_ir::Arg;

use crate::engine::Engine;
use crate::ids::{ObjectId, PropIndex};
use crate::incubator::Instance;
use crate::meta::MemberIndex;
use crate::value::Value;

/// The lists read so far, each as the run holds it, and whose it is.
#[derive(Default)]
pub(crate) struct ListsRead(RefCell<Vec<(Value, ObjectId, PropIndex)>>);

impl ListsRead {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    /// `v` is what the run was given of the property `p` of `o`. Keeping
    /// it keeps its address its own.
    pub(crate) fn note(&self, v: &Value, o: ObjectId, p: PropIndex) {
        if matches!(v, Value::List(_)) {
            self.0.borrow_mut().push((v.clone(), o, p));
        }
    }

    /// `v` as a `var` holds it: with every list of objects read from a
    /// property, itself or inside it, as that property's list.
    pub(crate) fn held(&self, e: &Engine, v: Value) -> Value {
        if self.is_empty() {
            return v;
        }
        self.replaced(e, &v).unwrap_or(v)
    }

    /// [`ListsRead::held`] for what a `var` property is given: a list of
    /// values is a copy that knows it was a `list<>`'s, as a script gives it.
    pub(crate) fn kept(&self, e: &Engine, v: Value) -> Value {
        if let Value::List(items) = &v
            && let Some((o, p)) = self.source(items)
            && let Some(kept) = e.kept_list_value(o, p)
        {
            return kept;
        }
        self.held(e, v)
    }

    /// The property `items` was read from, `None` for a list the run made.
    fn source(&self, items: &Arc<Vec<Value>>) -> Option<(ObjectId, PropIndex)> {
        self.0
            .borrow()
            .iter()
            .find_map(|(noted, o, p)| match noted {
                Value::List(n) if Arc::ptr_eq(n, items) => Some((*o, *p)),
                _ => None,
            })
    }

    /// `v` for a parameter that takes it as its caller passes it
    /// ([`TypeTag::AsPassed`](crate::types::TypeTag::AsPassed)): a list the
    /// run made is the array a script would have made in its place, and a
    /// property's list stays one.
    #[cfg(feature = "js")]
    pub(crate) fn as_passed(&self, e: &Engine, v: &Value) -> Value {
        match v {
            Value::List(items) if self.source(items).is_none() => match self.held(e, v.clone()) {
                Value::List(items) => e.script_array(&items),
                held => held,
            },
            _ => v.clone(),
        }
    }

    /// [`ListsRead::held`], `None` where nothing in `v` was read from a
    /// property.
    fn replaced(&self, e: &Engine, v: &Value) -> Option<Value> {
        match v {
            Value::List(items) => {
                if let Some((o, p)) = self.source(items) {
                    // The entries of a property's list are its own.
                    return e.held_list_value(o, p);
                }
                let mut made: Option<Vec<Value>> = None;
                for (i, item) in items.iter().enumerate() {
                    if let Some(held) = self.replaced(e, item) {
                        made.get_or_insert_with(|| items.as_ref().clone())[i] = held;
                    }
                }
                made.map(Value::list)
            }
            Value::Map(fields) => {
                let mut made: Option<Vec<_>> = None;
                for (i, (_, field)) in fields.iter().enumerate() {
                    if let Some(held) = self.replaced(e, field) {
                        made.get_or_insert_with(|| fields.iter().cloned().collect())[i].1 = held;
                    }
                }
                made.map(Value::map)
            }
            _ => None,
        }
    }
}

impl Engine {
    /// The property a parameter of an expression reads, when that is what
    /// it stands for: mirrors `Engine::arg_value`.
    pub(crate) fn arg_property(&self, inst: &Instance, arg: &Arg) -> Option<(ObjectId, PropIndex)> {
        match arg {
            Arg::Property { object, name } => {
                let o = inst.resolve(*object)?;
                let of = inst.named_in(object.component);
                let p = (self.member_from(of, o, name)).and_then(MemberIndex::property)?;
                Some((o, p))
            }
            Arg::Context {
                component,
                name,
                fallback,
            } => match self.context_arg(inst, *component, name) {
                Some(_) => None,
                None => self.arg_property(inst, fallback.as_deref()?),
            },
            Arg::MadeIn {
                writes: None,
                name,
                fallback,
                ..
            } => match self.context_id(inst.context, &inst.file.url, name) {
                Some(_) => None,
                None => self.arg_property(inst, fallback.as_deref()?),
            },
            _ => None,
        }
    }

    /// `v` on its way to the property `p` of `o`, a `var` or not: see
    /// [`ListsRead::kept`].
    pub(crate) fn held_for(&self, lists: &ListsRead, o: ObjectId, p: PropIndex, v: Value) -> Value {
        if lists.is_empty() || !matches!(v, Value::List(_) | Value::Map(_)) {
            return v;
        }
        let (o, p) = self.redirect(o, p);
        if self.is_var(o, p) {
            lists.kept(self, v)
        } else {
            v
        }
    }
}
