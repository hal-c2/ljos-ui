//! Extension points for the crates built on the engine.
//!
//! The engine knows nothing about animations, but three things an animation
//! system needs can only be done from inside it:
//!
//! - **Write interceptors.** A `Behavior` sees every value on its way into
//!   a property, from a JS write or from a binding, and decides whether the
//!   property takes it now ([`Engine::set_interceptor`]).
//! - **Value sources.** `NumberAnimation on x { }` makes an object that is
//!   not a value of `x` but something that operates on it. The object
//!   creator hands such an object to whoever registered for them
//!   ([`Engine::on_value_source`]).
//! - **Script properties.** `ScriptAction { script: log += "a" }` is a
//!   statement to run on demand, not a binding to evaluate
//!   ([`Engine::register_script_property`], [`Engine::run_script`]).
//!
//! Besides those, [`Engine::extension`] keeps one value per Rust type for
//! as long as the engine lives, so a crate can keep its per-engine state
//! (an animation driver) without a global.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::any::{Any, TypeId};
use core::cell::RefCell;

use crate::collections::FxHashMap;

use crate::engine::Engine;
use crate::ids::{ObjectId, PropIndex};
use crate::meta::MetaObject;
use crate::object::ObjectFlags;
use crate::value::Value;

/// How a value reached an [`Interceptor`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interception {
    /// A write from QML or JS. Nothing is on the stack: the interceptor
    /// may write properties.
    Write,
    /// The property's binding computed a new value. The interceptor runs
    /// in the middle of that computation: it must not write or read the
    /// property (use [`Engine::peek`]), only note what to do later.
    Binding,
}

/// Sees a value on its way into a property. True: the interceptor took it,
/// and the property keeps the value it shows.
pub type Interceptor = Rc<dyn Fn(&Engine, &Value, Interception) -> bool>;

/// Called with (the object declared with `on`, its target, the target's
/// property). True: it is now operating on the property.
type ValueSourceListener = Rc<dyn Fn(&Engine, ObjectId, ObjectId, PropIndex) -> bool>;

/// [`ValueSourceListener`] for a member of a value (`on font.pixelSize`):
/// also given the member's name.
type MemberSourceListener = Rc<dyn Fn(&Engine, ObjectId, ObjectId, PropIndex, &str) -> bool>;

/// A script property's statement.
pub(crate) type Script = Rc<dyn Fn(&Engine)>;

#[cfg(feature = "js")]
/// What [`Engine::on_js_started`] keeps.
type JsStartedListener = Rc<dyn Fn(&Engine)>;

/// Where an object made under a parent went
/// ([`Engine::on_placed_under`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// Nowhere yet: it goes to the parent's default property, if there
    /// is one.
    Default,
    /// Where it belongs. For an object that is not seen this may be
    /// nowhere: the parent only owns it.
    Placed,
    /// Nowhere, and it is something to see: the parent only owns it, and
    /// a script that made it is told so.
    OutOfScene,
}

/// What [`Engine::on_placed_under`] keeps.
type Placer = Rc<dyn Fn(&Engine, ObjectId, ObjectId) -> Placement>;

#[derive(Default)]
pub(crate) struct Hooks {
    extensions: RefCell<FxHashMap<TypeId, Rc<dyn Any>>>,
    /// Per object, as an object has at most a few and they go together.
    interceptors: RefCell<FxHashMap<ObjectId, Vec<(PropIndex, Interceptor)>>>,
    value_sources: RefCell<Vec<ValueSourceListener>>,
    member_sources: RefCell<Vec<MemberSourceListener>>,
    script_props: RefCell<Vec<(&'static MetaObject, PropIndex)>>,
    scripts: RefCell<FxHashMap<ObjectId, Vec<(PropIndex, Script)>>>,
    /// Called when the JS host has started.
    #[cfg(feature = "js")]
    js_started: RefCell<Vec<JsStartedListener>>,
    placers: RefCell<Vec<Placer>>,
}

impl Hooks {
    /// Drops what destroyed objects had.
    pub(crate) fn forget(&self, objects: &[ObjectId]) {
        let mut interceptors = self.interceptors.borrow_mut();
        let mut scripts = self.scripts.borrow_mut();
        if interceptors.is_empty() && scripts.is_empty() {
            return;
        }
        for o in objects {
            interceptors.remove(o);
            scripts.remove(o);
        }
    }
}

impl Engine {
    /// The engine's one `T`, made on first use. For per-engine state of a
    /// crate built on the engine.
    pub fn extension<T: Default + 'static>(&self) -> Rc<T> {
        // One lookup for every type; what is per type is its key and how
        // to make it.
        let any = self.extension_of(TypeId::of::<T>(), || Rc::new(T::default()));
        any.downcast::<T>()
            .unwrap_or_else(|_| unreachable!("extensions are keyed by their type"))
    }

