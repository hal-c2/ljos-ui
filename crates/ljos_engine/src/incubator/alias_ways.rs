//! An alias through an object that a property holds:
//! `property alias open: panel.sub.open`.
//!
//! `panel` is an id and its object is there from the start, but `sub` is a
//! property: the file that declares it gives it an object, the file that
//! uses the component may give it another, a binding or a script one more.
//! Such an alias keeps the way it goes and walks it each time it is read or
//! written, so it stands for a property of whatever object the way leads to
//! then. An alias no such property is on the way of is joined to its target
//! once, as its object is made.
//!
//! What a file gives such an alias (`Panel { open: 9 }`) waits until every
//! object of the creation has what its file gives it
//! ([`Engine::apply_by_way`]): only then is the way there to go.
//!
//! What a file gives an alias it declares itself waits too, whatever the
//! alias leads to, but only until the objects written in the alias's own
//! object have what the file gives them ([`Engine::apply_own_aliases`]).

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_ir::{Members, PropertyDecl, SourceSpan, Text};
use ljos_reactive::{NodeId, OverrideId};

use super::{Creation, Instance, Unit, ValueFields, whole_binding};
use crate::Provenance;
use crate::atom::Atom;
use crate::collections::FxHashMap;
use crate::engine::{Engine, Tracking};
use crate::error::EngineError;
use crate::ids::{ObjectId, PropIndex, PropKey};
use crate::meta::PropertyFlags;
use crate::object::{AliasTarget, AliasTo};
use crate::types::TypeTag;
use crate::value::Value;

/// The way an alias goes: from `object` through the properties `path`
/// names to the member `name`. By name, as an edit of the file that
/// declares one of them may move it, and as the file of the alias means
/// each: a file made from it may declare another property of the name.
pub(crate) struct AliasWay {
    /// The instance whose file the alias is written in.
    inst: Rc<Instance>,
    object: ObjectId,
    path: Box<[Text]>,
    name: Text,
}

impl AliasWay {
    pub(crate) fn bytes(&self) -> usize {
        size_of::<Self>()
            + size_of_val(&*self.path)
            + self.path.iter().map(|s| s.len()).sum::<usize>()
            + self.name.len()
    }
}

/// The ways of an engine's aliases. Not made until an alias goes by one, or
/// a reload wires one anew: until then nobody asks.
#[derive(Default)]
pub(crate) struct Ways {
    /// Those being walked, innermost last. One that comes back to itself
    /// leads nowhere.
    walked: RefCell<Vec<*const AliasWay>>,
    /// How many are being read, one inside another.
    reads: Cell<u32>,
    /// What a state, a `Binding` or an agent holds through the aliases of
    /// an object that go by a way, and where: the way may lead elsewhere by
    /// the time it lets go, and what it changed is what it has to restore.
    /// By the object and not the alias, which a reload may wire to a fixed
    /// place or to another way meanwhile; and here, as hardly any object
    /// has some.
    held: RefCell<FxHashMap<ObjectId, Vec<HeldLayer>>>,
    /// The layers on the places aliases stood for when a reload wired them
    /// anew: one held through such an alias is taken off there. Nobody
    /// notes the layers of an alias that stands for a fixed place, so this
    /// has all there were, whoever put them there.
    left: RefCell<Vec<HeldLayer>>,
}

/// A layer held through an alias, and the property it is on.
type HeldLayer = (OverrideId, ObjectId, PropIndex);

impl Ways {
    /// Forgets what is held through the aliases of objects destroyed, and
    /// what was on them.
    pub(crate) fn forget(&self, gone: &[ObjectId]) {
        let mut left = self.left.borrow_mut();
        if !left.is_empty() {
            left.retain(|(_, on, _)| !gone.contains(on));
        }
        drop(left);
        let mut held = self.held.borrow_mut();
        if held.is_empty() {
            return;
        }
        for obj in gone {
            held.remove(obj);
        }
        // What a layer was on may go while the alias's object stays.
        held.retain(|_, layers| {
            layers.retain(|(_, on, _)| !gone.contains(on));
            !layers.is_empty()
        });
    }

    fn take_held(&self, obj: ObjectId, id: OverrideId) -> Option<(ObjectId, PropIndex)> {
        let mut held = self.held.borrow_mut();
        let layers = held.get_mut(&obj)?;
        let at = layers.iter().position(|l| l.0 == id)?;
        let (_, on, prop) = layers.swap_remove(at);
        if layers.is_empty() {
            held.remove(&obj);
        }
        Some((on, prop))
    }
}

/// How many aliases may lead to one another before a read gives up, as
/// [`Engine::redirect`] does.
const MOST: u32 = 32;

/// Takes the way walked last off [`Ways::walked`], also on unwind.
struct Walked<'a>(&'a Ways);

