//! QML `list<T>` properties of objects (contract item 1).
//!
//! A native type declares one with `#[ljos(list)]` on a [`LjosList`] field;
//! QML declares one with `property list<T> name`. Either reads as a
//! [`Value::List`] of objects. Appends go through [`Engine::list_append`],
//! which calls the property's append hook when it has one (`Item.data`
//! routes visual children and resources), so the object creator does not
//! need to know what a list means to its type.

use crate::collections::HashMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::ToString;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_reactive::{NodeId, RestoreMode, WriteKind};
use ljos_runtime::room;

use crate::cx::Cx;
use crate::engine::{Engine, Free, OverrideContent, Store};
use crate::error::EngineError;
use crate::ids::{ObjectId, PropIndex};
use crate::meta::{PropertyAccess, PropertyFlags};
use crate::object::{ObjectHeader, find_native_mut};
use crate::types::{ConvertError, LjosValue, TypeTag};
use crate::value::Value;

/// A list binding's effect, and whether it still runs: switched off,
/// and the effect disposed, when it is replaced or an assignment stops
/// it. The switch covers a run already under way when that happens.
type Live = (Rc<Cell<bool>>, NodeId);

/// What gives one list its entries: its own binding, and over it what
/// covers it ([`Engine::cover_list`]), the last of which is in force. The
/// bindings under that one are switched off and stay.
#[derive(Default)]
struct Givers {
    own: Option<Live>,
    covers: Vec<Cover>,
}

struct Cover {
    id: u32,
    live: Option<Live>,
    /// `live` was given entries that follow nothing
    /// ([`Engine::write_cover`]).
    plain: bool,
    /// The list was assigned or bound since: `live` is what it was bound to.
    overruled: bool,
    /// The entries the list had when it was covered.
    had: Value,
}

impl Givers {
    fn in_force(&mut self) -> &mut Option<Live> {
        match self.covers.last_mut() {
            Some(c) => &mut c.live,
            None => &mut self.own,
        }
    }

    /// Notes that the list was given something that is not the cover's.
    fn overrule(&mut self) {
        if let Some(c) = self.covers.last_mut() {
            c.overruled = true;
        }
    }
}

impl Cover {
    /// Whether what it gives is entries and no binding.
    fn gives_entries(&self) -> bool {
        self.plain && !self.overruled
    }
}

/// The bindings [`Engine::bind_list`] keeps.
#[derive(Default)]
struct ListBindings {
    of: RefCell<HashMap<(ObjectId, PropIndex), Givers>>,
    covers_made: Cell<u32>,
}

/// A list given other entries for a while ([`Engine::cover_list`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoveredList {
    obj: ObjectId,
    prop: PropIndex,
    id: u32,
}

/// The field type of a native list property: the objects, in order.
///
/// It holds the list in the form a read of the property gives
/// ([`Value::List`]), so that reading it is not a copy, and so that the
/// engine can append to it without one.
#[derive(Clone)]
pub struct LjosList(Arc<Vec<Value>>);

impl Default for LjosList {
    /// One empty list shared by all: an item has half a dozen list
    /// properties and most stay empty. The first write makes its own.
    fn default() -> Self {
        ljos_runtime::local! {
            static EMPTY: Arc<Vec<Value>> = Arc::new(Vec::new());
        }
        LjosList(EMPTY.with(Arc::clone))
    }
}

ljos_runtime::local! {
    /// See [`LjosList::nothing`].
    static NOTHING: Arc<Vec<Value>> = Arc::new(Vec::new());
}

/// Whether `list` is the one [`LjosList::nothing`] gives.
pub(crate) fn is_nothing(list: &Arc<Vec<Value>>) -> bool {
    NOTHING.with(|nothing| Arc::ptr_eq(nothing, list))
}

impl LjosList {
    pub fn new() -> Self {
        Self::default()
    }

    /// The empty list of a property whose list is worked out and not given
    /// (`Item.visibleChildren`): it begins with this one and reads it
    /// whenever there is nothing in it. An empty list given over another
    /// is a change ([`Value::change_equals`]); working out again that there
    /// is nothing is none, and this list, equal to itself, says so.
    pub fn nothing() -> Self {
        LjosList(NOTHING.with(Arc::clone))
    }

    /// The objects, in order. A `null` a list holds
    /// ([`PropertyFlags::NULLS`](crate::PropertyFlags::NULLS)) is stepped
    /// over, though [`len`](Self::len) counts it.
    pub fn iter(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.0.iter().filter_map(Value::as_object)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The objects, copied out.
    pub fn objects(&self) -> Vec<ObjectId> {
        self.iter().collect()
    }
}

impl From<Vec<ObjectId>> for LjosList {
    fn from(objects: Vec<ObjectId>) -> Self {
        LjosList(Arc::new(objects.into_iter().map(Value::Object).collect()))
    }
}

impl FromIterator<ObjectId> for LjosList {
    fn from_iter<I: IntoIterator<Item = ObjectId>>(objects: I) -> Self {
        LjosList(Arc::new(objects.into_iter().map(Value::Object).collect()))
    }
}

// Two lists are equal when they hold the same objects, whichever
// allocation each sits in (a `Value::List` is equal only to itself).
impl PartialEq for LjosList {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
            || self.len() == other.len()
                && self
                    .0
                    .iter()
                    .map(Value::as_object)
                    .eq(other.0.iter().map(Value::as_object))
    }
}

impl Eq for LjosList {}

impl core::fmt::Debug for LjosList {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl LjosValue for LjosList {
    fn type_tag() -> TypeTag {
        TypeTag::List(None)
    }

    fn to_value(&self) -> Value {
        Value::List(self.0.clone())
    }