    #[inline(never)]
    fn extension_of(&self, id: TypeId, make: fn() -> Rc<dyn Any>) -> Rc<dyn Any> {
        let hooks = &self.inner.hooks;
        let found = hooks.extensions.borrow().get(&id).cloned();
        match found {
            Some(a) => a,
            None => {
                // Made outside the borrow: `T::default()` may ask for
                // another extension.
                let made = make();
                hooks
                    .extensions
                    .borrow_mut()
                    .entry(id)
                    .or_insert(made)
                    .clone()
            }
        }
    }

    #[cfg(feature = "js")]
    /// Calls `f` once the JS host has started, or now when it already has.
    /// A crate built on the engine puts its part of the `Qt` global there
    /// (`Qt.styleHints`) without making the host start for it: the host
    /// starts with the first script, and an application that runs none
    /// never pays for one.
    pub fn on_js_started(&self, f: impl Fn(&Engine) + 'static) {
        if self.js_started() {
            f(self);
        }
        self.inner.hooks.js_started.borrow_mut().push(Rc::new(f));
    }

    #[cfg(feature = "js")]
    /// Tells [`Engine::on_js_started`]'s listeners. Called unborrowed: a
    /// listener runs scripts.
    pub(crate) fn run_js_started(&self) {
        let listeners = self.inner.hooks.js_started.borrow().clone();
        for l in listeners {
            l(self);
        }
    }

    /// Registers for objects made from a component under a parent
    /// (`createObject(parent)`, `Qt.createQmlObject`). `f(made, parent)`
    /// says where it put `made`, as Qt puts an item made under an item in
    /// it, without a property of `parent` being involved. The first
    /// answer that is not [`Placement::Default`] counts.
    pub fn on_placed_under(&self, f: impl Fn(&Engine, ObjectId, ObjectId) -> Placement + 'static) {
        self.inner.hooks.placers.borrow_mut().push(Rc::new(f));
    }

    /// Offers an object made under `parent` to [`Engine::on_placed_under`]'s
    /// listeners.
    pub(crate) fn offer_placed_under(&self, made: ObjectId, parent: ObjectId) -> Placement {
        let listeners = self.inner.hooks.placers.borrow().clone();
        listeners
            .iter()
            .map(|f| f(self, made, parent))
            .find(|p| *p != Placement::Default)
            .unwrap_or(Placement::Default)
    }

    /// Puts `f` in front of `prop` of `obj`: it sees every value QML or JS
    /// writes and every new value of the property's binding. `None` takes
    /// the interceptor away. Writes from native code
    /// ([`Engine::write_internal`]) are not intercepted, which is how the
    /// interceptor itself moves the property.
    pub fn set_interceptor(&self, obj: ObjectId, prop: PropIndex, f: Option<Interceptor>) {
        let (obj, prop) = self.redirect(obj, prop);
        let mut all = self.inner.hooks.interceptors.borrow_mut();
        let list = all.entry(obj).or_default();
        list.retain(|(p, _)| *p != prop);
        if let Some(f) = f {
            list.push((prop, f));
        }
        let any = !list.is_empty();
        if !any {
            all.remove(&obj);
        }
        drop(all);
        if let Some(h) = self.inner.store.borrow_mut().objects.get_mut(obj) {
            h.flags.set(ObjectFlags::INTERCEPTED, any);
        }
    }

    pub(crate) fn interceptor(&self, obj: ObjectId, prop: PropIndex) -> Option<Interceptor> {
        let all = self.inner.hooks.interceptors.borrow();
        if all.is_empty() {
            return None;
        }
        all.get(&obj)?
            .iter()
            .find(|(p, _)| *p == prop)
            .map(|(_, f)| f.clone())
    }