impl Drop for Walked<'_> {
    fn drop(&mut self) {
        self.0.walked.borrow_mut().pop();
    }
}

/// Counts a read in [`Ways::reads`] down when dropped, also on unwind.
struct Reads<'a>(&'a Ways);

impl Drop for Reads<'_> {
    fn drop(&mut self) {
        self.0.reads.set(self.0.reads.get() - 1);
    }
}

/// An alias of the creation that goes by a way, and where it is written:
/// told of once everything is given, if the way leads to nothing there is.
pub(super) struct DeclaredWay {
    pub(super) inst: Rc<Instance>,
    pub(super) obj: ObjectId,
    pub(super) prop: PropIndex,
    pub(super) at: SourceSpan,
}

/// Some of a declaration's members, those that go to an alias by a way or
/// to one of the file's own: the places of each kind in [`Members`].
#[derive(Clone, Default)]
pub(super) struct Places {
    assignments: Vec<usize>,
    objects: Vec<usize>,
    handlers: Vec<usize>,
    bindings: Vec<usize>,
}

impl Places {
    fn each(&mut self) -> [&mut Vec<usize>; 4] {
        [
            &mut self.assignments,
            &mut self.objects,
            &mut self.handlers,
            &mut self.bindings,
        ]
    }

    fn leave_out(&mut self, other: &Self) {
        let mut other = other.clone();
        for (mine, theirs) in self.each().into_iter().zip(other.each()) {
            mine.retain(|k| !theirs.contains(k));
        }
    }

    /// These and the `other` ones.
    fn and(mut self, other: &Self) -> Self {
        let mut other = other.clone();
        for (mine, theirs) in self.each().into_iter().zip(other.each()) {
            mine.append(theirs);
        }
        self
    }

    fn is_empty(&self) -> bool {
        self.assignments.is_empty()
            && self.objects.is_empty()
            && self.handlers.is_empty()
            && self.bindings.is_empty()
    }

    /// Those of `m` that give a property `given` holds of a value, and the
    /// handlers of a signal it holds of `heard`.
    fn of(m: &Members, given: impl Fn(&str) -> bool, heard: impl Fn(&str) -> bool) -> Self {
        fn at<'n>(names: impl Iterator<Item = &'n Text>, is: impl Fn(&str) -> bool) -> Vec<usize> {
            names
                .enumerate()
                .filter(|(_, name)| is(name))
                .map(|(k, _)| k)
                .collect()
        }
        Places {
            assignments: at(m.assignments.iter().map(|a| &a.name), &given),
            objects: at(m.objects.iter().map(|o| &o.name), &given),
            handlers: at(m.handlers.iter().map(|h| &h.signal), heard),
            bindings: at(m.bindings.iter().map(|b| &b.name), &given),
        }
    }

    /// All of `m`.
    fn all(m: &Members) -> Self {
        Places {
            assignments: (0..m.assignments.len()).collect(),
            objects: (0..m.objects.len()).collect(),
            handlers: (0..m.handlers.len()).collect(),
            bindings: (0..m.bindings.len()).collect(),
        }
    }
}