    fn from_value(v: &Value) -> Result<Self, ConvertError> {
        match Self::type_tag().coerce(v)? {
            // A list of objects keeps only the objects, as Qt drops what a
            // QQmlListProperty cannot hold, and the `null`s the property let
            // through ([`Engine::for_list`]). The usual list holds nothing
            // else and is shared as it is.
            Value::List(l) if l.iter().all(is_entry) => Ok(LjosList(l)),
            Value::List(l) => Ok(LjosList(Arc::new(
                l.iter().filter(|v| is_entry(v)).cloned().collect(),
            ))),
            _ => unreachable!("coerce returns a list"),
        }
    }
}

/// Whether a [`LjosList`] can hold `v`.
fn is_entry(v: &Value) -> bool {
    matches!(v, Value::Object(_) | Value::Null)
}

/// See [`Engine::list_kept`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListKept {
    /// Its append hook: what the list holds is what the hook makes of each
    /// entry, so a value given it whole goes in through
    /// [`Engine::list_assign`].
    Hooked,
    /// Its type alone ([`PropertyFlags::FIXED`](crate::PropertyFlags::FIXED)).
    Fixed,
}

/// How many times each entry is in `items`.
fn counted(items: &[Value]) -> HashMap<Option<ObjectId>, usize> {
    let mut n = HashMap::default();
    for v in items {
        *n.entry(v.as_object()).or_insert(0) += 1;
    }
    n
}

/// Takes one `v` out of what was [`counted`], if there is one left.
fn take_one(left: &mut HashMap<Option<ObjectId>, usize>, v: &Value) -> bool {
    match left.get_mut(&v.as_object()) {
        Some(n) if *n > 0 => {
            *n -= 1;
            true
        }
        _ => false,
    }
}

/// The entries of `items` that `other` does not have as often.
fn beyond(items: &[Value], other: &[Value]) -> Vec<Value> {
    let mut left = counted(other);
    let over = items.iter().filter(|v| !take_one(&mut left, v));
    over.cloned().collect()
}

impl Engine {
    /// The most entries a list is made to have by filling it with `null`s
    /// ([`Engine::list_grow`]), which is what a script asks for with one
    /// number: these take 256 MiB, outside the script heap and its budget.
    /// What is appended is not counted against it.
    pub const LIST_FILL_LIMIT: usize = 1 << 24;