    /// A write from QML or JS to a property with an interceptor. True: the
    /// interceptor took the value.
    pub(crate) fn intercept_write(&self, obj: ObjectId, prop: PropIndex, v: &Value) -> bool {
        let Some(f) = self.interceptor(obj, prop) else {
            return false;
        };
        // What holds the property undoes each step of an animation.
        if self
            .node_if_any(obj, prop)
            .is_some_and(|n| self.inner.graph.is_held_against_writes(n))
        {
            return true;
        }
        // A write ends the property's binding whether or not the value
        // gets there at once.
        if self.is_bound(obj, prop) {
            let shown = self.untrack(|| self.read(obj, prop));
            let _ = self.write_internal(obj, prop, shown, ljos_reactive::WriteKind::Imperative);
        }
        f(self, v, Interception::Write)
    }

    /// The binding of a property with an interceptor computed `v`. When
    /// the interceptor takes it, the value the property goes on showing.
    pub(crate) fn intercept_binding(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        v: &Value,
    ) -> Option<Value> {
        let f = self.interceptor(obj, prop)?;
        let taken = self.untrack(|| f(self, v, Interception::Binding));
        taken.then(|| self.peek(obj, prop))
    }

    /// Does `f` once the binding that is being evaluated has given its
    /// value: at once when none is. An interceptor called for a binding's
    /// value ([`Interception::Binding`]) may not write the property from
    /// there; what it does here is done before the statement that changed
    /// the binding's input returns.
    pub fn after_binding(&self, f: impl FnOnce(&Engine) + 'static) {
        let weak = Rc::downgrade(&self.inner);
        self.inner.graph.after_evaluation(move || {
            if let Some(inner) = weak.upgrade() {
                let e = Engine::from_inner(inner);
                // An evaluation further out may still be running; what `f`
                // reads is not one of its inputs.
                e.untrack(|| f(&e));
            }
        });
    }

    /// Does `f` once whoever listens has heard of the change that is
    /// spreading: at once when none is. A property's setter that a binding
    /// runs learns this way when its handlers are done, as the property's
    /// [`GivenHook`](crate::meta::GivenHook) tells for a value written.
    pub fn after_heard(&self, f: impl FnOnce(&Engine) + 'static) {
        let weak = Rc::downgrade(&self.inner);
        self.inner.graph.after_flush(move || {
            if let Some(inner) = weak.upgrade() {
                let e = Engine::from_inner(inner);
                e.untrack(|| f(&e));
            }
        });
    }

    /// Runs `f` as part of the change the binding of `prop` is making
    /// ([`ljos_reactive::Graph::as_change_of`]). For what an interceptor
    /// does with a binding's value once it is given
    /// ([`Engine::after_binding`]): a handler that feeds the binding from
    /// there is a binding loop, as on Qt.
    pub fn as_change_of<R>(&self, obj: ObjectId, prop: PropIndex, f: impl FnOnce() -> R) -> R {
        let (obj, prop) = self.redirect(obj, prop);
        match self.node_if_any(obj, prop) {
            Some(n) => self.inner.graph.as_change_of(n, f),
            None => f(),
        }
    }

    /// The value `prop` last had, without running its binding. Usable
    /// where a read is not: inside the property's own binding.
    pub fn peek(&self, obj: ObjectId, prop: PropIndex) -> Value {
        let (obj, prop) = self.redirect(obj, prop);
        let node = self.node_if_any(obj, prop);
        match node {
            Some(n) => self.inner.graph.peek(n).unwrap_or_default(),
            // No node, so no binding: the read is of the field.
            None => self.untrack(|| self.read(obj, prop)),
        }
    }

    /// Registers for objects declared with `on` (`NumberAnimation on x`).
    /// `f(source, target, property)` returns whether `source` is one of
    /// its kind and now operates on the property.
    pub fn on_value_source(
        &self,
        f: impl Fn(&Engine, ObjectId, ObjectId, PropIndex) -> bool + 'static,
    ) {
        self.inner.hooks.value_sources.borrow_mut().push(Rc::new(f));
    }

    /// Offers an object declared with `on` to the registered listeners.
    pub(crate) fn offer_value_source(
        &self,
        source: ObjectId,
        target: ObjectId,
        prop: PropIndex,
    ) -> bool {
        let listeners = self.inner.hooks.value_sources.borrow().clone();
        listeners.iter().any(|f| f(self, source, target, prop))
    }

