//! The lists of properties a run of the compiled tiers read.
//!
//! Tier 0, tier 1 and compiled code read a list property as its entries.
//! A `var` given that property's list holds the list itself when its
//! entries are objects (list_faces.rs), so a run notes where the lists it
//! read came from, and what it gives a `var` is that property's list again.
//!
//! A list copied on its way (its numbers made a script's, or the compiled
//! code's own) is noted again where it was read from ([`ListsRead::follow`]).
//! A function, a handler or a script is given what the run that called it
//! read, so compiled code has one table for all its runs, and each run takes
//! what it noted with it when it ends ([`ListsRead::scope`]).

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_ir::Arg;

use crate::engine::Engine;
use crate::ids::{ObjectId, PropIndex};
use crate::incubator::Instance;
use crate::meta::MemberIndex;
use crate::value::Value;

/// The lists read so far, each as the run holds it, and whose it is.
#[derive(Default)]
pub(crate) struct ListsRead {
    noted: RefCell<Vec<(Value, Source)>>,
    /// The [`Scope`]s open.
    scopes: Cell<u32>,
}

/// The property a list was read from.
#[derive(Clone, Copy)]
pub(crate) struct Source {
    obj: ObjectId,
    prop: PropIndex,
    /// It was sent with a signal: it is the entries it had then, whatever
    /// the property holds by now.
    sent: bool,
}

/// What is noted while it lives goes with it.
pub(crate) struct Scope<'a> {
    lists: &'a ListsRead,
    from: usize,
    /// What the run gives the one that called it.
    back: RefCell<Option<(Value, Source)>>,
}

impl Scope<'_> {
    /// Whether another run called this one.
    pub(crate) fn called(&self) -> bool {
        self.lists.scopes.get() > 1
    }

    /// `v` is given to the run that called this one, which is to know where
    /// it was read as well.
    pub(crate) fn give_back(&self, v: &Value) {
        if self.called() {
            let from = self.lists.from(v);
            *self.back.borrow_mut() = from.map(|from| (v.clone(), from));
        }
    }

    /// `v` is what the handlers of a signal are given for the list the
    /// property `from` holds.
    #[cfg(feature = "js")]
    pub(crate) fn sent(&self, v: &Value, from: Option<(ObjectId, PropIndex)>) {
        if let (Value::List(_), Some((obj, prop))) = (v, from) {
            let sent = true;
            (self.lists.noted.borrow_mut()).push((v.clone(), Source { obj, prop, sent }));
        }
    }
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        self.lists.scopes.set(self.lists.scopes.get() - 1);
        // One at a time: what a value drops may read a list.
        while self.lists.noted.borrow().len() > self.from {
            let last = self.lists.noted.borrow_mut().pop();
            drop(last);
        }
        if let Some(back) = self.back.take() {
            self.lists.noted.borrow_mut().push(back);
        }
    }
}

impl ListsRead {
    pub(crate) fn is_empty(&self) -> bool {
        self.noted.borrow().is_empty()
    }

    /// A run begins.
    pub(crate) fn scope(&self) -> Scope<'_> {
        self.scopes.set(self.scopes.get() + 1);
        Scope {
            lists: self,
            from: self.noted.borrow().len(),
            back: RefCell::default(),
        }
    }

    /// `args` go to the handlers of a signal, for as long as the scope is
    /// open: the lists among them are the entries they have now.
    pub(crate) fn sending(&self, args: &[Value]) -> Scope<'_> {
        let scope = self.scope();
        for v in args {
            if let Some(from) = self.from(v) {
                let sent = true;
                (self.noted.borrow_mut()).push((v.clone(), Source { sent, ..from }));
            }
        }
        scope
    }

    /// `v` is what the run was given of the property `p` of `o`. Keeping
    /// it keeps its address its own.
    pub(crate) fn note(&self, v: &Value, o: ObjectId, p: PropIndex) {
        if matches!(v, Value::List(_)) {
            let from = Source {
                obj: o,
                prop: p,
                sent: false,
            };
            self.noted.borrow_mut().push((v.clone(), from));
        }
    }

    /// Where `v` was read, asked before `v` is copied: the copy is then to
    /// [`follow`](Self::follow) it. `None` for what was not read as a list.
    pub(crate) fn from(&self, v: &Value) -> Option<Source> {
        match v {
            Value::List(items) => self.source(items),
            _ => None,
        }
    }

    /// `v` is the list read at `from`, copied or not.
    pub(crate) fn follow(&self, v: &Value, from: Option<Source>) {
        if let Some(from) = from
            && matches!(v, Value::List(_))
        {
            self.noted.borrow_mut().push((v.clone(), from));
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
            && let Some(from) = self.source(items)
            && let Some(kept) = match from.sent {
                true => e.sent_list_value(from.obj, from.prop, items),
                false => e.kept_list_value(from.obj, from.prop),
            }
        {
            return kept;
        }
        self.held(e, v)
    }

    /// Where `items` was read, `None` for a list the run made. The last
    /// note counts: a list sent on is noted as that.
    fn source(&self, items: &Arc<Vec<Value>>) -> Option<Source> {
        (self.noted.borrow().iter().rev()).find_map(|(noted, from)| match noted {
            Value::List(n) if Arc::ptr_eq(n, items) => Some(*from),
            _ => None,
        })
    }

    /// `v` as a script is given it by the run that called it: a list of
    /// values read from a property is a copy that knows it was, and
    /// anything else is not told apart. `None` for that.
    #[cfg(feature = "js")]
    pub(crate) fn handed_to_script(&self, e: &Engine, v: &Value) -> Option<Value> {
        let Value::List(items) = v else {
            return None;
        };
        let from = self.source(items)?;
        e.sent_list_value(from.obj, from.prop, items)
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
                if let Some(from) = self.source(items) {
                    // The entries of a property's list are its own.
                    return e.held_list_value(from.obj, from.prop);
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

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;

    fn list() -> Value {
        Value::list(vec![Value::Int(1), Value::Int(2)])
    }

    #[test]
    fn a_copy_is_from_where_its_original_was_read() {
        let lists = ListsRead::default();
        let (read, copy) = (list(), list());
        lists.note(&read, ObjectId::default(), PropIndex(3));
        assert!(lists.from(&copy).is_none());
        lists.follow(&copy, lists.from(&read));
        assert_eq!(lists.from(&copy).unwrap().prop, PropIndex(3));
        // What a run makes itself is from nowhere, also after that.
        lists.follow(&list(), lists.from(&list()));
        assert!(lists.from(&list()).is_none());
    }

    #[test]
    fn a_run_takes_its_lists_with_it_but_for_the_one_it_gives() {
        let lists = ListsRead::default();
        let (read, given, sent) = (list(), list(), list());
        let caller = lists.scope();
        assert!(!caller.called());
        lists.note(&sent, ObjectId::default(), PropIndex(1));
        {
            let run = lists.scope();
            assert!(run.called());
            lists.note(&read, ObjectId::default(), PropIndex(2));
            lists.note(&given, ObjectId::default(), PropIndex(3));
            run.give_back(&given);
        }
        assert!(lists.from(&read).is_none());
        assert_eq!(lists.from(&given).unwrap().prop, PropIndex(3));
        {
            let _sending = lists.sending(&[sent.clone(), Value::Null]);
            assert!(lists.from(&sent).unwrap().sent);
        }
        assert!(!lists.from(&sent).unwrap().sent);
        drop(caller);
        assert!(lists.is_empty());
    }
}