    /// Appends `item` to the list property `prop` of `obj`, through the
    /// property's append hook if it has one. An object of another type than
    /// a native list holds is warned about and left out, or a `null` in a
    /// list that has them
    /// ([`PropertyFlags::NULLS`](crate::PropertyFlags::NULLS)).
    pub fn list_append(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
    ) -> Result<(), EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        self.check_way(obj, prop)?;
        let hook = {
            let store = self.inner.store.borrow();
            let h = store
                .objects
                .get(obj)
                .ok_or_else(|| EngineError::dead(obj))?;
            let p = h
                .meta
                .property(prop)
                .ok_or_else(|| EngineError::UnknownProperty {
                    ty: h.meta.name.to_string(),
                    name: format!("#{}", prop.0),
                })?;
            if p.is_fixed() {
                return Err(EngineError::FixedList("an Append"));
            }
            if !p.is_list() && matches!(p.ty, TypeTag::Object(_)) {
                // A default property that holds one object
                // (`Repeater.delegate`): the object written last is it.
                drop(store);
                return self.write_internal(obj, prop, Value::Object(item), WriteKind::Initial);
            }
            p.list_append()
                .map(|f| (f, p.flags.contains(PropertyFlags::TAKES_ANY)))
        };
        match hook {
            Some((f, true)) => f(&Cx::new(self, obj), item),
            Some((f, false)) => match self.list_entry_of(obj, prop, "append", Some(item)) {
                Some(Value::Object(item)) => f(&Cx::new(self, obj), item),
                _ => Ok(()),
            },
            None => self.list_push(obj, prop, item),
        }
    }

    /// Appends a `null` to the list property `prop` of `obj`, which only a
    /// list that has them takes
    /// ([`PropertyFlags::NULLS`](crate::PropertyFlags::NULLS)).
    pub(crate) fn list_append_null(
        &self,
        obj: ObjectId,
        prop: PropIndex,
    ) -> Result<(), EngineError> {
        let len = self.untrack(|| self.list_count(obj, prop));
        self.list_grow(obj, prop, len + 1).map(|_| ())
    }

    /// Puts `item` right before `anchor` in the list property `prop` of
    /// `obj`, through the property's insert hook if it has one, or at the
    /// end when `anchor` is not in the list. `false`, and nothing done,
    /// when the property's appends go through a hook that has no insert
    /// hook beside it, or it is not a list.
    pub fn list_insert(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
        anchor: ObjectId,
    ) -> Result<bool, EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let hooks = {
            let store = self.inner.store.borrow();
            let h = store
                .objects
                .get(obj)
                .ok_or_else(|| EngineError::dead(obj))?;
            let p = h.meta.property(prop).filter(|p| p.is_list());
            if p.is_some_and(|p| p.is_fixed()) {
                return Err(EngineError::FixedList("an Append"));
            }
            p.map(|p| (p.list_append(), p.list_insert()))
        };
        match hooks {
            Some((_, Some(f))) => f(&Cx::new(self, obj), item, anchor).map(|()| true),
            Some((None, None)) => {
                if !self.list_insert_before(obj, prop, item, anchor)? {
                    self.list_push(obj, prop, item)?;
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Shortens the list property `prop` of `obj` to `len` entries, as a
    /// script does by setting its length: the entries after it are taken
    /// out from the last, each through the property's remove hook when it
    /// has one (an item taken out of `children` has no parent then).
    pub fn list_truncate(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        len: usize,
    ) -> Result<(), EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let (hook, fixed) = {
            let store = self.inner.store.borrow();
            let h = store
                .objects
                .get(obj)
                .ok_or_else(|| EngineError::dead(obj))?;
            let p = h.meta.property(prop);
            (
                p.and_then(|p| p.list_remove()),
                p.is_some_and(|p| p.is_fixed()),
            )
        };
        let taken: Vec<Value> = match self.untrack(|| self.read(obj, prop)) {
            Value::List(l) if l.len() > len => l[len..].iter().rev().cloned().collect(),
            _ => return Ok(()),
        };
        if fixed {
            return Err(EngineError::FixedList("a RemoveLast"));
        }
        self.batch(|| {
            match hook {
                Some(f) => {
                    for item in taken.iter().filter_map(Value::as_object) {
                        f(&Cx::new(self, obj), item)?;
                    }
                }
                None => self.list_edit(obj, prop, &|items| items.truncate(len))?,
            }
            Ok(())
        })
    }

    /// Makes the list property `prop` of `obj` at least `len` entries long,
    /// as a script does by setting its length: with `null`s, in a list that
    /// holds them ([`PropertyFlags::NULLS`](crate::PropertyFlags::NULLS)).
    /// `false`, and nothing done, in any other, which has nothing to fill it
    /// with. A length over [`Engine::LIST_FILL_LIMIT`] is
    /// [`EngineError::ListLength`].
    pub fn list_grow(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        len: usize,
    ) -> Result<bool, EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        {
            let store = self.inner.store.borrow();
            let h = store
                .objects
                .get(obj)
                .ok_or_else(|| EngineError::dead(obj))?;
            let p = h.meta.property(prop).filter(|p| p.is_list());
            if p.is_some_and(|p| p.is_fixed()) {
                return Err(EngineError::FixedList("an Append"));
            }
            if !p.is_some_and(|p| p.flags.contains(PropertyFlags::NULLS)) {
                return Ok(false);
            }
        }
        if self.untrack(|| self.list_count(obj, prop)) < len {
            // Qt has no limit, and a script ends the application with one
            // assignment there.
            if len > Self::LIST_FILL_LIMIT {
                return Err(EngineError::ListLength);
            }
            self.list_edit(obj, prop, &|items| {
                if items.len() < len {
                    items.resize(len, Value::Null);
                }
            })?;
        }
        Ok(true)
    }

    /// Whether a script may put an object in the place of an entry of the
    /// list property `prop` of `obj`: in every list a native type keeps as
    /// it is given, and in one with an append hook when it says so
    /// ([`PropertyFlags::REPLACES`](crate::PropertyFlags::REPLACES)).
    pub fn list_replaces(&self, obj: ObjectId, prop: PropIndex) -> bool {
        let (obj, prop) = self.redirect(obj, prop);
        let store = self.inner.store.borrow();
        store
            .objects
            .get(obj)
            .and_then(|h| h.meta.property(prop))
            .is_some_and(|p| {
                p.list_field().is_some()
                    && !p.is_fixed()
                    && (p.list_append().is_none() || p.flags.contains(PropertyFlags::REPLACES))
            })
    }

    /// Puts `item` in the place of entry `index` of the list property `prop`
    /// of `obj`, as a script does by assigning that entry. `None`, and an
    /// object of another type than the list holds, is a `null` in a list
    /// that has them; any other then only loses the old entry.
    ///
    /// In a list with an append hook the insert hook puts `item` before the
    /// old entry and the remove hook takes that one out. Without both, `item`
    /// is appended, the old one taken out and the list put in order again
    /// where it is, so the hooks hear of no other entry: one that is taken
    /// out and appended again may lose what it is to `obj` (a group's checked
    /// button). `item` goes in first either way, and one that would go inside
    /// itself is warned about, and the list left as it is.
    ///
    /// `false`, and nothing done, when there is no such entry or the list
    /// does not have its entries replaced ([`Engine::list_replaces`]).
    pub fn list_replace(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        index: usize,
        item: Option<ObjectId>,
    ) -> Result<bool, EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let hooks = {
            let store = self.inner.store.borrow();
            let h = store
                .objects
                .get(obj)
                .ok_or_else(|| EngineError::dead(obj))?;
            h.meta
                .property(prop)
                .map(|p| (p.list_append(), p.list_insert().zip(p.list_remove())))
        };
        let Some((append, placers)) = hooks.filter(|_| self.list_replaces(obj, prop)) else {
            return Ok(false);
        };
        let held = self.list_items(obj, prop);
        let Some(old) = held.get(index) else {
            return Ok(false);
        };
        let entry = self.list_entry_of(obj, prop, "insert", item);
        if entry.as_ref() == Some(old) {
            return Ok(true);
        }
        if append.is_none() {
            self.list_edit(obj, prop, &|items| match (&entry, items.get_mut(index)) {
                (Some(v), Some(at)) => *at = v.clone(),
                (None, Some(_)) => {
                    items.remove(index);
                }
                (_, None) => {}
            })?;
            return Ok(true);
        }
        let item = entry.as_ref().and_then(Value::as_object);
        self.batch(|| {
            let (Some((insert, remove)), Some(old)) = (placers, old.as_object()) else {
                if let Some(item) = item {
                    match self.list_append(obj, prop, item) {
                        Err(err @ EngineError::InsideItself) => {
                            self.warn_if_inside(item, Err(err))?;
                            return Ok(true);
                        }
                        r => r?,
                    }
                }
                self.list_take_entry(obj, prop, index, old)?;
                let mut wanted = held.clone();
                match &entry {
                    Some(v) => wanted[index] = v.clone(),
                    None => drop(wanted.remove(index)),
                }
                self.list_order(obj, prop, &wanted)?;
                return Ok(true);
            };
            let cx = Cx::new(self, obj);
            // One the list has further on stays there.
            let later = |v: &Value| v.as_object() == item;
            if let Some(item) = item
                && !held[index + 1..].iter().any(later)
            {
                match insert(&cx, item, old) {
                    Err(err @ EngineError::InsideItself) => {
                        self.warn_if_inside(item, Err(err))?;
                        return Ok(true);
                    }
                    r => r?,
                }
            }
            remove(&cx, old)?;
            Ok(true)
        })
    }

    /// Takes entry `index` of the list property `prop` of `obj`, which is
    /// `old`, out of it, through the remove hook if there is one. Where the
    /// list was changed meanwhile it is looked for.
    fn list_take_entry(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        index: usize,
        old: &Value,
    ) -> Result<(), EngineError> {
        let hook = {
            let store = self.inner.store.borrow();
            let h = store.objects.get(obj);
            h.and_then(|h| h.meta.property(prop))
                .and_then(|p| p.list_remove())
        };
        if let (Some(remove), Some(old)) = (hook, old.as_object()) {
            return remove(&Cx::new(self, obj), old);
        }
        self.list_edit(obj, prop, &|items| {
            let at = if items.get(index) == Some(old) {
                Some(index)
            } else {
                items.iter().position(|v| v == old)
            };
            if let Some(at) = at {
                items.remove(at);
            }
        })
    }

    /// Puts the entries the list property `prop` of `obj` has in the order
    /// `wanted` has them, and those it does not have after them. No hook
    /// runs.
    fn list_order(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        wanted: &[Value],
    ) -> Result<(), EngineError> {
        let held = self.list_items(obj, prop);
        let mut left = counted(&held);
        let mut order: Vec<Value> = Vec::with_capacity(held.len());
        for v in wanted.iter().chain(&held) {
            if take_one(&mut left, v) {
                order.push(v.clone());
            }
        }
        if order == held {
            return Ok(());
        }
        self.list_edit(obj, prop, &|items| items.clone_from(&order))
    }

    /// Makes the entries of the list property `prop` of `obj` those of
    /// `wanted` (`None` is a `null`), in that order, as a script's `sort`,
    /// `reverse` and `splice` do. An entry that stays is not taken out on the
    /// way, so it keeps what it is to `obj` (a group's checked button); in a
    /// list with an insert hook, whose entries have an order of their own
    /// somewhere else, those from the first that moves are given again.
    ///
    /// `false`, and nothing done, when the list does not have its entries
    /// replaced ([`Engine::list_replaces`]), or when `wanted` is more than
    /// another order and the list has no append hook or has an insert hook
    /// beside it: there one entry is replaced after the other
    /// ([`Engine::list_replace`]).
    pub fn list_arrange(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        wanted: &[Option<ObjectId>],
    ) -> Result<bool, EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        if !self.list_replaces(obj, prop) {
            return Ok(false);
        }
        let (hooked, placed) = {
            let store = self.inner.store.borrow();
            let h = store.objects.get(obj);
            h.and_then(|h| h.meta.property(prop))
                .map_or((false, false), |p| {
                    (p.list_append().is_some(), p.list_insert().is_some())
                })
        };
        let held = self.list_items(obj, prop);
        let wanted: Vec<Value> = wanted
            .iter()
            .map(|o| o.map_or(Value::Null, Value::Object))
            .collect();
        if held == wanted {
            return Ok(true);
        }
        let (gone, fresh) = (beyond(&held, &wanted), beyond(&wanted, &held));
        if !(gone.is_empty() && fresh.is_empty()) && (!hooked || placed) {
            return Ok(false);
        }
        self.batch(|| {
            if placed {
                let same = held.iter().zip(&wanted).take_while(|(a, b)| a == b);
                let from = same.count();
                self.list_truncate(obj, prop, from)?;
                for o in wanted[from..].iter().filter_map(Value::as_object) {
                    if self.is_alive(o) {
                        self.list_give(obj, prop, o)?;
                    }
                }
                return Ok(true);
            }
            for v in &fresh {
                match v.as_object() {
                    Some(o) => self.list_give(obj, prop, o)?,
                    None => self.list_append_null(obj, prop)?,
                }
            }
            for v in &gone {
                let at = held.iter().position(|h| h == v).unwrap_or(0);
                self.list_take_entry(obj, prop, at, v)?;
            }
            self.list_order(obj, prop, &wanted)?;
            Ok(true)
        })
    }

    /// Whether the list property `prop` of `obj` has an append hook: what
    /// it holds is what the hook makes of each entry, so a value given it
    /// whole goes in through [`Engine::list_assign`].
    pub fn list_appends_through_hook(&self, obj: ObjectId, prop: PropIndex) -> bool {
        self.list_kept(obj, prop) == Some(ListKept::Hooked)
    }

    /// Who says what is in the list property `prop` of `obj`, when that is
    /// not whoever gives it a value.
    pub(crate) fn list_kept(&self, obj: ObjectId, prop: PropIndex) -> Option<ListKept> {
        let (obj, prop) = self.redirect(obj, prop);
        let store = self.inner.store.borrow();
        let p = store.objects.get(obj)?.meta.property(prop)?;
        if p.is_fixed() {
            Some(ListKept::Fixed)
        } else if p.is_list() && p.list_append().is_some() {
            Some(ListKept::Hooked)
        } else {
            None
        }
    }

    /// Binds the list property `prop` of `obj` to the list `f` gives, as it
    /// is: its hooks hear of no entry, where any other binding of one with
    /// an append hook gives each entry to that. For a list that shows what
    /// another object's holds (a window's children, which its content item
    /// has): given to the hook they would be put there again on each read.
    pub fn bind_list_whole(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        f: impl FnMut(&Engine) -> Value + 'static,
    ) -> Result<(), EngineError> {
        let mut f = f;
        let (obj, prop) = self.redirect(obj, prop);
        let (n, ty, last) = self.binding_target(obj, prop, true)?;
        let f = move |e: &Engine| Some(f(e));
        let wrapper = self.binding_wrapper(obj, prop, ty, last, f, Free::First);
        self.inner.graph.bind(n, wrapper)?;
        self.binding_installed(n, obj, prop)
    }

    /// Keeps `obj`'s list property `prop` given what `given` gives, run by
    /// an effect that dies with `obj`: a binding on a list with an append
    /// hook, which an assignment ([`Engine::write`]) stops as it would
    /// break a binding.
    pub(crate) fn bind_list(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        given: impl FnMut(&Engine) -> Option<Value> + 'static,
    ) -> Result<(), EngineError> {
        self.bind_list_from(obj, prop, given, None)
    }

    /// [`Engine::bind_list`], or the binding of the cover `cover`, which
    /// gives the list its first entries before this returns, in a batch too.
    fn bind_list_from(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        mut given: impl FnMut(&Engine) -> Option<Value> + 'static,
        cover: Option<u32>,
    ) -> Result<(), EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let bound = self.extension::<ListBindings>();
        // A cover under another gives nothing until that one is gone.
        let shows = cover.is_none_or(|id| {
            let of = bound.of.borrow();
            let top = of.get(&(obj, prop)).and_then(|g| g.covers.last());
            top.is_some_and(|c| c.id == id)
        });
        let live = Rc::new(Cell::new(shows));
        let on = live.clone();
        let run = move |e: &Engine| {
            if !on.get() {
                return;
            }
            if let Some(v) = given(e)
                && let Err(err) = e.untrack(|| e.list_assign(obj, prop, &v))
            {
                e.warn(format!("{}{err}", e.declared_at(obj).unwrap_or_default()));
            }
        };
        let effect = if cover.is_some() {
            self.effect_now_in(obj, run)?
        } else {
            self.effect_in(obj, run)?
        };
        let mut of = bound.of.borrow_mut();
        of.retain(|(o, _), _| self.is_alive(*o));
        let givers = of.entry((obj, prop)).or_default();
        let old = match cover.map(|id| givers.covers.iter_mut().find(|c| c.id == id)) {
            None => {
                givers.overrule();
                givers.in_force().replace((live, effect))
            }
            Some(Some(c)) => {
                c.overruled = false;
                c.live.replace((live, effect))
            }
            // Taken off by what its first entries set going.
            Some(None) => Some((live, effect)),
        };
        drop(of);
        if let Some(old) = old {
            self.stop_list_binding(old);
        }
        Ok(())
    }

    /// Stops what [`Engine::bind_list`] keeps given.
    fn unbind_list(&self, obj: ObjectId, prop: PropIndex) {
        let bound = self.extension::<ListBindings>();
        let old = bound
            .of
            .borrow_mut()
            .get_mut(&(obj, prop))
            .and_then(|givers| {
                givers.overrule();
                givers.in_force().take()
            });
        if let Some(old) = old {
            self.stop_list_binding(old);
        }
    }

    /// Gives the list property `prop` of `obj`, one with an append hook,
    /// the entries of `content` in place of its own binding's until
    /// [`Engine::uncover_list`] or [`Engine::let_go_list`]: what a layer is
    /// to a property that holds one value. A list like that holds what its
    /// hook makes of each entry, so there is no value under the cover to
    /// show again.
    pub fn cover_list(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        content: OverrideContent,
    ) -> Result<CoveredList, EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let had = self.untrack(|| self.read(obj, prop));
        let bound = self.extension::<ListBindings>();
        let id = bound.covers_made.get().wrapping_add(1);
        bound.covers_made.set(id);
        {
            let mut of = bound.of.borrow_mut();
            of.retain(|(o, _), _| self.is_alive(*o));
            let givers = of.entry((obj, prop)).or_default();
            if let Some((live, _)) = givers.in_force() {
                live.set(false);
            }
            givers.covers.push(Cover {
                id,
                live: None,
                plain: false,
                overruled: false,
                had,
            });
        }
        let covered = CoveredList { obj, prop, id };
        let given = match content {
            OverrideContent::Value(v) => self.write_cover(covered, v),
            OverrideContent::Binding(mut f) => {
                self.bind_list_from(obj, prop, move |e| Some(f(e)), Some(id))
            }
            OverrideContent::FallibleBinding(f) => self.bind_list_from(obj, prop, f, Some(id)),
        };
        if let Err(err) = given {
            let _ = self.uncover_list(covered, RestoreMode::Binding);
            return Err(err);
        }
        Ok(covered)
    }

    /// Gives the cover the entries of `value` from now on. They show if no
    /// other cover is over it, also where the list was assigned since.
    pub fn write_cover(&self, covered: CoveredList, value: Value) -> Result<(), EngineError> {
        let CoveredList { obj, prop, id } = covered;
        let bound = self.extension::<ListBindings>();
        if let Some(givers) = bound.of.borrow_mut().get_mut(&(obj, prop))
            && let Some(cover) = givers.covers.iter_mut().find(|c| c.id == id)
        {
            cover.plain = true;
        }
        self.bind_list_from(obj, prop, move |_| Some(value.clone()), Some(id))
    }

    /// Takes a cover off, as a state that is left does. The binding under
    /// it gives the list its entries again when `mode` restores bindings,
    /// and is stopped when it does not; a list that has none keeps the
    /// entries it has.
    pub fn uncover_list(&self, covered: CoveredList, mode: RestoreMode) -> Result<(), EngineError> {
        self.take_cover_off(covered, mode, false)
    }

    /// Takes a cover off as a `Binding` that lets go does, which is what
    /// [`Engine::let_go_override`] is to a layer: what was assigned or
    /// bound to the list since stays, and one that had no binding gets the
    /// entries it had when `mode` restores values. The plain entries of a
    /// cover under it are such entries and no binding.
    ///
    /// From under another cover it hands on what it was bound to in place
    /// of what was under it: that is what the other one finds there when it
    /// lets go in its turn, and nothing when these were plain entries.
    pub fn let_go_list(&self, covered: CoveredList, mode: RestoreMode) -> Result<(), EngineError> {
        self.take_cover_off(covered, mode, true)
    }

    fn take_cover_off(
        &self,
        CoveredList { obj, prop, id }: CoveredList,
        mode: RestoreMode,
        gives_way: bool,
    ) -> Result<(), EngineError> {
        let bindings = matches!(mode, RestoreMode::Binding | RestoreMode::BindingOrValue);
        let values = matches!(mode, RestoreMode::Value | RestoreMode::BindingOrValue);
        let bound = self.extension::<ListBindings>();
        let (mut stopped, mut again, mut had) = (None, None, None);
        let gone = {
            let mut of = bound.of.borrow_mut();
            let Some(givers) = of.get_mut(&(obj, prop)) else {
                return Ok(());
            };
            let Some(at) = givers.covers.iter().position(|c| c.id == id) else {
                return Ok(());
            };
            let on_top = at + 1 == givers.covers.len();
            let mut cover = givers.covers.remove(at);
            if on_top {
                let entries = gives_way && givers.covers.last().is_some_and(Cover::gives_entries);
                let shows_under = if entries { values } else { bindings };
                let under = givers.in_force();
                if gives_way && cover.overruled {
                    stopped = core::mem::replace(under, cover.live.take());
                } else if under.is_none() {
                    had = (gives_way && values).then_some(cover.had);
                } else if shows_under {
                    again = under.clone();
                } else {
                    // Qt 6.11: `RestoreValue` puts back only what a list with
                    // no binding had; one that was bound keeps what it was
                    // given.
                    stopped = under.take();
                }
                if again.is_none() {
                    givers.overrule();
                }
            } else if gives_way {
                // Qt 6.11: a `Binding` that lets go from under another ends
                // the binding it covered and leaves its own, whatever its
                // `restoreMode`: the other one restores that.
                let left = if cover.gives_entries() {
                    None
                } else {
                    cover.live.take()
                };
                let under = match at.checked_sub(1) {
                    Some(below) => {
                        let below = &mut givers.covers[below];
                        below.overruled = true;
                        &mut below.live
                    }
                    None => &mut givers.own,
                };
                stopped = core::mem::replace(under, left);
            }
            cover.live
        };
        for live in gone.into_iter().chain(stopped) {
            self.stop_list_binding(live);
        }
        if !self.is_alive(obj) {
            return Ok(());
        }
        if let Some((live, effect)) = again {
            live.set(true);
            self.inner.graph.run_effect_now(effect);
        }
        match had {
            Some(had) => self.list_assign(obj, prop, &had),
            None => Ok(()),
        }
    }

    /// What `item` is once it is put straight in the list property `prop` of
    /// `obj`: [`Engine::list_entry_of`], and nothing but a child in a list
    /// of placed ones, whose hook has looked at the type.
    pub(crate) fn list_entry_put(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        put: &str,
        item: ObjectId,
    ) -> Result<Option<Value>, EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let placed = {
            let store = self.inner.store.borrow();
            match store.objects.get(obj).and_then(|h| h.meta.property(prop)) {
                Some(p) if p.flags.contains(PropertyFlags::PLACED) => {
                    if !store.is_child(obj, item) {
                        return Err(EngineError::NotPlaced(p.name.to_string()));
                    }
                    true
                }
                // The edit says that there is no such object or list.
                None => true,
                Some(_) => false,
            }
        };
        if placed {
            return Ok(Some(Value::Object(item)));
        }
        Ok(self.list_entry_of(obj, prop, put, Some(item)))
    }

    fn stop_list_binding(&self, (live, effect): Live) {
        live.set(false);
        self.stop_effect(effect);
    }

    /// A script's assignment to a list property with an append hook:
    /// what [`Engine::list_assign`] does, in place of a binding it had.
    pub(crate) fn assign_hooked_list(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        given: &Value,
    ) -> Result<(), EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        self.unbind_list(obj, prop);
        self.list_assign(obj, prop, given)
    }

    /// Gives the list property `prop` of `obj` the objects of `given` (a
    /// list, or one object), as assigning to a list property does in Qt:
    /// the list is emptied, through the remove hook when it has one, and
    /// each object appended through the append hook, as
    /// [`Engine::list_give`] does.
    pub fn list_assign(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        given: &Value,
    ) -> Result<(), EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let entries: Vec<Value> = match self.for_slot(obj, prop, given.clone()) {
            Value::List(l) => (*l).clone(),
            one => vec![one],
        };
        self.batch(|| {
            self.list_truncate(obj, prop, 0)?;
            for entry in entries {
                match entry {
                    Value::Object(o) if self.is_alive(o) => self.list_give(obj, prop, o)?,
                    Value::Null => self.list_append_null(obj, prop)?,
                    _ => {}
                }
            }
            Ok(())
        })
    }

    /// [`Engine::list_append`] for what a script or a declaration gives: an
    /// item that would go inside itself is warned about and left where it
    /// is, and whoever gave it goes on.
    // Qt 6.11: a refused `setParentItem` is a warning, not an exception,
    // and the entries after it still go in.
    pub fn list_give(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
    ) -> Result<(), EngineError> {
        self.warn_if_inside(item, self.list_append(obj, prop, item))
    }

    /// `placed`, what came of giving `item` a parent, with a refusal because
    /// that is the item or inside it warned about, for one who has more to
    /// place.
    pub fn warn_if_inside(
        &self,
        item: ObjectId,
        placed: Result<(), EngineError>,
    ) -> Result<(), EngineError> {
        match placed {
            Err(err @ EngineError::InsideItself) => {
                self.warn(format!(
                    "{}Cannot set parent: {err}",
                    self.declared_at(item).unwrap_or_default()
                ));
                Ok(())
            }
            r => r,
        }
    }

    /// Whether [`Engine::list_insert`] can put an item of the list property
    /// `prop` of `obj` before another.
    pub(crate) fn list_takes_insert(&self, obj: ObjectId, prop: PropIndex) -> bool {
        let (obj, prop) = self.redirect(obj, prop);
        let store = self.inner.store.borrow();
        store
            .objects
            .get(obj)
            .and_then(|h| h.meta.property(prop))
            .is_some_and(|p| {
                p.is_list()
                    && !p.is_fixed()
                    && (p.list_insert().is_some() || p.list_append().is_none())
            })
    }

    /// Appends without the hook: what a hook calls to store the item in
    /// the list it routes to. The list is changed where it is, so the cost
    /// does not grow with its length. A list of placed children
    /// ([`PropertyFlags::PLACED`]) takes only an object whose visual parent
    /// `obj` already is, any other what [`Engine::list_append`] says.
    pub fn list_push(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
    ) -> Result<(), EngineError> {
        let Some(entry) = self.list_entry_put(obj, prop, "append", item)? else {
            return Ok(());
        };
        self.list_edit(obj, prop, &|items| {
            room::push(items, entry.clone());
        })
    }

    /// Puts `item` right before `anchor`, which is looked for from the end
    /// of the list. `false`, and no change, when `anchor` is not in it. It
    /// takes the objects [`Engine::list_push`] takes, and is done with one
    /// that is warned about and left out.
    pub fn list_insert_before(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
        anchor: ObjectId,
    ) -> Result<bool, EngineError> {
        // The clone of the list is gone before the edit, which would
        // otherwise have to copy what the clone still shares.
        let at = match self.untrack(|| self.read(obj, prop)) {
            Value::List(l) => l.iter().rposition(|v| v.as_object() == Some(anchor)),
            _ => None,
        };
        let Some(at) = at else {
            return Ok(false);
        };
        let Some(entry) = self.list_entry_put(obj, prop, "insert", item)? else {
            return Ok(true);
        };
        self.list_edit(obj, prop, &|items| {
            items.insert(at.min(items.len()), entry.clone());
        })?;
        Ok(true)
    }

    /// Takes `item` out, looking for it from the end of the list. `false`,
    /// and no change, when it is not in it.
    pub fn list_remove(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
    ) -> Result<bool, EngineError> {
        let at = match self.untrack(|| self.read(obj, prop)) {
            Value::List(l) => l.iter().rposition(|v| v.as_object() == Some(item)),
            _ => None,
        };
        let Some(at) = at else {
            return Ok(false);
        };
        self.list_edit(obj, prop, &|items| {
            if items.get(at).and_then(Value::as_object) == Some(item) {
                items.remove(at);
            }
        })?;
        Ok(true)
    }

    /// Takes `item` out wherever it is in the list, in one change.
    /// `false`, and no change, when it is not in it.
    pub fn list_remove_all(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
    ) -> Result<bool, EngineError> {
        let is = |v: &Value| v.as_object() == Some(item);
        let there = match self.untrack(|| self.read(obj, prop)) {
            Value::List(l) => l.iter().rev().any(is),
            _ => false,
        };
        if there {
            self.list_edit(obj, prop, &|items| items.retain(|v| !is(v)))?;
        }
        Ok(there)
    }

    /// Changes a list property through `edit`, which must change it.
    ///
    /// The list has two holders at most, the object's field and the
    /// property's node in the graph, and they share one allocation. The
    /// edit is made in that allocation whenever nothing else (a reader
    /// that kept the value) shares it; only then is it copied.
    pub(crate) fn list_edit(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        edit: &dyn Fn(&mut Vec<Value>),
    ) -> Result<(), EngineError> {
        let (obj, prop) = self.redirect(obj, prop);
        let quiet = {
            let store = self.inner.store.borrow();
            store
                .objects
                .get(obj)
                .and_then(|h| h.meta.property(prop))
                .is_some_and(|p| p.notify.is_none())
        };
        let apply = |v: &mut Value| match v {
            Value::List(l) => edit(Arc::make_mut(l)),
            other => {
                let mut items = Vec::new();
                edit(&mut items);
                *other = Value::list(items);
            }
        };
        let node = {
            let mut store = self.inner.store.borrow_mut();
            let h = store
                .objects
                .get_mut(obj)
                .ok_or_else(|| EngineError::dead(obj))?;
            let node = match h.node(prop) {
                None if h.read_without_node(prop) || self.is_journaled() => {
                    // A reader follows it, or the change is the graph's to
                    // journal: the edit goes through a node.
                    drop(store);
                    self.ensure_node(obj, prop)?;
                    return self.list_edit(obj, prop, edit);
                }
                n => n,
            };
            let Some(slot) = list_slot(h, prop) else {
                // Not a list kept where the engine can reach it.
                drop(store);
                return self.list_edit_whole(obj, prop, edit);
            };
            match node {
                // Nobody observes it: the field is the only copy.
                None => {
                    slot.edit(&apply);
                    h.mark_assigned(prop);
                    let change = crate::engine::change_hook(h, prop);
                    drop(store);
                    self.tell_change(obj, prop, change);
                    return Ok(());
                }
                // The node's is the one that is edited; the field lets go
                // of its share first, so that there is one holder.
                Some(n) => {
                    slot.put(Value::List(Arc::default()));
                    n
                }
            }
        };
        let g = &self.inner.graph;
        // Batched so effects run after the field has the list again.
        let done = g.batch(|| -> Result<bool, EngineError> {
            let done = if quiet {
                g.modify_quietly(node, |v| apply(v))?
            } else {
                g.modify(node, |v| apply(v))?
            };
            if done && let Some(cur) = g.peek(node) {
                let mut store = self.inner.store.borrow_mut();
                if let Some(slot) = store.objects.get_mut(obj).and_then(|h| list_slot(h, prop)) {
                    slot.put(cur);
                }
            }
            Ok(done)
        })?;
        if done {
            if quiet {
                let change = {
                    let store = self.inner.store.borrow();
                    store
                        .objects
                        .get(obj)
                        .and_then(|h| crate::engine::change_hook(h, prop))
                };
                self.tell_change(obj, prop, change);
            }
            return Ok(());
        }
        // Bound, overridden or dirty: the usual write decides what the new
        // list means for that, and fills the field again.
        self.list_edit_whole(obj, prop, edit)
    }

    /// [`Engine::list_edit`] the long way: a new list, written.
    fn list_edit_whole(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        edit: &dyn Fn(&mut Vec<Value>),
    ) -> Result<(), EngineError> {
        let mut items = self.list_items(obj, prop);
        edit(&mut items);
        self.write_internal(obj, prop, Value::list(items), WriteKind::Initial)
    }

    /// Appends to the type's default property.
    pub(crate) fn list_append_default(
        &self,
        obj: ObjectId,
        item: ObjectId,
    ) -> Result<(), EngineError> {
        let prop = self.default_property(obj)?;
        self.list_append(obj, prop, item)
    }

    /// The default property's index.
    pub fn default_property(&self, obj: ObjectId) -> Result<PropIndex, EngineError> {
        let store = self.inner.store.borrow();
        let h = store
            .objects
            .get(obj)
            .ok_or_else(|| EngineError::dead(obj))?;
        if let Some(p) = h.meta.default_property_index() {
            return Ok(p);
        }
        Err(EngineError::UnknownProperty {
            ty: h.meta.name.to_string(),
            // The name a type gives that it does not have, else none.
            name: h
                .meta
                .default_property()
                .map_or_else(|| "default property".into(), |n| n.to_string()),
        })
    }

    /// Number of items (`list.length`). Tracked.
    pub fn list_count(&self, obj: ObjectId, prop: PropIndex) -> usize {
        match self.read(obj, prop) {
            Value::List(l) => l.len(),
            _ => 0,
        }
    }

    /// The item at `i`. Tracked.
    pub fn list_at(&self, obj: ObjectId, prop: PropIndex, i: usize) -> Option<ObjectId> {
        match self.read(obj, prop) {
            Value::List(l) => l.get(i).and_then(Value::as_object),
            _ => None,
        }
    }

    /// Empties the list. The items are not destroyed.
    pub fn list_clear(&self, obj: ObjectId, prop: PropIndex) -> Result<(), EngineError> {
        self.write_internal(obj, prop, Value::list(Vec::new()), WriteKind::Initial)
    }

    fn list_items(&self, obj: ObjectId, prop: PropIndex) -> Vec<Value> {
        match self.untrack(|| self.read(obj, prop)) {
            Value::List(l) => (*l).clone(),
            _ => Vec::new(),
        }
    }
}