/// Which of a declaration's members [`Engine::apply_members`] applies.
#[derive(Clone, Copy)]
pub(super) enum Pick<'a> {
    All,
    /// All but the fields of values
    /// ([`Engine::apply_value_members`] gives those).
    NoFields(&'a ValueFields),
    /// All but these, which wait.
    Without(&'a Places),
    /// Of these, the handlers.
    HandlersOf(&'a Places),
    /// Of these, the rest.
    GivenOf(&'a Places),
}

impl Pick<'_> {
    pub(super) fn assignment(self, k: usize) -> bool {
        match self {
            Pick::All => true,
            Pick::NoFields(f) => !f.assignments.contains(&k),
            Pick::Without(w) => !w.assignments.contains(&k),
            Pick::HandlersOf(_) => false,
            Pick::GivenOf(w) => w.assignments.contains(&k),
        }
    }

    pub(super) fn object(self, k: usize) -> bool {
        match self {
            Pick::All | Pick::NoFields(_) => true,
            Pick::Without(w) => !w.objects.contains(&k),
            Pick::HandlersOf(_) => false,
            Pick::GivenOf(w) => w.objects.contains(&k),
        }
    }

    pub(super) fn handler(self, k: usize) -> bool {
        match self {
            Pick::All | Pick::NoFields(_) => true,
            Pick::Without(w) => !w.handlers.contains(&k),
            Pick::HandlersOf(w) => w.handlers.contains(&k),
            Pick::GivenOf(_) => false,
        }
    }

    pub(super) fn binding(self, k: usize) -> bool {
        match self {
            Pick::All => true,
            Pick::NoFields(f) => !f.bindings.contains(&k),
            Pick::Without(w) => !w.bindings.contains(&k),
            Pick::HandlersOf(_) => false,
            Pick::GivenOf(w) => w.bindings.contains(&k),
        }
    }
}

/// What a unit of the creation gives an alias by a way, or one of its own.
pub(super) enum Later {
    /// Members of the object's own, or of its `group`-th group: all of
    /// them where the group itself is reached by the way, or is such an
    /// alias.
    Members {
        unit: usize,
        group: Option<usize>,
        whole: bool,
        places: Places,
    },
    /// The value source (`Type on alias {}`) that is this object.
    Source { unit: usize, child: usize },
    /// A child, where the default property is such an alias.
    Child {
        unit: usize,
        prop: PropIndex,
        child: ObjectId,
    },
}

/// The aliases a definition declares on an object, and what it gives them.
pub(super) struct OwnAliases<'a> {
    /// Its properties, or nothing if none is an alias.
    declared: &'a [PropertyDecl],
    given: Vec<Later>,
}

impl<'a> OwnAliases<'a> {
    pub(super) fn new(properties: &'a [PropertyDecl]) -> Self {
        let any = properties.iter().any(|p| p.alias.is_some());
        OwnAliases {
            declared: if any { properties } else { &[] },
            given: Vec::new(),
        }
    }

    fn has(&self, name: &str) -> bool {
        let mut declared = self.declared.iter();
        declared.any(|p| p.alias.is_some() && &*p.name == name)
    }
}

/// What an object of the creation gives the aliases its definition declares
/// on it.
pub(super) struct OwnLater {
    unit: usize,
    /// The last of the file's objects that is written in it.
    end: usize,
    given: Vec<Later>,
}

impl Engine {
    /// Where the way leads now: `None` while a property on it holds no
    /// object, an error where it leads to nothing there is. What it reads
    /// is tracked if the caller is.
    fn way_leads_to(&self, way: &Rc<AliasWay>) -> Result<Option<AliasTarget>, EngineError> {
        let ways = self.inner.ways.made();
        if ways.walked.borrow().contains(&Rc::as_ptr(way)) {
            return Ok(None);
        }
        ways.walked.borrow_mut().push(Rc::as_ptr(way));
        let _walked = Walked(ways);
        let mut cur = way.object;
        // The segments read so far that name no object yet: a group of
        // `cur`'s own.
        let mut group = String::new();
        // The first segment after `cur`.
        let mut rest = 0;
        for (i, seg) in way.path.iter().enumerate() {
            push_segment(&mut group, seg);
            let Ok(p) = self.property_from(Some(&way.inst), cur, &group) else {
                break;
            };
            if self.is_own_group(cur, p) {
                continue;
            }
            let mut held = self.held_object(cur, p)?;
            if held == Held::Nothing {
                self.untrack(|| self.make_when_reached(cur, &way.path[rest..=i]));
                held = self.held_object(cur, p)?;
            }
            match held {
                Held::Object(o) => cur = o,
                Held::Nothing => return Ok(None),
                // A value (`font`): its member is where the way ends.
                Held::Other => break,
            }
            group.clear();
            rest = i + 1;
        }
        self.place_at(&way.inst, cur, &way.path[rest..], &way.name)
            .map(Some)
    }

    fn held_object(&self, obj: ObjectId, prop: PropIndex) -> Result<Held, EngineError> {
        Ok(match self.try_read(obj, prop)? {
            Value::Object(o) if self.is_alive(o) => Held::Object(o),
            Value::Object(_) | Value::Null | Value::Undefined => Held::Nothing,
            _ => Held::Other,
        })
    }

    /// Whether `prop` is a group `obj` itself has (`anchors`), no alias of
    /// one.
    fn is_own_group(&self, obj: ObjectId, prop: PropIndex) -> bool {
        let f = self.property_flags(obj, prop);
        f.contains(PropertyFlags::GROUP) && !f.contains(PropertyFlags::ALIAS)
    }

    /// The property `name` of what `through` leads to from `target`, or
    /// the member of a value (`label.font.family`), as `inst`'s file means
    /// the names.
    pub(super) fn place_at(
        &self,
        inst: &Instance,
        target: ObjectId,
        through: &[Text],
        name: &str,
    ) -> Result<AliasTarget, EngineError> {
        let e = match self.member_target(Some(inst), target, through, name) {
            Ok(t) => {
                return Ok(AliasTarget {
                    object: t.obj,
                    prop: Some(t.prop),
                    member: None,
                });
            }
            Err(e) => e,
        };
        match self.value_target(Some(inst), target, through) {
            Some((t, ty)) if Value::shows_member(&ty, name) => Ok(AliasTarget {
                object: t.obj,
                prop: Some(t.prop),
                member: Some(Atom::new(Value::member_key(&ty, name))),
            }),
            _ => Err(e),
        }
    }

    /// Whether an alias of `inst`'s file through `through` from `target`
    /// has to find its way each time: a property that may come to hold
    /// another object, or that holds none yet, is on it.
    pub(super) fn finds_its_way(
        &self,
        inst: &Instance,
        target: ObjectId,
        through: &[Text],
    ) -> bool {
        let mut cur = target;
        let mut group = String::new();
        for seg in through {
            push_segment(&mut group, seg);
            let Ok(p) = self.property_from(Some(inst), cur, &group) else {
                return false;
            };
            if self.is_own_group(cur, p) {
                continue;
            }
            let mut at = (cur, p);
            if self.property_flags(cur, p).contains(PropertyFlags::ALIAS) {
                match self.alias_to(cur, p) {
                    // Declared further on in the file.
                    None => return true,
                    Some(AliasTo::Place(AliasTarget {
                        object, prop: None, ..
                    })) => {
                        cur = object;
                        group.clear();
                        continue;
                    }
                    _ if self.alias_way(cur, p).is_some() => return true,
                    Some(_) => at = self.redirect(cur, p),
                }
                if self
                    .property_flags(at.0, at.1)
                    .contains(PropertyFlags::ALIAS)
                {
                    return true;
                }
            }
            let Some(info) = self.meta_of(at.0).and_then(|m| {
                m.property(at.1)
                    .map(|p| (p.ty.clone(), p.flags, p.name.clone()))
            }) else {
                return false;
            };
            let (ty, flags, name) = info;
            if flags.contains(PropertyFlags::GROUP) {
                // An alias of a whole group: on from the group it names.
                cur = at.0;
                group.clear();
                group.push_str(&name);
                continue;
            }
            if !matches!(ty, TypeTag::Object(_)) {
                return false;
            }
            if !flags.contains(PropertyFlags::CONSTANT) {
                return true;
            }
            match self.untrack(|| self.read(at.0, at.1)).as_object() {
                Some(o) => cur = o,
                None => return true,
            }
            group.clear();
        }
        false
    }

    /// Lets the alias `prop` of `obj`, written in `inst`'s file, find its
    /// way from `target` through `through` to `name`.
    pub(super) fn set_alias_way(
        &self,
        inst: &Rc<Instance>,
        (obj, prop): (ObjectId, PropIndex),
        target: ObjectId,
        through: &[Text],
        name: &Text,
    ) -> Result<(), EngineError> {
        self.inner.ways.made();
        let way = Rc::new(AliasWay {
            inst: inst.clone(),
            object: target,
            path: through.into(),
            name: name.clone(),
        });
        self.set_alias_to(obj, prop, AliasTo::Way(way))
    }

    fn alias_to(&self, obj: ObjectId, prop: PropIndex) -> Option<AliasTo> {
        self.inner.store.borrow().objects.get(obj)?.alias(prop)
    }

    /// Where the alias `prop` of `obj` leads, one step on. `None` for what
    /// is no alias, and for one that leads nowhere now. Not tracked.
    pub(crate) fn alias_target(&self, obj: ObjectId, prop: PropIndex) -> Option<AliasTarget> {
        self.alias_leads_to(self.alias_to(obj, prop)?)
    }

    /// [`Engine::alias_target`] of what is known already.
    pub(crate) fn alias_leads_to(&self, to: AliasTo) -> Option<AliasTarget> {
        match to {
            AliasTo::Place(t) => Some(t),
            AliasTo::Way(way) => self.untrack(|| self.way_leads_to(&way)).ok()?,
        }
    }

    /// The way `prop` of `obj` goes by: its own, or that of the alias it
    /// is an alias of.
    pub(crate) fn alias_way(&self, obj: ObjectId, prop: PropIndex) -> Option<Rc<AliasWay>> {
        self.inner.ways.get()?;
        let mut cur = (obj, prop);
        for _ in 0..MOST {
            match self.alias_to(cur.0, cur.1)? {
                AliasTo::Way(way) => return Some(way),
                AliasTo::Place(AliasTarget {
                    object,
                    prop: Some(p),
                    member: None,
                }) => cur = (object, p),
                AliasTo::Place(_) => return None,
            }
        }
        None
    }

    /// What the property the way leads to reads: `undefined` while it
    /// leads nowhere. Tracked if the caller is, the way as well as its end.
    pub(crate) fn read_way(&self, way: Rc<AliasWay>) -> Result<Value, EngineError> {
        let ways = self.inner.ways.made();
        if ways.reads.get() >= MOST {
            return Ok(Value::Undefined);
        }
        ways.reads.set(ways.reads.get() + 1);
        let _reads = Reads(ways);
        let mut way = way;
        for _ in 0..MOST {
            let Ok(Some(t)) = self.way_leads_to(&way) else {
                return Ok(Value::Undefined);
            };
            let Some(p) = t.prop else {
                return Ok(Value::Object(t.object));
            };
            if let Some(m) = t.member {
                let whole = self.try_read(t.object, p)?;
                return Ok(whole.member(&m).unwrap_or_default());
            }
            match self.alias_way(t.object, p) {
                Some(next) => way = next,
                None => return self.try_read(t.object, p),
            }
        }
        Ok(Value::Undefined)
    }

    /// An error where `prop` of `obj`, to which [`Engine::redirect`] led,
    /// is an alias still: its way leads nowhere now, so there is nothing
    /// to give a value.
    pub(crate) fn check_way(&self, obj: ObjectId, prop: PropIndex) -> Result<(), EngineError> {
        let Some(way) = self.alias_way(obj, prop) else {
            return Ok(());
        };
        self.untrack(|| self.way_leads_to(&way))?;
        Err(EngineError::NothingHeld {
            name: self.describe(obj, prop).1.to_string(),
            through: way.path.join("."),
        })
    }

    /// The node to watch for a change of `prop`: that of the property that
    /// holds the value or, for an alias by a way, one of the alias's own,
    /// which hears of another object on the way too.
    ///
    /// Qt 6.12.1 tells nobody when the object on the way is replaced: a
    /// binding on such an alias goes on showing what the old one had.
    ///
    /// `unrun` is for a handler of the object being made: a binding on the
    /// property the way leads to that has yet to run is not run here, so
    /// that the value it gives is a change to the alias too.
    pub(crate) fn watched_node(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        unrun: bool,
    ) -> Result<NodeId, EngineError> {
        if self.alias_way(obj, prop).is_none() {
            return self.ensure_node(obj, prop);
        }
        let g = &self.inner.graph;
        let there = {
            let store = self.inner.store.borrow();
            let h = store.objects.get(obj);
            h.ok_or_else(|| EngineError::dead(obj))?.node(prop)
        };
        if let Some(n) = there.filter(|n| g.is_bound(*n)) {
            return Ok(n);
        }
        let before = unrun.then(|| self.before_its_binding(obj, prop)).flatten();
        let now = before.unwrap_or_else(|| self.untrack(|| self.read(obj, prop)));
        let n = match there {
            Some(n) => n,
            None => {
                let scope = self.ensure_scope(obj)?;
                let n = g.property_with(scope, now.clone(), Provenance::Default)?;
                let mut store = self.inner.store.borrow_mut();
                store.node_keys.insert(n, PropKey { object: obj, prop });
                store.objects[obj].set_node(prop, n);
                n
            }
        };
        let weak = Rc::downgrade(&self.inner);
        let mut last = now;
        g.bind(n, move |_| {
            if let Some(inner) = weak.upgrade() {
                let e = Engine::from_inner(inner);
                if !e.destruction_told(obj) {
                    let _t = Tracking::enter(&e.inner.tracking);
                    last = e.read(obj, prop);
                }
            }
            last.clone()
        })?;
        // A handler of the alias may write it again: that is no loop of
        // this binding, which nobody wrote.
        g.mark_following(n)?;
        Ok(n)
    }

    /// The value the property that the alias `prop` of `obj` leads to has
    /// until its binding runs, if that has yet to: as the alias reads it,
    /// so the member where it leads to one (`property alias px: leaf.p.x`).
    fn before_its_binding(&self, obj: ObjectId, prop: PropIndex) -> Option<Value> {
        let mut cur = (obj, prop);
        let mut members = Vec::new();
        for _ in 0..MOST {
            let Some(AliasTarget {
                object,
                prop: Some(p),
                member,
            }) = self.alias_target(cur.0, cur.1)
            else {
                break;
            };
            members.extend(member);
            cur = (object, p);
        }
        let n = self.inner.store.borrow().objects.get(cur.0)?.node(cur.1)?;
        let g = &self.inner.graph;
        let whole = g.binding_due(n).then(|| g.peek(n)).flatten()?;
        // The alias next to the property names the outermost member.
        let member = |v: Value, m: &Atom| v.member(m).unwrap_or_default();
        Some(members.iter().rev().fold(whole, member))
    }

    /// Notes that the layer `id`, put on `prop` of `obj`, is on `on`.
    pub(crate) fn note_layer(
        &self,
        (obj, prop): (ObjectId, PropIndex),
        id: OverrideId,
        on: (ObjectId, PropIndex),
    ) {
        if self.alias_way(obj, prop).is_none() {
            return;
        }
        let mut held = self.inner.ways.made().held.borrow_mut();
        held.entry(obj).or_default().push((id, on.0, on.1));
    }

    /// Notes the layers on what the alias `prop` of `obj` stands for, which
    /// a reload is about to wire anew.
    pub(super) fn note_left_layers(&self, obj: ObjectId, prop: PropIndex) {
        let (on, prop) = self.redirect(obj, prop);
        let node = {
            let store = self.inner.store.borrow();
            store.objects.get(on).and_then(|h| h.node(prop))
        };
        let Some(n) = node else {
            return;
        };
        for id in self.inner.graph.override_ids(n) {
            let mut left = self.inner.ways.made().left.borrow_mut();
            if left.iter().all(|l| l.0 != id) {
                left.push((id, on, prop));
            }
        }
    }

    /// The property the layer `id`, put on `prop` of `obj`, is on. It is
    /// being taken off, and forgotten here.
    pub(crate) fn layer_place(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        id: OverrideId,
    ) -> (ObjectId, PropIndex) {
        self.take_layer(obj, id)
            .unwrap_or_else(|| self.redirect(obj, prop))
    }

    /// Where the layer `id` is, if it is held through an alias of `obj`
    /// that went by a way then, or one was wired anew since; it is held no
    /// more.
    fn take_layer(&self, obj: ObjectId, id: OverrideId) -> Option<(ObjectId, PropIndex)> {
        let ways = self.inner.ways.get()?;
        let left = {
            let mut left = ways.left.borrow_mut();
            let at = left.iter().position(|l| l.0 == id);
            at.map(|at| left.swap_remove(at))
        };
        let noted = ways.take_held(obj, id);
        noted.or(left.map(|(_, on, prop)| (on, prop)))
    }

    // ------------------------------------------------------- the creation

    /// Whether the member `name` of the group `path` of `obj`, as `inst`'s
    /// file means them, is an alias by a way, or is reached through one.
    fn goes_by_way(&self, inst: &Instance, obj: ObjectId, path: &[Text], name: &str) -> bool {
        let mut cur = obj;
        let mut group = String::new();
        for (i, seg) in path.iter().map(|s| &**s).chain([name]).enumerate() {
            push_segment(&mut group, seg);
            let Ok(p) = self.property_from(Some(inst), cur, &group) else {
                return false;
            };
            if self.alias_way(cur, p).is_some() {
                return true;
            }
            if i == path.len() {
                return false;
            }
            if self.is_own_group(cur, p) {
                continue;
            }
            // A binding is run for what may hold an object only.
            let (o, op) = self.redirect(cur, p);
            let holds = self.property_flags(cur, p).contains(PropertyFlags::ALIAS)
                || self.meta_of(o).is_some_and(|m| {
                    m.property(op)
                        .is_some_and(|p| matches!(p.ty, TypeTag::Object(_) | TypeTag::Var))
                });
            let held = holds.then(|| self.untrack(|| self.read(cur, p)));
            match held.and_then(|v| v.as_object()) {
                Some(o) => cur = o,
                None => return false,
            }
            group.clear();
        }
        false
    }

    /// What of `m`, the members `inst`'s file gives the group `path` of
    /// `obj`, goes to an alias by a way.
    fn members_by_way(&self, inst: &Instance, obj: ObjectId, m: &Members, path: &[Text]) -> Places {
        let given = |name: &str| self.goes_by_way(inst, obj, path, name);
        let heard = |signal: &str| {
            if let Some((name, through)) = path.split_last()
                && self.goes_by_way(inst, obj, through, name)
            {
                return true;
            }
            let Some(at) = self.object_at_path(Some(inst), obj, path) else {
                return false;
            };
            let changes = self.handled_signal(inst, at, signal).ok().and_then(|s| {
                let meta = self.meta_of(at)?;
                meta.notifies(s)
            });
            changes.is_some_and(|p| self.alias_way(at, p).is_some())
        };
        Places::of(m, given, heard)
    }

    /// Of the members `m` of object `unit`, `id` of `inst`, or of its
    /// `group`, what waits: for the ways, or for the rest of the file where
    /// it goes to one of `own`, the aliases the object declares. `None`
    /// where nothing does. `path` is the group's.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn wait_for_aliases(
        &self,
        cr: &mut Creation,
        unit: usize,
        inst: &Instance,
        id: ObjectId,
        m: &Members,
        group: Option<(usize, &[Text])>,
        own: &mut OwnAliases<'_>,
    ) -> Waits {
        let ways = self.wait_for_ways(cr, unit, inst, id, m, group);
        if own.declared.is_empty() || matches!(ways, Waits::All) {
            return ways;
        }
        let whole = group.is_some() && matches!(ways, Waits::None);
        let mut places = match group {
            Some((_, path)) if own.has(&path[0]) => Places::all(m),
            Some(_) => return ways,
            None => Places::of(
                m,
                |name| own.has(name),
                |signal| signal.strip_suffix("Changed").is_some_and(|p| own.has(p)),
            ),
        };
        if let Waits::Some(by_way) = &ways {
            places.leave_out(by_way);
        }
        if places.is_empty() {
            return ways;
        }
        let now = match ways {
            _ if whole => Waits::All,
            Waits::Some(by_way) => Waits::Some(by_way.and(&places)),
            _ => Waits::Some(places.clone()),
        };
        own.given.push(Later::Members {
            unit,
            group: group.map(|g| g.0),
            whole,
            places,
        });
        now
    }

    /// Of the members `m` of object `unit`, `id` of `inst`, or of its
    /// `group`, what waits for the ways; `None` where nothing does. `path`
    /// is the group's.
    fn wait_for_ways(
        &self,
        cr: &mut Creation,
        unit: usize,
        inst: &Instance,
        id: ObjectId,
        m: &Members,
        group: Option<(usize, &[Text])>,
    ) -> Waits {
        if cr.ways.is_empty() {
            return Waits::None;
        }
        let path = group.map_or(&[][..], |g| g.1);
        let whole = path
            .split_last()
            .is_some_and(|(name, through)| self.goes_by_way(inst, id, through, name));
        let by_way = match whole {
            true => Places::all(m),
            false => self.members_by_way(inst, id, m, path),
        };
        if by_way.is_empty() {
            return Waits::None;
        }
        let waits = match whole {
            true => Waits::All,
            false => Waits::Some(by_way.clone()),
        };
        cr.later.push(Later::Members {
            unit,
            group: group.map(|g| g.0),
            whole,
            places: by_way,
        });
        waits
    }

    /// Leaves the value source `child` of object `unit`, `id` of `inst`,
    /// for later if it is on an alias by a way.
    pub(super) fn source_waits(
        &self,
        cr: &mut Creation,
        unit: usize,
        inst: &Instance,
        id: ObjectId,
        on: &[Text],
        child: usize,
    ) -> bool {
        let waits = !cr.ways.is_empty()
            && on
                .split_last()
                .is_some_and(|(name, through)| self.goes_by_way(inst, id, through, name));
        if waits {
            cr.later.push(Later::Source { unit, child });
        }
        waits
    }

    /// Leaves `child`, of object `unit`, `id`, for later if its default
    /// property `prop` is an alias by a way.
    pub(super) fn child_waits(
        &self,
        cr: &mut Creation,
        unit: usize,
        (id, prop): (ObjectId, PropIndex),
        child: ObjectId,
    ) -> bool {
        let waits = !cr.ways.is_empty() && self.alias_way(id, prop).is_some();
        if waits {
            cr.later.push(Later::Child { unit, prop, child });
        }
        waits
    }

    /// Tells of the alias `prop` of `obj`, written at `at` in `inst`'s
    /// file, if its way leads to nothing there is. One on whose way a
    /// property holds no object yet is not told of: what it will hold is
    /// not known.
    pub(super) fn tell_lost_way(
        &self,
        inst: &Instance,
        obj: ObjectId,
        prop: PropIndex,
        at: SourceSpan,
    ) {
        if let Some(way) = self.alias_way(obj, prop)
            && let Err(e) = self.untrack(|| self.way_leads_to(&way))
        {
            self.warn(format!(
                "{}:{}:{}: Invalid alias target location: {e}",
                inst.url(),
                at.line,
                at.column
            ));
        }
    }

    /// Leaves what object `unit` gives its own aliases (`own`) for when the
    /// objects written in it are through.
    pub(super) fn leave_own_aliases(cr: &mut Creation, unit: usize, own: OwnAliases<'_>) {
        if own.given.is_empty() {
            return;
        }
        let Unit { inst, obj } = &cr.units[unit];
        let objects = &inst.file.ir.component(inst.comp).objects;
        let is_in = |j: usize| {
            let mut at = Some(j);
            while let Some(o) = at.filter(|o| o != obj) {
                at = objects[o].parent.map(|p| p.index());
            }
            at.is_some()
        };
        let end = (*obj..objects.len()).rev().find(|j| is_in(*j));
        cr.own.push(OwnLater {
            unit,
            end: end.unwrap_or(*obj),
            given: own.given,
        });
    }

    /// Gives the aliases that objects of the creation declare themselves
    /// what their own file gives them, where `unit` was the last object
    /// written in theirs.
    ///
    /// Qt gives an object's aliases their values and connects their
    /// handlers when the objects in it are there. So a file's value for its
    /// own alias wins over what it gives the property the alias leads to,
    /// and its handler of the alias is not told of the latter.
    pub(super) fn apply_own_aliases(&self, cr: &mut Creation, unit: usize) {
        while let Some(last) = cr.own.last() {
            let inst = &cr.units[last.unit].inst;
            let next = cr.units.get(unit + 1);
            if next.is_some_and(|n| Rc::ptr_eq(&n.inst, inst) && n.obj <= last.end) {
                return;
            }
            let given = cr.own.pop().map(|o| o.given).unwrap_or_default();
            self.apply_all_later(cr, &given);
        }
    }

    /// Gives the aliases by a way what the creation's files give them, now
    /// that every object on their ways is in its place.
    pub(super) fn apply_by_way(&self, cr: &mut Creation) {
        for w in core::mem::take(&mut cr.ways) {
            self.tell_lost_way(&w.inst, w.obj, w.prop, w.at);
        }
        let later = core::mem::take(&mut cr.later);
        self.apply_all_later(cr, &later);
    }

    /// The handlers come first: Qt tells those written on an alias of what
    /// it is given as it is made, a literal too.
    fn apply_all_later(&self, cr: &mut Creation, later: &[Later]) {
        for l in later {
            self.apply_later(cr, l, true);
        }
        for l in later {
            self.apply_later(cr, l, false);
        }
    }

    fn apply_later(&self, cr: &mut Creation, l: &Later, handlers: bool) {
        let unit = match l {
            Later::Members { unit, .. }
            | Later::Source { unit, .. }
            | Later::Child { unit, .. } => &cr.units[*unit],
        };
        let inst = &unit.inst.clone();
        let obj = unit.obj;
        let od = &inst.file.ir.component(inst.comp).objects[obj];
        let id = inst.objects[obj];
        match l {
            Later::Members {
                group,
                whole,
                places,
                ..
            } => {
                let group = group.map(|k| (k, &od.grouped[k]));
                let (m, path) = match group {
                    Some((_, g)) => (&g.members, &g.path[..]),
                    None => (&od.members, &[][..]),
                };
                if !handlers
                    && *whole
                    && self.apply_value_members(
                        inst,
                        id,
                        m,
                        path,
                        whole_binding(&od.members, path),
                        None,
                    )
                {
                    return;
                }
                let pick = match handlers {
                    true => Pick::HandlersOf(places),
                    false => Pick::GivenOf(places),
                };
                let plans = inst.file.plans();
                let plan = plans.object(&inst.file.ir, inst.comp.0, obj);
                let plan = match group {
                    Some((k, _)) => plan.and_then(|p| p.grouped.get(k)).map(|g| &g.members),
                    None => plan.map(|p| &p.members),
                };
                self.apply_members(inst, id, m, path, id, plan, pick, &mut cr.told);
            }
            _ if handlers => {}
            Later::Source { child, .. } => {
                let def = &inst.file.ir.component(inst.comp).objects[*child];
                if let Some(on) = &def.on {
                    self.apply_value_source(inst, id, inst.objects[*child], on);
                }
            }
            Later::Child { prop, child, .. } => {
                self.append_child(id, Ok(*prop), *child);
            }
        }
    }
}