    /// Registers for objects declared `on` a member of a value-type
    /// property (`Behavior on font.pixelSize`). `f(source, target,
    /// property, member)` returns whether `source` now operates on the
    /// member.
    pub fn on_member_value_source(
        &self,
        f: impl Fn(&Engine, ObjectId, ObjectId, PropIndex, &str) -> bool + 'static,
    ) {
        self.inner
            .hooks
            .member_sources
            .borrow_mut()
            .push(Rc::new(f));
    }

    /// Offers an object declared `on` a member of a value to the listeners.
    pub(crate) fn offer_member_value_source(
        &self,
        source: ObjectId,
        target: ObjectId,
        prop: PropIndex,
        member: &str,
    ) -> bool {
        let listeners = self.inner.hooks.member_sources.borrow().clone();
        listeners
            .iter()
            .any(|f| f(self, source, target, prop, member))
    }

    /// Says that the objects declared inside an object of `meta` (or of
    /// what derives from it) have bindings that run when first read, also
    /// in eager mode ([`Engine::set_eager_bindings`]): Qt makes them only
    /// when they are first needed, as it does a `Transition`'s animations,
    /// so one that would fail is not reported while it is never needed.
    pub fn register_deferred_contents(&self, meta: &'static MetaObject) {
        let all = self.extension::<DeferredContents>();
        let mut all = all.0.borrow_mut();
        if !all.iter().any(|known| core::ptr::eq(*known, meta)) {
            all.push(meta);
        }
    }

    /// Whether `obj` is declared, at any depth, inside an object of a type
    /// [`Engine::register_deferred_contents`] named.
    pub(crate) fn in_deferred_contents(&self, obj: ObjectId) -> bool {
        let all = self.extension::<DeferredContents>();
        let all = all.0.borrow();
        if all.is_empty() {
            return false;
        }
        let mut at = self.owner(obj);
        while let Some(o) = at {
            if self
                .meta_of(o)
                .is_some_and(|m| all.iter().any(|d| m.inherits(d)))
            {
                return true;
            }
            at = self.owner(o);
        }
        false
    }

    /// Makes `prop` of `meta` (and of what derives from it) a script
    /// property: what QML writes for it is kept as a statement and runs
    /// only through [`Engine::run_script`].
    pub fn register_script_property(&self, meta: &'static MetaObject, prop: PropIndex) {
        let mut props = self.inner.hooks.script_props.borrow_mut();
        if !props
            .iter()
            .any(|(m, p)| core::ptr::eq(*m, meta) && *p == prop)
        {
            props.push((meta, prop));
        }
    }

    /// Whether `prop` of the type `meta` was registered as a script
    /// property ([`Engine::register_script_property`]), by that type or
    /// by one it derives from.
    pub fn is_script_property_of(&self, meta: &MetaObject, name: &str) -> bool {
        let props = self.inner.hooks.script_props.borrow();
        props.iter().any(|(owner, prop)| {
            meta.inherits(owner)
                && meta
                    .properties
                    .get(prop.0 as usize)
                    .is_some_and(|p| p.name == name)
        })
    }

    pub(crate) fn is_script_property(&self, obj: ObjectId, prop: PropIndex) -> bool {
        let props = self.inner.hooks.script_props.borrow();
        if props.is_empty() {
            return false;
        }
        self.meta_of(obj)
            .is_some_and(|meta| props.iter().any(|(m, p)| *p == prop && meta.inherits(m)))
    }

    pub(crate) fn set_script(&self, obj: ObjectId, prop: PropIndex, f: Script) {
        let mut all = self.inner.hooks.scripts.borrow_mut();
        let list = all.entry(obj).or_default();
        list.retain(|(p, _)| *p != prop);
        list.push((prop, f));
    }

    /// Runs the statement written for a script property. False when none
    /// was.
    pub fn run_script(&self, obj: ObjectId, prop: PropIndex) -> bool {
        let f = {
            let all = self.inner.hooks.scripts.borrow();
            all.get(&obj)
                .and_then(|l| l.iter().find(|(p, _)| *p == prop))
                .map(|(_, f)| f.clone())
        };
        match f {
            Some(f) => {
                self.untrack(|| f(self));
                true
            }
            None => false,
        }
    }

    /// Asks the host for a frame, as a started timer does. For work that
    /// begins outside a frame and shows nothing by itself (an animation
    /// that has yet to move anything).
    pub fn request_wake(&self) {
        self.wake_host();
    }
}

/// The types [`Engine::register_deferred_contents`] named.
#[derive(Default)]
struct DeferredContents(RefCell<Vec<&'static MetaObject>>);