/// Where an object keeps a list property's items.
enum ListSlot<'a> {
    /// A native field.
    Field(&'a mut LjosList),
    /// A property declared in QML.
    Dynamic(&'a mut Value),
}

impl ListSlot<'_> {
    fn edit(self, apply: &dyn Fn(&mut Value)) {
        match self {
            ListSlot::Field(list) => {
                let mut v = Value::List(core::mem::take(list).0);
                apply(&mut v);
                if let Value::List(l) = v {
                    list.0 = l;
                }
            }
            ListSlot::Dynamic(v) => apply(v),
        }
    }

    /// Stores a list the engine made: objects and the `null`s its property
    /// has, which is why a field takes it as it is.
    fn put(self, v: Value) {
        match self {
            ListSlot::Field(list) => {
                if let Value::List(l) = v {
                    list.0 = l;
                }
            }
            ListSlot::Dynamic(slot) => *slot = v,
        }
    }
}

/// The entries the list property `prop` holds, where they are held.
pub(crate) fn held_entries(h: &mut ObjectHeader, prop: PropIndex) -> Option<&[Value]> {
    match list_slot(h, prop)? {
        ListSlot::Field(list) => Some(list.0.as_slice()),
        ListSlot::Dynamic(Value::List(items)) => Some(items.as_slice()),
        ListSlot::Dynamic(_) => None,
    }
}