/// What a property on a way holds.
#[derive(PartialEq, Eq)]
enum Held {
    Object(ObjectId),
    Nothing,
    /// A value that is no object.
    Other,
}

/// What of a set of members waits ([`Engine::wait_for_aliases`]).
pub(super) enum Waits {
    None,
    Some(Places),
    All,
}

impl Waits {
    /// Which are applied now; `None` where all of them wait.
    pub(super) fn now(&self) -> Option<Pick<'_>> {
        match self {
            Waits::None => Some(Pick::All),
            Waits::All => None,
            Waits::Some(places) => Some(Pick::Without(places)),
        }
    }
}

fn push_segment(group: &mut String, seg: &str) {
    if !group.is_empty() {
        group.push('.');
    }
    group.push_str(seg);
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use ljos_reactive::{Graph, OverrideValue};
    use slotmap::KeyData;

    use super::*;

    /// A target that goes takes the layers on it off the list of the
    /// alias's object, which may stay for as long as the program runs.
    #[test]
    fn a_layer_is_forgotten_with_the_object_it_is_on() {
        let object = |i: u64| ObjectId::from(KeyData::from_ffi((1 << 32) | i));
        let graph: Graph<i32> = Graph::new();
        let node = graph.property(graph.root(), 0).expect("a property");
        let layer = |v| {
            graph
                .push_override(node, OverrideValue::Value(v))
                .expect("a layer")
        };
        let (alias, first, second) = (object(1), object(2), object(3));
        let (on_first, on_second) = (layer(1), layer(2));
        let ways = Ways::default();
        ways.held.borrow_mut().insert(
            alias,
            vec![
                (on_first, first, PropIndex(0)),
                (on_second, second, PropIndex(0)),
            ],
        );

        ways.forget(&[first]);
        assert_eq!(ways.held.borrow()[&alias].len(), 1);
        assert_eq!(ways.take_held(alias, on_first), None);

        ways.forget(&[second]);
        assert!(ways.held.borrow().is_empty());
    }
}