/// Whether `v` is written whole to a list of placed children.
pub(crate) fn is_placed(h: &ObjectHeader, prop: PropIndex, v: &Value) -> bool {
    matches!(v, Value::List(_))
        && h.meta
            .property(prop)
            .is_some_and(|p| p.flags.contains(PropertyFlags::PLACED))
}

/// `v` without the entries that are not visual children of `obj`, as Qt
/// drops what a list property cannot hold. The usual list has none.
pub(crate) fn only_placed(store: &Store, obj: ObjectId, v: Value) -> Value {
    let placed = |v: &Value| v.as_object().is_some_and(|o| store.is_child(obj, o));
    match v {
        Value::List(l) if !l.iter().all(placed) => {
            Value::list(l.iter().filter(|v| placed(v)).cloned().collect())
        }
        v => v,
    }
}

fn list_slot(h: &mut ObjectHeader, prop: PropIndex) -> Option<ListSlot<'_>> {
    let p = h.meta.property(prop)?;
    if !p.is_list() {
        return None;
    }
    match (p.access, p.list_field()) {
        (PropertyAccess::Field { owner, .. }, Some(field)) => {
            find_native_mut(&mut *h.native, owner).map(|o| ListSlot::Field(field(o)))
        }
        (PropertyAccess::Dynamic { slot }, _) => {
            h.dynamic.get_mut(slot as usize).map(ListSlot::Dynamic)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_list_is_a_change_over_another_but_nothing_is_none_over_nothing() {
        let (given, nothing) = (LjosList::new().to_value(), LjosList::nothing().to_value());
        assert!(!given.change_equals(&given));
        assert!(!given.change_equals(&nothing) && !nothing.change_equals(&given));
        assert!(nothing.change_equals(&nothing));
        let read = LjosList::from_value(&nothing).expect("a list");
        assert!(read.to_value().change_equals(&nothing));
    }

    /// An item's half-dozen list properties start empty without a list
    /// made for each.
    #[test]
    fn empty_lists_share_one_allocation_until_written() {
        let (Value::List(a), Value::List(b)) =
            (LjosList::new().to_value(), LjosList::default().to_value())
        else {
            panic!("a list reads as a list");
        };
        assert!(Arc::ptr_eq(&a, &b));
        let mut c = LjosList::new();
        ListSlot::Field(&mut c).edit(&|v| {
            if let Value::List(l) = v {
                Arc::make_mut(l).push(Value::Int(1));
            }
        });
        assert_eq!(c.len(), 1);
        assert!(
            LjosList::new().is_empty(),
            "the shared empty list stays empty"
        );
    }
}
