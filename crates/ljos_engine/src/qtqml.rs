//! The QtQml module's non-visual types (contract items 3 and 4):
//! `Component`, `Connections` and `Timer`, plus the engine's timer service
//! (`Timer`, `Qt.callLater`, `destroy(delay)`).
//!
//! Timers live on a [`FrameScheduler`] read against a [`Clock`]. Nothing
//! polls: the host asks [`Engine::next_timer_deadline`] when to wake and
//! calls [`Engine::advance_timers`] then; tests use a `VirtualClock` and
//! call it directly.

use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;
use core::ops::Range;
use core::time::Duration;

use crate::collections::{FxHashMap, FxHashSet};
#[cfg(feature = "js")]
use ljos_js::{JsRef, JsValue, Scope};
use ljos_reactive::NodeState;
#[cfg(feature = "std")]
use ljos_runtime::SystemClock;
use ljos_runtime::{Clock, FrameScheduler, Time, TimerId, TimerKind};
use smallvec::SmallVec;

use crate::atom::Atom;
use crate::builtins::QtObject;
use crate::cx::Cx;
use crate::engine::Engine;
use crate::error::EngineError;
#[cfg(feature = "js")]
use crate::error::JsError;
use crate::ids::{ConnectionId, ContextId, ObjectId};
use crate::incubator::Initial;
use crate::incubator::Template;
use crate::incubator::outcome::Asked;
use crate::incubator::request::{By, Request};
use crate::meta::MetaRef;
use crate::object::{LjosType, ObjectFlags};
use crate::signal::Handler;
use crate::types::Url;
use crate::value::Value;
use crate::{LjosObject, WriteKind, ljos_impl};

/// `Component.status` values, and how `Qt.createComponent` is asked to
/// load.
fn component_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        (
            "Status",
            vec![("Null", 0), ("Ready", 1), ("Loading", 2), ("Error", 3)],
        ),
        (
            "CompilationMode",
            vec![("PreferSynchronous", 0), ("Asynchronous", 1)],
        ),
    ]
}

/// `Locale` (QtQml): the names of what a locale's members take and give,
/// `Locale.ShortFormat`, `Locale.Monday`
/// (doc.qt.io/qt-6/qml-qtqml-locale.html). A locale itself is the value
/// `Qt.locale()` returns, never an object of this type. The numbers are
/// what Qt 6.11.2 answers for the keys; `Language`, `Script` and
/// `Territory`, hundreds of names each, are not here.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQml", name = "Locale", uncreatable, enums = locale_enums)]
pub struct LocaleEnums {}

fn locale_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        (
            "FormatType",
            vec![("LongFormat", 0), ("ShortFormat", 1), ("NarrowFormat", 2)],
        ),
        // Ljós's names for the same formats (docs/DIALECT.md §4.3):
        // `Locale.Format.Long` is `Locale.LongFormat`.
        ("Format", vec![("Long", 0), ("Short", 1), ("Narrow", 2)]),
        (
            "DayOfWeek",
            vec![
                ("Sunday", 0),
                ("Monday", 1),
                ("Tuesday", 2),
                ("Wednesday", 3),
                ("Thursday", 4),
                ("Friday", 5),
                ("Saturday", 6),
            ],
        ),
        (
            "MeasurementSystem",
            vec![
                ("MetricSystem", 0),
                ("ImperialUSSystem", 1),
                ("ImperialUKSystem", 2),
                ("ImperialSystem", 1),
            ],
        ),
        (
            "CurrencySymbolFormat",
            vec![
                ("CurrencyIsoCode", 0),
                ("CurrencySymbol", 1),
                ("CurrencyDisplayName", 2),
            ],
        ),
        (
            "DataSizeFormat",
            vec![
                ("DataSizeIecFormat", 0),
                ("DataSizeBase1000", 1),
                ("DataSizeSIQuantifiers", 2),
                ("DataSizeTraditionalFormat", 2),
                ("DataSizeSIFormat", 3),
            ],
        ),
        (
            "NumberOption",
            vec![
                ("DefaultNumberOptions", 0),
                ("OmitGroupSeparator", 1),
                ("RejectGroupSeparator", 2),
                ("OmitLeadingZeroInExponent", 4),
                ("RejectLeadingZeroInExponent", 8),
                ("IncludeTrailingZeroesAfterDot", 16),
                ("RejectTrailingZeroesAfterDot", 32),
            ],
        ),
    ]
}

/// `Component`: a template objects are made from (`Component { … }`, an
/// inline `component`, a property of type `Component`).
#[derive(LjosObject)]
#[ljos(
    module = "QtQml",
    name = "Component",
    extends = QtObject,
    attached = ComponentAttached,
    enums = component_enums
)]
pub struct Component {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly, enumeration = "Status")]
    pub status: i32,
    #[ljos(readonly)]
    pub url: Url,
    /// Every component is made from a file read whole, or declared in
    /// place: loaded all the way, whatever its status, as qml6 says of a
    /// local file.
    #[ljos(notify, readonly)]
    pub progress: f64,
    #[ljos(skip)]
    pub(crate) template: Option<Rc<Template>>,
    /// Why there is no template: what `errorString()` says.
    #[ljos(skip)]
    pub(crate) error: Atom,
}

impl Default for Component {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            status: 0,
            url: Url::default(),
            progress: 1.0,
            template: None,
            error: Atom::default(),
        }
    }
}

impl core::fmt::Debug for Component {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Component")
            .field("status", &self.status)
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

#[ljos_impl]
impl Component {
    /// `createObject(parent, properties)`: `null` and a warning on failure,
    /// as in Qt. An object its initial properties withhold
    /// ([`Verdict::Withhold`](crate::incubator::initial::Verdict)) is
    /// `null` too.
    #[ljos(invokable, name = "createObject")]
    fn create_object(cx: &Cx, parent: Value, props: Value) -> Value {
        // A group (`rect.border`) is a parent too.
        let parent = cx.engine.typed(parent, &crate::TypeTag::Object(None));
        let Ok(template) = cx.engine.component_template(cx.this) else {
            cx.engine
                .warn("QQmlComponent: Component is not ready".to_owned());
            return Value::Null;
        };
        if !cx.engine.takes_arguments(cx.this, Some(&parent), &props) {
            return Value::Null;
        }
        let parent = parent.as_object();
        let props = cx.engine.js_initial_values(&props);
        // Asked once the properties are read, as in Qt: a getter among them
        // may let the component's tree go.
        if cx.engine.past_making(cx.this) {
            cx.engine.warn(EngineError::InvalidContext.to_string());
            return Value::Null;
        }
        let how = Initial::created_here(cx.engine, &props);
        let made = cx.engine.make(
            Request::component_from(cx.this, template)
                .parent(parent)
                .props(props, how)
                .by(By::Script),
        );
        let ended = made.as_ref().map(|_| ()).into();
        cx.engine.component_note(cx.this, Asked::Created, ended);
        match made {
            // Complete, it goes again before the script holds it (Qt 6.12).
            // It was made all the same, so the component is Ready again,
            // as in 6.11, which gives the object back.
            Ok((o, settled)) if settled.withheld => {
                cx.engine.destroy_now(o);
                Value::Null
            }
            Ok((o, _)) => Value::Object(o),
            // Qt's words, which say where, a line for each property.
            Err(e @ EngineError::RequiredNotSet(_)) => {
                for line in e.said() {
                    cx.engine.warn(line);
                }
                Value::Null
            }
            Err(e) => {
                cx.engine.warn(format!("Component.createObject: {e}"));
                Value::Null
            }
        }
    }

    /// `incubateObject(parent, properties, mode)`: the incubator of an
    /// object made in slices (incubate.rs).
    #[ljos(invokable, name = "incubateObject")]
    fn incubate_object(cx: &Cx, parent: Value, props: Value, mode: Value) -> Value {
        crate::incubate::incubate_object(cx, parent, props, mode)
    }

    #[ljos(invokable, name = "errorString")]
    fn error_string(&self) -> Atom {
        self.error.clone()
    }
}

/// What `Component.` attaches: `onCompleted`, `onDestruction`, and
/// Ljós's `onReloaded` (see `incubator/reload.rs`).
///
/// Not `uncreatable`: the engine makes an attached object with the
/// attached type's constructor. It is in no module, so QML cannot name it.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "ComponentAttached")]
pub struct ComponentAttached {
    #[ljos(base)]
    pub object: crate::QtObject,
}

#[ljos_impl]
impl ComponentAttached {
    #[ljos(signal)]
    fn completed();

    #[ljos(signal)]
    fn destruction();

    /// Never emitted: the engine runs `Component.onReloaded` itself, in
    /// place of `onCompleted` for an object a reload kept. Declared so
    /// that what reads QML knows the name.
    #[ljos(signal)]
    fn reloaded();
}

/// When what an object still owes is worked out as it is told it goes.
#[derive(Clone, Copy)]
enum Settle {
    Always,
    /// Where anything of the engine may hear of a destruction.
    IfHeard,
    /// Where the object, or what it owns, hears of its own.
    IfItHears,
}

/// One context's share of a destruction: the attached objects to tell,
/// and the contexts made inside it.
#[derive(Default)]
struct Farewell {
    parent: Option<ContextId>,
    serial: u64,
    attached: Vec<ObjectId>,
    inner: Vec<(u64, ContextId)>,
    done: bool,
}

impl Engine {
    /// Runs `Component.onDestruction` for `obj` and everything it owns,
    /// while all of it is still alive. [`Engine::destroy_now`] does this
    /// itself; call it earlier to let an object hear of its end before it
    /// is taken out of the tree (a `Loader` does). It runs once per
    /// object.
    ///
    /// The order is Qt's, found by running qml6: a component instance
    /// tells the objects written in its own file first, children before
    /// their parent, and then the instances of other components made
    /// inside it, the youngest first. An object that roots a component
    /// instance is told with that component, not with the file that uses
    /// it. Objects whose own file lives on (an inline child destroyed by
    /// hand) are not told at all.
    pub fn announce_destruction(&self, obj: ObjectId) {
        self.tell_destruction(obj, true);
    }

    /// Tells the application that it ends: `Component.onDestruction` runs
    /// for each of `roots`, what a host shows, and what it owns, and then
    /// for the singletons the engine made, as in Qt. For a host about to
    /// end. All of it stays alive, as the process that ends takes it down,
    /// but its bindings stop.
    pub fn announce_end(&self, roots: &[ObjectId]) {
        // Mostly there is nobody to tell.
        if !self.inner.destruction_handlers.get() {
            return;
        }
        for root in roots {
            self.tell_destruction_going(*root);
        }
        for made in self.singletons_made() {
            self.tell_destruction_going(made);
        }
    }

    /// [`Engine::announce_destruction`] for an object discarded to give
    /// its room back, whose unread bindings would need that room. Where
    /// neither it nor anything it owns has a `Component.onDestruction` or
    /// a `destroyed` handler, what it still owes is not worked out. With
    /// either, all of it is, as by `announce_destruction`.
    ///
    /// Only for an object that nothing shows or reads again and that is
    /// destroyed next: a binding never read keeps the value it was
    /// installed with, and its change is never signalled.
    pub fn announce_discarded(&self, obj: ObjectId) {
        self.tell_destruction_of(obj, true, false, Settle::IfItHears);
    }

    /// [`Engine::announce_destruction`]. `outermost` starts with the
    /// outermost component `obj` roots, as a `Loader` does. A plain
    /// deletion in Qt starts one layer above the innermost and works
    /// outwards, which shows only for a root whose type derives from a
    /// component that derives from another.
    ///
    /// Once told, the object and what it owns are done: their bindings
    /// keep the values they had and their effects ([`Engine::effect_in`])
    /// stop, so nothing runs against a half torn-down object (a delegate
    /// that is already out of its view). Qt evaluates bindings as their
    /// inputs change, so what is still due is settled first.
    pub(crate) fn tell_destruction(&self, obj: ObjectId, outermost: bool) {
        self.tell_destruction_of(obj, outermost, false, Settle::Always);
    }

    /// [`Engine::tell_destruction`] for an object a reload took out of
    /// its file: the file lives on, but the object is told as if its
    /// written place went with it.
    pub(crate) fn tell_removed(&self, obj: ObjectId) {
        self.tell_destruction_of(obj, false, true, Settle::Always);
    }

    /// [`Engine::tell_destruction`] for an object destroyed now, which is
    /// gone before anything else runs: what it still owes is worked out
    /// only for a handler that is told it goes, as nothing else can read
    /// it. A board of blocks made and dropped before a frame was every
    /// binding of every block.
    pub(crate) fn tell_destruction_going(&self, obj: ObjectId) {
        self.tell_destruction_of(obj, false, false, Settle::IfHeard);
    }

    fn tell_destruction_of(&self, obj: ObjectId, outermost: bool, removed: bool, settle: Settle) {
        let (ids, due) = {
            let store = self.inner.store.borrow();
            if store
                .objects
                .get(obj)
                .is_none_or(|h| h.flags.contains(ObjectFlags::DESTRUCTION_TOLD))
            {
                return;
            }
            let g = &self.inner.graph;
            // A delegate is a handful of objects, which these hold without
            // an allocation.
            let mut ids: SmallVec<[ObjectId; 8]> = SmallVec::new();
            let mut due = Vec::new();
            let mut stack: SmallVec<[ObjectId; 8]> = SmallVec::new();
            stack.push(obj);
            while let Some(id) = stack.pop() {
                let Some(h) = store.objects.get(id) else {
                    continue;
                };
                if id != obj && h.flags.contains(ObjectFlags::DESTRUCTION_TOLD) {
                    continue;
                }
                ids.push(id);
                stack.extend_from_slice(&h.children);
            }
            let handlers = self.inner.destruction_handlers.get();
            let destroyed = || self.inner.signals.borrow().any_destroyed_handler(&ids);
            let settle = match settle {
                Settle::Always => true,
                Settle::IfHeard => handlers || destroyed(),
                Settle::IfItHears => {
                    let meta = <Component as LjosType>::static_meta();
                    let key = MetaRef::Static(meta).type_id();
                    // The signal is the attached object's: `Component` has
                    // none of its own.
                    let on_destruction = || {
                        ids.iter().any(|id| {
                            store
                                .objects
                                .get(*id)
                                .and_then(|h| h.attached.iter().find(|(k, _)| *k == key))
                                .is_some_and(|(_, a)| {
                                    store
                                        .objects
                                        .get(*a)
                                        .and_then(|h| h.meta.signal_index("destruction"))
                                        .is_some_and(|signal| self.signal_connected(*a, signal))
                                })
                        })
                    };
                    (handlers && on_destruction()) || destroyed()
                }
            };
            if settle {
                for id in &ids {
                    // An object a reload replaces by one that goes on is
                    // not heard from as it goes, so what it still owes is
                    // not worked out.
                    if self.reload_muted(*id) {
                        continue;
                    }
                    let Some(h) = store.objects.get(*id) else {
                        continue;
                    };
                    due.extend(
                        h.nodes
                            .iter()
                            .filter(|n| g.state(*n).is_some_and(|s| s != NodeState::Clean)),
                    );
                }
            }
            (ids, due)
        };
        for n in due {
            let _ = self.untrack(|| self.inner.graph.try_get(n));
        }
        let owners = self.inner.owners_changed.get();
        if self.inner.destruction_handlers.get() {
            self.forget_held_lists();
            let telling = |on| {
                let mut store = self.inner.store.borrow_mut();
                if let Some(h) = store.objects.get_mut(obj) {
                    h.flags.set(ObjectFlags::DESTRUCTION_TELLING, on);
                }
            };
            telling(true);
            self.run_destruction_handlers(obj, outermost, removed);
            telling(false);
        }
        // What a handler gave to an owner that stays goes on.
        let going = (self.inner.owners_changed.get() != owners).then(|| self.going_with(obj).0);
        let mut store = self.inner.store.borrow_mut();
        for id in ids {
            if going.as_ref().is_some_and(|g| !g.contains(&id)) {
                continue;
            }
            if let Some(h) = store.objects.get_mut(id) {
                h.flags |= ObjectFlags::DESTRUCTION_TOLD;
            }
        }
    }

    /// `obj` and what it owns now, and the contexts that go with them.
    pub(crate) fn going_with(&self, obj: ObjectId) -> (FxHashSet<ObjectId>, FxHashSet<ContextId>) {
        let store = self.inner.store.borrow();
        let mut objects = FxHashSet::default();
        let mut contexts = FxHashSet::default();
        let mut stack = vec![obj];
        while let Some(id) = stack.pop() {
            let Some(h) = store.objects.get(id) else {
                continue;
            };
            objects.insert(id);
            contexts.extend(h.ext.iter().flat_map(|e| e.contexts.iter().copied()));
            stack.extend_from_slice(&h.children);
        }
        (objects, contexts)
    }

    /// The context `obj` is told with: its own for the root of a component
    /// instance, else the one it is written in.
    fn told_with(&self, obj: ObjectId) -> Option<ContextId> {
        let store = self.inner.store.borrow();
        let h = store.objects.get(obj)?;
        let own = h.ext.as_ref().and_then(|e| e.contexts.first());
        Some(own.copied().unwrap_or(h.context))
    }

    fn run_destruction_handlers(&self, obj: ObjectId, outermost: bool, removed: bool) {
        let key = MetaRef::Static(<Component as LjosType>::static_meta()).type_id();
        // (the context it is told with, attached object), children before
        // their owner.
        let mut told: Vec<(ContextId, ObjectId)> = Vec::new();
        let mut rooted: Vec<ContextId> = Vec::new();
        let outside: Option<ContextId>;
        let own: Vec<ContextId> = {
            let mut store = self.inner.store.borrow_mut();
            let Some(h) = store.objects.get_mut(obj) else {
                return;
            };
            if h.flags.contains(ObjectFlags::DESTRUCTION_TOLD) {
                return;
            }
            h.flags |= ObjectFlags::DESTRUCTION_TOLD;
            let own = h.ext.as_ref().map_or_else(Vec::new, |e| e.contexts.clone());
            // Goes with `obj` though something else has it.
            outside = removed.then_some(h.context);
            rooted.extend(outside);
            let mut stack = vec![(obj, false)];
            while let Some((id, expanded)) = stack.pop() {
                let Some(h) = store.objects.get(id) else {
                    continue;
                };
                let contexts = h.ext.as_ref().map_or(&[][..], |e| &e.contexts[..]);
                if expanded {
                    if !h.flags.contains(ObjectFlags::DESTRUCTION_HUSHED)
                        && let Some((_, a)) = h.attached.iter().find(|(k, _)| *k == key)
                    {
                        told.push((contexts.first().copied().unwrap_or(h.context), *a));
                    }
                    continue;
                }
                if id != obj && h.flags.contains(ObjectFlags::DESTRUCTION_TOLD) {
                    // Told earlier, with all it owns.
                    continue;
                }
                rooted.extend_from_slice(contexts);
                stack.push((id, true));
                stack.extend(h.children.iter().rev().map(|c| (*c, false)));
            }
            own
        };
        if told.is_empty() {
            return;
        }
        let mut farewells: FxHashMap<ContextId, Farewell> = rooted
            .iter()
            .filter_map(|c| {
                let (parent, serial) = self.context_lineage(*c)?;
                Some((
                    *c,
                    Farewell {
                        parent,
                        serial,
                        ..Farewell::default()
                    },
                ))
            })
            .collect();
        for (c, a) in told {
            // A context that is not going keeps its objects' handlers.
            if let Some(f) = farewells.get_mut(&c) {
                f.attached.push(a);
            }
        }
        let mut tops: Vec<(u64, ContextId)> = Vec::new();
        for c in &rooted {
            let Some((parent, serial)) = farewells.get(c).map(|f| (f.parent, f.serial)) else {
                continue;
            };
            match parent.and_then(|p| farewells.get_mut(&p)) {
                Some(p) => p.inner.push((serial, *c)),
                None => tops.push((serial, *c)),
            }
        }
        tops.sort_unstable_by_key(|a| core::cmp::Reverse(a.0));
        let last = own.len().saturating_sub(1);
        let start = if outermost { last } else { last.min(1) };
        let mut order: Vec<ObjectId> = Vec::new();
        for c in own[start.min(own.len())..]
            .iter()
            .copied()
            .chain(tops.iter().map(|t| t.1))
        {
            let mut stack = vec![c];
            while let Some(c) = stack.pop() {
                let Some(f) = farewells.get_mut(&c) else {
                    continue;
                };
                if core::mem::replace(&mut f.done, true) {
                    continue;
                }
                order.append(&mut f.attached);
                // Popped from the end: the youngest goes on last.
                f.inner.sort_unstable();
                stack.extend(f.inner.iter().map(|i| i.1));
            }
        }
        let mut owners = self.inner.owners_changed.get();
        let mut going = None;
        for a in order {
            // A handler before this one may have given what it is attached
            // to an owner that stays. An instance goes on there; what is
            // written in a file that goes does not, as in Qt, where it is
            // told with that file whoever owns it.
            if self.inner.owners_changed.get() != owners {
                owners = self.inner.owners_changed.get();
                let mut contexts = self.going_with(obj).1;
                contexts.extend(outside);
                going = Some(contexts);
            }
            if let Some(going) = &going
                && self
                    .owner(a)
                    .and_then(|o| self.told_with(o))
                    .is_none_or(|c| !going.contains(&c))
            {
                continue;
            }
            // A handler before this one may have let go of what it is
            // attached to (a Loader turned off, a model cleared), which was
            // told then, and all it owns with it.
            if self.destruction_told(a) {
                continue;
            }
            // Before it runs: it may let go of its own object (an item that
            // turns off the Loader it is in), which would tell it again.
            if let Some(h) = self.inner.store.borrow_mut().objects.get_mut(a) {
                h.flags |= ObjectFlags::DESTRUCTION_TOLD;
            }
            let _ = self.emit_by_name(a, "destruction", &[]);
        }
    }
}

/// `Connections`: handlers for the signals of another object.
#[derive(LjosObject)]
#[ljos(module = "QtQml", name = "Connections", extends = QtObject)]
pub struct Connections {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub target: Option<ObjectId>,
    #[ljos(notify)]
    pub enabled: bool,
    #[ljos(notify)]
    pub ignore_unknown_signals: bool,
    /// `function onFoo(…)` / `onFoo:` by signal name (`foo`).
    #[ljos(skip)]
    pub(crate) handlers: Vec<(Atom, Handler)>,
    #[ljos(skip)]
    pub(crate) active: Vec<ConnectionId>,
    #[ljos(skip)]
    pub(crate) connected_to: Option<ObjectId>,
}

impl Default for Connections {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            target: None,
            enabled: true,
            ignore_unknown_signals: false,
            handlers: Vec::new(),
            active: Vec::new(),
            connected_to: None,
        }
    }
}

impl core::fmt::Debug for Connections {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Connections")
            .field("target", &self.target)
            .field("enabled", &self.enabled)
            .field("handlers", &self.handlers.len())
            .finish_non_exhaustive()
    }
}

#[ljos_impl]
impl Connections {
    /// Connects from completion on, and again whenever `target` or
    /// `enabled` changes.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let me = cx.this;
        cx.engine
            .effect_in(me, move |e| e.connections_update(me, false))?;
        Ok(())
    }
}

/// `Timer`.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQml", name = "Timer", extends = QtObject)]
pub struct Timer {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub interval: i32,
    #[ljos(notify)]
    pub running: bool,
    #[ljos(notify)]
    pub repeat: bool,
    #[ljos(notify)]
    pub triggered_on_start: bool,
    /// The object the timer is declared in. Qt's `Timer` has this property
    /// although a plain `QtObject` has none; the engine keeps it equal to
    /// the owner.
    #[ljos(notify, readonly)]
    pub parent: Option<ObjectId>,
}

impl Default for Timer {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            interval: 1000,
            running: false,
            repeat: false,
            triggered_on_start: false,
            parent: None,
        }
    }
}

#[ljos_impl]
impl Timer {
    #[ljos(signal)]
    fn triggered();

    #[ljos(invokable)]
    fn start(cx: &Cx) -> Result<(), EngineError> {
        cx.set(Timer::RUNNING, true)
    }

    #[ljos(invokable)]
    fn stop(cx: &Cx) -> Result<(), EngineError> {
        cx.set(Timer::RUNNING, false)
    }

    /// Restarts from now, running or not.
    #[ljos(invokable)]
    fn restart(cx: &Cx) -> Result<(), EngineError> {
        if cx.get(Timer::RUNNING)? {
            cx.engine.timer_arm(cx.this, true);
            Ok(())
        } else {
            cx.set(Timer::RUNNING, true)
        }
    }

    /// A `Timer { running: true }` starts once the component is complete,
    /// not while its properties are still being set.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let me = cx.this;
        cx.engine
            .watch(me, Timer::RUNNING.index, move |e, _| e.timer_arm(me, true))?;
        // A running timer starts over with either (checked with qml6).
        for prop in [Timer::INTERVAL.index, Timer::REPEAT.index] {
            cx.engine.watch(me, prop, move |e, _| {
                if e.untrack(|| e.get(me, Timer::RUNNING)).unwrap_or(false) {
                    e.timer_arm(me, false);
                }
            })?;
        }
        cx.engine.timer_arm(me, true);
        Ok(())
    }
}

/// What a timer entry is for.
enum Pending {
    Timer(ObjectId),
    /// `triggeredOnStart`: Qt posts it, so it fires on the next turn.
    Start(ObjectId),
    Destroy(ObjectId),
    /// A native deadline ([`Engine::call_at`]).
    Call(Box<dyn FnOnce(&Engine)>),
}

/// A `Qt.callLater` call: the function and its last args. Only scripts
/// queue one, so without the JS engine there is none to hold.
#[cfg(feature = "js")]
type LaterCall = (JsRef, Vec<JsValue>);
#[cfg(not(feature = "js"))]
type LaterCall = crate::js::NoScriptValue;

/// The engine's timer service.
pub(crate) struct TimerState {
    sched: FrameScheduler,
    clock: Rc<dyn Clock>,
    pending: FxHashMap<TimerId, Pending>,
    by_timer: FxHashMap<ObjectId, TimerId>,
    by_start: FxHashMap<ObjectId, TimerId>,
    /// When each entry of `by_timer` is due.
    due_at: FxHashMap<ObjectId, Time>,
    /// Running timers of frozen objects (§8.3) and when they were due:
    /// armed again on thaw.
    parked: FxHashMap<ObjectId, Time>,
    /// How often each timer fired, counted only while an observer is
    /// attached (`ljos_runtime::observe`).
    fired: FxHashMap<ObjectId, u64>,
    /// `Qt.callLater` queue: one entry per function, with its last args.
    calls: Vec<LaterCall>,
    /// When the queue may next run: `None` at once. A call queued while
    /// the queue drains waits a frame, as Qt's waits for the next pass of
    /// the event loop, so a function that queues itself lets frames end.
    calls_due: Option<Time>,
    /// While the queue drains, when it began to.
    draining: Option<Time>,
    /// When the engine was at work since timers last fired, oldest first:
    /// the turns, and the [`Engine::advance_timers`] calls, that took time
    /// on the clock, with those that overlap or touch merged. The runs of
    /// a repeating timer due inside one came while the engine was busy, so
    /// they are dropped rather than caught up on; those due between them
    /// are not.
    busy: Vec<(Time, Time)>,
    /// When the turn in progress began.
    turn_from: Option<Time>,
    /// The code the application asked to end with, once it asked.
    quit: Option<i32>,
    wake: Option<Rc<dyn Fn()>>,
    /// The pinned wall clock: a UNIX epoch in milliseconds and the value
    /// of `clock` when it was pinned.
    pub(crate) wall: Option<(f64, Time)>,
}

impl Default for TimerState {
    fn default() -> Self {
        Self {
            sched: FrameScheduler::new(),
            #[cfg(feature = "std")]
            clock: Rc::new(SystemClock::new()),
            // The host's timer, once it sets one (`set_host_clock`).
            #[cfg(not(feature = "std"))]
            clock: Rc::new(ljos_runtime::HostClock),
            pending: FxHashMap::default(),
            by_timer: FxHashMap::default(),
            by_start: FxHashMap::default(),
            due_at: FxHashMap::default(),
            parked: FxHashMap::default(),
            fired: FxHashMap::default(),
            calls: Vec::new(),
            calls_due: None,
            draining: None,
            busy: Vec::new(),
            turn_from: None,
            quit: None,
            wake: None,
            wall: None,
        }
    }
}

/// A running Timer as [`Engine::running_timers`] lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunningTimer {
    pub object: ObjectId,
    /// When it next fires; `None` while its object is frozen.
    pub due: Option<Time>,
    pub interval: i32,
    pub repeat: bool,
    /// Fires seen while an observer was attached.
    pub fired: u64,
}

/// Most timer fires one [`Engine::advance_timers`] call catches up on, so a
/// long stall does not replay thousands of ticks.
const MAX_CATCH_UP: u32 = 100;

/// How many busy times the engine keeps between two
/// [`Engine::advance_timers`] calls, so a host that never calls it does not
/// grow them. Past it the two oldest merge, the rest between them counted
/// as busy: a late run there is dropped, as qml6 drops every late run,
/// never caught up on.
const BUSY_KEPT: usize = 32;

pub(crate) fn register(engine: &Engine) {
    engine.register_module(crate::module!("QtQml" 2.0 => [
        QtObject, Component, Connections, Timer, crate::instantiator::Instantiator, LocaleEnums
    ]));
    engine.register_module(crate::module!("QtQml.Models" 2.0 => [
        crate::listmodel::ListModel,
        crate::listmodel::ListElement,
        crate::instantiator::Instantiator,
        crate::chooser::DelegateChooser,
        crate::chooser::DelegateChoice,
        crate::sort_filter::SortFilterProxyModel,
        crate::item_selection::ItemSelectionModel,
        crate::sort_filter::FilterBase,
        crate::sort_filter::RoleFilter,
        crate::sort_filter::ValueFilter,
        crate::sort_filter::SorterBase,
        crate::sort_filter::RoleSorter,
        crate::sort_filter::StringSorter
    ]));
    // Ljós's own API (docs/DIALECT.md §4.8) has the models a view is
    // given as they are, beside `JsonListModel`, with the chooser of a
    // delegate and the table and tree models.
    engine.register_module(crate::module!("Ljos.Models" 1.0 => [
        crate::listmodel::ListModel,
        crate::listmodel::ListElement,
        crate::instantiator::Instantiator,
        crate::chooser::DelegateChooser,
        crate::chooser::DelegateChoice,
        crate::tree_model::TreeModel,
        crate::table_model::TableModel,
        crate::tree_model::TableModelColumn
    ]));
    engine.register_module(crate::module!("Qt.labs.qmlmodels" 1.0 => [
        crate::chooser::DelegateChooser,
        crate::chooser::DelegateChoice,
        crate::tree_model::TreeModel,
        crate::table_model::TableModel,
        crate::tree_model::TableModelColumn
    ]));
    engine.register_module(crate::module!("Qt.labs.synchronizer" 1.0 => [
        crate::synchronizer::Synchronizer
    ]));
    // Ljós's own API has it in `Ljos.Core` as it is (docs/DIALECT.md
    // §4.1), so a file of Ljós's API keeps properties in step as Qt's does.
    engine.register_module(crate::module!("Ljos.Core" 1.0 => [
        crate::synchronizer::Synchronizer
    ]));
    // `Synchronizer on value { }`.
    engine.on_value_source(crate::synchronizer::aim);
    // A file that imports `QtQml` has the models too.
    engine.register_import("QtQml", "QtQml.Models");
    // Handlers for another object's signals, and the roles of a row.
    engine.register_open_body(Connections::static_meta());
    engine.register_open_body(crate::listmodel::ListElement::static_meta());
}

/// Drops the timers of destroyed objects.
pub(crate) fn forget_timers(engine: &Engine, objects: &[ObjectId]) {
    let mut st = engine.inner.timers.borrow_mut();
    for o in objects {
        st.parked.remove(o);
        st.due_at.remove(o);
        let ids = [st.by_timer.remove(o), st.by_start.remove(o)];
        for t in ids.into_iter().flatten() {
            st.sched.cancel(t);
            st.pending.remove(&t);
        }
    }
}

/// Takes the timers of frozen objects off the schedule (§8.3): a frozen
/// page's timer wakes nobody.
pub(crate) fn park_timers(engine: &Engine) {
    let armed: Vec<ObjectId> = {
        let st = engine.inner.timers.borrow();
        st.by_timer
            .keys()
            .chain(st.by_start.keys())
            .copied()
            .collect()
    };
    let frozen: Vec<ObjectId> = armed.into_iter().filter(|o| engine.is_frozen(*o)).collect();
    let now = engine.now();
    let mut st = engine.inner.timers.borrow_mut();
    for o in frozen {
        // A posted `triggeredOnStart` is due at once.
        let due = match st.by_start.contains_key(&o) {
            true => now,
            false => st.due_at.get(&o).copied().unwrap_or(now),
        };
        st.due_at.remove(&o);
        let ids = [st.by_timer.remove(&o), st.by_start.remove(&o)];
        for t in ids.into_iter().flatten() {
            st.sched.cancel(t);
            st.pending.remove(&t);
        }
        st.parked.insert(o, due);
    }
}

/// Arms the parked timers that are no longer frozen. One that came due
/// while frozen fires once, at once, and a repeating one goes on from
/// there: observers see that it triggered, not how often (§8.3).
pub(crate) fn unpark_timers(engine: &Engine) {
    let mut parked: Vec<(ObjectId, Time)> = engine
        .inner
        .timers
        .borrow()
        .parked
        .iter()
        .map(|(o, t)| (*o, *t))
        .collect();
    // Timers due together fire in the order they are armed: creation
    // order, not the map's, which changes from run to run.
    parked.sort_unstable_by_key(|p| p.0);
    let now = engine.now();
    for (o, due) in parked {
        if engine.is_frozen(o) {
            continue;
        }
        engine.inner.timers.borrow_mut().parked.remove(&o);
        let Ok((running, interval)) =
            engine.untrack(|| engine.with::<Timer, _>(o, |t| (t.running, t.interval)))
        else {
            continue;
        };
        if running {
            engine.timer_schedule_at(o, due.max(now), interval, None);
        }
    }
}

impl Timer {
    /// Whether it runs and yet has no next time to trigger at.
    ///
    /// Qt 6.11: a repeating timer with no interval between its runs never
    /// triggers, but for `triggeredOnStart`.
    fn never_comes_due(&self) -> bool {
        self.repeat && self.interval <= 0
    }
}

impl Engine {
    /// The clock timers read. A [`SystemClock`] unless set.
    pub fn set_clock(&self, clock: Rc<dyn Clock>) {
        let mut st = self.inner.timers.borrow_mut();
        st.clock = clock;
        // A time on the old clock means nothing on the new one.
        st.busy.clear();
        st.turn_from = None;
    }

    pub fn now(&self) -> Time {
        self.clock().now()
    }

    /// Pins what JS `Date` and `Date.now()` see: `epoch_ms` (a UNIX epoch,
    /// in milliseconds) is "now" at this call, and time then moves with
    /// the engine's clock, so a virtual clock keeps replays and tests
    /// deterministic. `None` gives back the system's wall clock.
    pub fn set_wall_clock_origin(&self, epoch_ms: Option<f64>) {
        let at = self.now();
        self.inner.timers.borrow_mut().wall = epoch_ms.map(|ms| (ms, at));
        #[cfg(feature = "js")]
        {
            let js = self.inner.js.borrow().clone();
            if let Some(js) = js {
                self.tell_scripts_wall_clock(&js);
            }
        }
        self.clock_jumped();
    }

    /// The pinned wall clock now, in milliseconds since the UNIX epoch;
    /// `None` while it is not pinned.
    pub fn wall_clock_ms(&self) -> Option<f64> {
        let now = self.now();
        let (origin, at) = self.inner.timers.borrow().wall?;
        Some(origin + now.saturating_since(at).as_secs_f64() * 1000.0)
    }

    /// The clock set by [`Engine::set_clock`], for budgets that must run
    /// on the same time as the timers.
    pub fn clock(&self) -> Rc<dyn Clock> {
        self.inner.timers.borrow().clock.clone()
    }

    /// Called when a timer is armed or a call queued, so the host can
    /// re-arm its OS timer (ask [`Engine::next_timer_deadline`]).
    pub fn set_timer_wake(&self, f: impl Fn() + 'static) {
        self.inner.timers.borrow_mut().wake = Some(Rc::new(f));
    }

    /// The running Timers, for an observer: each with when it is next due,
    /// or `None` while its object is frozen (§8.3). Ordered by object.
    pub fn running_timers(&self) -> Vec<RunningTimer> {
        let st = self.inner.timers.borrow();
        let mut all: Vec<RunningTimer> = st
            .due_at
            .iter()
            .map(|(o, t)| (*o, Some(*t)))
            .chain(st.parked.keys().map(|o| (*o, None)))
            .map(|(object, due)| RunningTimer {
                object,
                due,
                interval: 0,
                repeat: false,
                fired: st.fired.get(&object).copied().unwrap_or(0),
            })
            .collect();
        drop(st);
        for t in &mut all {
            if let Ok((interval, repeat)) =
                self.with::<Timer, _>(t.object, |t| (t.interval, t.repeat))
            {
                t.interval = interval;
                t.repeat = repeat;
            }
        }
        all.sort_by_key(|t| t.object);
        all
    }

    /// When [`Engine::advance_timers`] must next run; `None` while nothing
    /// is scheduled (sleep until input). This is the latest a host may wake,
    /// not when the next timer is due: timers near each other share a wake,
    /// so one may be due up to [`MAX_TIMER_SLACK`](ljos_runtime::MAX_TIMER_SLACK)
    /// before it, and a turn made in between fires it.
    pub fn next_timer_deadline(&self) -> Option<Time> {
        // Promise jobs are due at once, and only until they ran.
        if self.has_pending_js_jobs() {
            return Some(Time::ZERO);
        }
        let st = self.inner.timers.borrow();
        // A queued `Qt.callLater` is due when the queue may next run, and
        // only until it ran: a mark on the scheduler would stay, since
        // nothing here starts its frames, and the host would never sleep
        // again.
        let wake = st.sched.next_wake();
        if !st.calls.is_empty() {
            let due = st.calls_due.unwrap_or(Time::ZERO);
            return Some(wake.map_or(due, |w| w.min(due)));
        }
        wake
    }

    /// The display's refresh period (60 Hz until told): how long a
    /// `Qt.callLater` queued while the queue drains waits.
    pub fn set_frame_period(&self, period: Duration) {
        self.inner
            .timers
            .borrow_mut()
            .sched
            .set_frame_period(period);
    }

    /// Whether the application asked to end: `Qt.quit()`, `Qt.exit()`,
    /// [`request_quit`](Self::request_quit) or
    /// [`request_exit`](Self::request_exit).
    pub fn quit_requested(&self) -> bool {
        self.inner.timers.borrow().quit.is_some()
    }

    /// The code the application asked to end with: 0 when it only quit, or
    /// did not ask. The host reads it before it tells the application that
    /// it ends, since what is asked from then on comes too late, as on Qt.
    pub fn exit_code(&self) -> i32 {
        self.inner.timers.borrow().quit.unwrap_or_default()
    }

    /// Asks the host to quit, as `Qt.quit()` does: the request is noted
    /// ([`quit_requested`](Self::quit_requested)) and the host woken, and
    /// the host ends its loop when it next looks. What a Rust application
    /// calls where Qt's calls `QCoreApplication::quit()`.
    pub fn request_quit(&self) {
        self.request_exit(0);
    }

    /// Asks the host to end with `code`, as `Qt.exit(code)` does. A later
    /// request replaces the code of one the host has not acted on.
    ///
    /// The engine only notes it: how a process ends is the host's to decide
    /// ([`exit_code`](Self::exit_code)).
    pub fn request_exit(&self, code: i32) {
        self.inner.timers.borrow_mut().quit = Some(code);
        self.wake_host();
    }

    /// Fires every timer due at `now`, in deadline order, then runs the
    /// promise jobs and the `Qt.callLater` queue. A repeating timer whose
    /// runs came due while the engine was busy (a turn, or a call of this,
    /// that took time on the clock) fires once and keeps its phase: those
    /// runs are dropped, as qml6 drops them, so a handler or a frame that
    /// outlasts its interval does not make the next turn longer. Runs that
    /// came due between turns, while the host waited or a virtual clock
    /// jumped, are caught up on, as if the host had woken for each, up to
    /// a hundred runs.
    ///
    /// What a timer that fires here arms at its own deadline or before
    /// (a call for now, a timer of 0 ms, the next tick of a clock that
    /// stands still) is left for the next call, though it is due: time
    /// moves on along every chain of timers, so each call ends.
    pub fn advance_timers(&self, now: Time) {
        self.advance_timers_with(now, None);
    }

    /// The id the next timer armed or call queued gets: one taken before
    /// some work runs and one after name what that work asked for.
    pub fn next_timer_id(&self) -> TimerId {
        self.inner.timers.borrow().sched.next_timer_id()
    }

    /// [`Engine::advance_timers`] that also fires the timers first armed
    /// in `made` whose own deadline is `<= by`: what some work asked for
    /// once its time has come, on a clock that ran on while the work ran,
    /// without what came due only as time passed after `now`. A repeating
    /// `Timer` is the same timer on every run: one started in `made`
    /// keeps ticking, and one started before does not join it.
    pub fn advance_timers_made(&self, now: Time, made: Range<TimerId>, by: Time) {
        self.advance_timers_with(now, Some((made, by)));
    }

    /// When the next of the timers in `made` comes due, as
    /// [`Engine::advance_timers_made`] fires it; `None` once none is left.
    pub fn next_timer_made(&self, made: Range<TimerId>) -> Option<Time> {
        self.inner.timers.borrow().sched.next_deadline_of(made)
    }

    fn advance_timers_with(&self, now: Time, made: Option<(Range<TimerId>, Time)>) {
        let began = self.now();
        // Qt 6.11: what `destroy()` let go of is gone before a timer that
        // comes due next, even one of 0 ms, or a `Qt.callLater` fires: the
        // deferred delete was asked for first (qml6). What its handlers arm
        // is the next turn's: they ran before the turn's timers, not as one.
        let mut left = BTreeSet::new();
        let mut armed = self.next_timer_id();
        self.process_deferred_deletes();
        self.leave_made(armed, Time::MAX, &mut left);
        let mut fired: FxHashMap<ObjectId, u32> = FxHashMap::default();
        loop {
            let next = {
                let mut st = self.inner.timers.borrow_mut();
                let d = match &made {
                    Some((ids, by)) => st
                        .sched
                        .due_or_made(now, ids.clone(), *by)
                        .but(&left)
                        .next(),
                    None => st.sched.due(now).but(&left).next(),
                };
                d.and_then(|d| st.pending.remove(&d.id).map(|p| (d, p)))
            };
            let Some((due, what)) = next else { break };
            armed = self.next_timer_id();
            match what {
                Pending::Destroy(o) => {
                    self.destroy(o);
                }
                Pending::Call(f) => {
                    self.inner.timing.timer_fired();
                    f(self)
                }
                Pending::Start(o) => {
                    self.inner.timing.timer_fired();
                    self.inner.timers.borrow_mut().by_start.remove(&o);
                    let running = self.with::<Timer, _>(o, |t| t.running).unwrap_or(false);
                    if running && let Some(s) = Timer::meta_ref().signal_index("triggered") {
                        let _ = self.emit(o, s, &[]);
                    }
                }
                Pending::Timer(o) => {
                    self.inner.timing.timer_fired();
                    {
                        let mut st = self.inner.timers.borrow_mut();
                        st.by_timer.remove(&o);
                        // Spent unless `timer_fire` arms it again: a single
                        // shot or a stopped timer is no longer due.
                        st.due_at.remove(&o);
                    }
                    // The timer's next run is after `skip`: what some work
                    // armed runs once up to its `by`, and a timer caught up
                    // on too often goes on from now.
                    let n = fired.entry(o).or_default();
                    *n += 1;
                    let skip = match &made {
                        Some((ids, by)) if ids.contains(&due.origin) => *by,
                        _ => Time::ZERO,
                    };
                    let skip = if *n >= MAX_CATCH_UP {
                        skip.max(now)
                    } else {
                        skip
                    };
                    self.timer_fire(o, due.deadline, skip, began, due.origin);
                }
            }
            self.leave_made(armed, due.deadline, &mut left);
        }
        // Every run due by `now` has fired, so what is armed is due after
        // it: the busy times that ended by then cannot hold one.
        if let Ok(mut st) = self.inner.timers.try_borrow_mut() {
            st.busy.retain(|&(_, end)| end > now);
        }
        self.process_deferred_deletes();
        self.run_pending_calls();
        self.process_deferred_deletes();
        self.note_busy(began);
    }

    /// Adds to `left` the timers armed since `first` that are due at `by`
    /// or before.
    fn leave_made(&self, first: TimerId, by: Time, left: &mut BTreeSet<TimerId>) {
        let st = self.inner.timers.borrow();
        left.extend(st.sched.made_due(first..st.sched.next_timer_id(), by));
    }

    /// The engine worked from `from` until now: on a clock that moved
    /// meanwhile, what came due in that time came while it was busy. A
    /// virtual clock stands still while the engine works, so its jumps
    /// stay time at rest.
    fn note_busy(&self, from: Time) {
        let Ok(mut st) = self.inner.timers.try_borrow_mut() else {
            return;
        };
        let end = st.clock.now();
        if end <= from {
            return;
        }
        match st.busy.last_mut() {
            Some(last) if from <= last.1 => {
                last.0 = last.0.min(from);
                last.1 = last.1.max(end);
            }
            _ => {
                if st.busy.len() == BUSY_KEPT {
                    let (_, end) = st.busy.remove(1);
                    st.busy[0].1 = end;
                }
                st.busy.push((from, end));
            }
        }
    }

    /// An outermost turn begins ([`Engine::begin_turn`]).
    pub(crate) fn timers_turn_began(&self) {
        if let Ok(mut st) = self.inner.timers.try_borrow_mut() {
            st.turn_from = Some(st.clock.now());
        }
    }

    /// The outermost turn ends.
    pub(crate) fn timers_turn_ended(&self) {
        let from = self
            .inner
            .timers
            .try_borrow_mut()
            .ok()
            .and_then(|mut st| st.turn_from.take());
        if let Some(from) = from {
            self.note_busy(from);
        }
    }

    /// Runs the promise jobs that wait (a `then` callback, the rest of an
    /// `async` function) and the `Qt.callLater` queue if it is due, then
    /// the jobs the calls queued. What the calls queue runs on the next
    /// frame, not in this drain.
    pub fn run_pending_calls(&self) {
        // Qt runs a promise's continuations from the event loop once the
        // code that settled it is done, not inside that code; the jobs
        // queued before the calls go first, as there.
        self.pump_js_jobs();
        self.run_later_calls();
        self.pump_js_jobs();
    }

    fn run_later_calls(&self) {
        let now = self.now();
        let calls = {
            let mut st = self.inner.timers.borrow_mut();
            if st.draining.is_some() || st.calls_due.is_some_and(|due| due > now) {
                return;
            }
            st.calls_due = None;
            st.draining = Some(now);
            core::mem::take(&mut st.calls)
        };
        #[cfg(feature = "js")]
        for (f, args) in calls {
            self.run_js("Qt.callLater", |s| {
                s.call_ref(&f, &JsValue::Undefined, &args)
            });
        }
        // Without the JS engine no script queues a call: the list holds a
        // type that has no values.
        #[cfg(not(feature = "js"))]
        let _ = calls;
        self.inner.timers.borrow_mut().draining = None;
    }

    /// Whether `Qt.callLater` work is queued, due or not.
    pub fn has_pending_calls(&self) -> bool {
        !self.inner.timers.borrow().calls.is_empty()
    }

    /// Whether [`Engine::run_pending_calls`] has work to do now: promise
    /// jobs, or queued `Qt.callLater` work that may run.
    pub fn has_due_calls(&self) -> bool {
        if self.has_pending_js_jobs() {
            return true;
        }
        let now = self.now();
        let st = self.inner.timers.borrow();
        !st.calls.is_empty() && st.draining.is_none() && st.calls_due.is_none_or(|due| due <= now)
    }

    #[cfg(feature = "js")]
    pub(crate) fn call_later(&self, scope: &Scope<'_>, f: JsRef, args: Vec<JsValue>) {
        {
            let mut st = self.inner.timers.borrow_mut();
            match st.calls.iter_mut().find(|(g, _)| scope.same_value(g, &f)) {
                Some(entry) => entry.1 = args,
                None => st.calls.push((f, args)),
            }
            st.calls_due = st.draining.map(|at| at + st.sched.frame_period());
        }
        self.wake_host();
    }

    /// `obj.destroy(delay)`.
    pub(crate) fn destroy_later(&self, obj: ObjectId, delay_ms: Option<f64>) {
        match delay_ms {
            Some(ms) if ms > 0.0 => {
                {
                    let mut st = self.inner.timers.borrow_mut();
                    let at = st.clock.now() + Duration::from_micros((ms * 1000.0) as u64);
                    let id = st.sched.add_timer(at, TimerKind::Timer);
                    st.pending.insert(id, Pending::Destroy(obj));
                }
                self.wake_host();
            }
            _ => {
                self.destroy(obj);
            }
        }
    }

    /// Runs `f` once when the engine's clock reaches `at`, from
    /// [`Engine::advance_timers`]. For native deadlines that must not poll,
    /// such as a media clock's next frame or the end of a stream. One at
    /// or before now is due at once ([`Engine::next_timer_deadline`]). One
    /// that `f` itself asks for at `at` or before runs from the next
    /// [`Engine::advance_timers`], so that `f` may ask again each time.
    pub fn call_at(&self, at: Time, f: impl FnOnce(&Engine) + 'static) -> TimerId {
        let id = {
            let mut st = self.inner.timers.borrow_mut();
            // One due already is for the next turn: the slack that lets
            // later timers share a wake would only make an idle host wait.
            // One due within a few frames is kept to its time too: 4 ms
            // late is a quarter of a display period, and what is paced to
            // the display (the next picture) would lose every fourth frame.
            let kind = TimerKind::for_interval(at - st.clock.now());
            let id = st.sched.add_timer(at, kind);
            st.pending.insert(id, Pending::Call(Box::new(f)));
            id
        };
        self.wake_host();
        id
    }

    /// Drops a [`Engine::call_at`] that has not run yet.
    pub fn cancel_call(&self, id: TimerId) {
        let mut st = self.inner.timers.borrow_mut();
        if matches!(st.pending.get(&id), Some(Pending::Call(_))) {
            st.pending.remove(&id);
            st.sched.cancel(id);
        }
    }

    pub(crate) fn wake_host(&self) {
        // Busy timers are a turn under way, which looks at what is due.
        let wake = self
            .inner
            .timers
            .try_borrow()
            .ok()
            .and_then(|t| t.wake.clone());
        if let Some(w) = wake {
            w();
        }
    }

    /// (Re)starts or stops `obj`'s timer to match `running`. `on_start`:
    /// this is a start, so `triggeredOnStart` applies.
    pub(crate) fn timer_arm(&self, obj: ObjectId, on_start: bool) {
        let Ok((running, interval, on_start_flag, still)) = self.untrack(|| {
            self.with::<Timer, _>(obj, |t| {
                (
                    t.running,
                    t.interval,
                    t.triggered_on_start,
                    t.never_comes_due(),
                )
            })
        }) else {
            return;
        };
        // The engine's own mark, not a field: a field the application
        // cannot see would stop `Timer { .., ..Default::default() }`.
        if !self
            .flags(obj)
            .is_some_and(|f| f.contains(crate::ObjectFlags::COMPLETED))
        {
            return;
        }
        let later = {
            let mut st = self.inner.timers.borrow_mut();
            let before = st.sched.next_wake();
            if let Some(t) = st.by_timer.remove(&obj) {
                st.sched.cancel(t);
                st.pending.remove(&t);
            }
            st.due_at.remove(&obj);
            if !running && let Some(t) = st.by_start.remove(&obj) {
                st.sched.cancel(t);
                st.pending.remove(&t);
            }
            before.is_some() && st.sched.next_wake() != before
        };
        if !running {
            self.inner.timers.borrow_mut().parked.remove(&obj);
            // The host still waits for the deadline that went: told now,
            // it asks again, and does not wake for nothing (a press and
            // hold let go of before its time).
            if later {
                self.wake_host();
            }
            return;
        }
        let now = self.now();
        if self.is_frozen(obj) {
            let posted = on_start && on_start_flag;
            if still && !posted {
                self.inner.timers.borrow_mut().parked.remove(&obj);
                return;
            }
            let due = match posted {
                true => now,
                false => now + Duration::from_millis(u64::try_from(interval.max(0)).unwrap_or(0)),
            };
            self.inner.timers.borrow_mut().parked.insert(obj, due);
            return;
        }
        self.inner.timers.borrow_mut().parked.remove(&obj);
        if !still {
            self.timer_schedule(obj, now, interval, None);
        }
        // Starts within one turn trigger once (checked with qml6).
        let posted = self.inner.timers.borrow().by_start.contains_key(&obj);
        if on_start && on_start_flag && !posted {
            let mut st = self.inner.timers.borrow_mut();
            let id = st
                .sched
                .add_timer(now, TimerKind::for_interval(Duration::ZERO));
            st.pending.insert(id, Pending::Start(obj));
            st.by_start.insert(obj, id);
            drop(st);
            self.wake_host();
        }
    }

    /// Arms `obj` to fire `interval` ms after `from`. `origin` is the first
    /// run of the timer this run repeats: the same timer still, for what
    /// asks when it was armed ([`Engine::advance_timers_made`]).
    fn timer_schedule(&self, obj: ObjectId, from: Time, interval: i32, origin: Option<TimerId>) {
        let ms = Duration::from_millis(u64::try_from(interval.max(0)).unwrap_or(0));
        self.timer_schedule_at(obj, from + ms, interval, origin);
    }

    fn timer_schedule_at(&self, obj: ObjectId, at: Time, interval: i32, origin: Option<TimerId>) {
        let interval = Duration::from_millis(u64::try_from(interval.max(0)).unwrap_or(0));
        {
            let mut st = self.inner.timers.borrow_mut();
            let kind = TimerKind::for_interval(interval);
            let id = match origin {
                Some(origin) => st.sched.rearm(at, kind, origin),
                None => st.sched.add_timer(at, kind),
            };
            st.pending.insert(id, Pending::Timer(obj));
            st.by_timer.insert(obj, id);
            st.due_at.insert(obj, at);
        }
        self.wake_host();
    }

    /// A timer came due at `at` and is fired now: re-arm (repeat) at its
    /// next run after `skip` that did not come due while the engine was
    /// busy, or stop, then emit. `began` is when the `advance_timers` call
    /// firing it began. `origin` is its first run's id, which the next run
    /// keeps.
    fn timer_fire(&self, obj: ObjectId, at: Time, skip: Time, began: Time, origin: TimerId) {
        let Ok((running, repeat, interval)) =
            self.with::<Timer, _>(obj, |t| (t.running, t.repeat, t.interval))
        else {
            return;
        };
        if !running {
            return;
        }
        // Counted for the observer, which needs the standard library.
        #[cfg(feature = "std")]
        if ljos_runtime::observe::is_enabled() {
            *self.inner.timers.borrow_mut().fired.entry(obj).or_default() += 1;
        }
        if repeat && interval > 0 {
            let step = u64::try_from(interval).unwrap_or(1) * 1000;
            // The first run of the timer's phase after `t`.
            let after = |t: Time| {
                // Both are microseconds on the same clock, so this fits.
                let late = u64::try_from(t.saturating_since(at).as_micros()).unwrap_or(u64::MAX);
                at + Duration::from_micros((late - late % step).saturating_add(step))
            };
            let mut next = after(skip);
            {
                // Runs that came due while the engine was busy are
                // dropped; it moves on past each busy time it lands in.
                // The turn under way, or this call outside one, is busy
                // so far too, though it is only noted when it ends.
                let st = self.inner.timers.borrow();
                let live = (st.turn_from.map_or(began, |t| t.min(began)), st.clock.now());
                while let Some(&(_, end)) = st
                    .busy
                    .iter()
                    .chain(core::iter::once(&live))
                    .find(|(f, e)| *f < next && next <= *e)
                {
                    next = after(end);
                }
            }
            self.timer_schedule_at(obj, next, interval, Some(origin));
        } else if !repeat {
            // The timer stopping itself is not an assignment: a binding on
            // `running` stays.
            let _ = self.write_internal(
                obj,
                Timer::RUNNING.index,
                Value::Bool(false),
                WriteKind::Host,
            );
        }
        if let Some(s) = Timer::meta_ref().signal_index("triggered") {
            let _ = self.emit(obj, s, &[]);
        }
    }

    /// Adds a handler for `signal` of the target to a `Connections`.
    pub(crate) fn connections_add(
        &self,
        obj: ObjectId,
        signal: &str,
        handler: Handler,
    ) -> Result<(), EngineError> {
        self.with_mut::<Connections, _>(obj, |c| c.handlers.push((Atom::new(signal), handler)))?;
        if self
            .flags(obj)
            .is_some_and(|f| f.contains(crate::ObjectFlags::COMPLETED))
        {
            self.untrack(|| self.connections_update(obj, true));
        }
        Ok(())
    }

    /// Reconnects a `Connections` to its current target. Runs in an effect:
    /// reads of `target` and `enabled` are tracked, the rest is not.
    fn connections_update(&self, me: ObjectId, force: bool) {
        let target = self.read(me, Connections::TARGET.index);
        // Enabled changes need not reconnect: the handler checks it when run.
        self.read(me, Connections::ENABLED.index);
        let explicit = self.untrack(|| {
            self.provenance(me, Connections::TARGET.index)
                .is_some_and(|p| p != crate::Provenance::Default)
        });
        self.untrack(|| {
            // Unset, the target is the object the Connections is in.
            let target = match target.as_object() {
                Some(t) => Some(t),
                None if !explicit => self.owner(me),
                None => None,
            };
            let target = target.filter(|t| self.is_alive(*t));
            let Ok((current, handlers, ignore)) = self.with::<Connections, _>(me, |c| {
                (c.connected_to, c.handlers.clone(), c.ignore_unknown_signals)
            }) else {
                return;
            };
            if !force && current == target {
                return;
            }
            let Ok(old) = self.with_mut::<Connections, _>(me, |c| {
                c.connected_to = target;
                core::mem::take(&mut c.active)
            }) else {
                return;
            };
            for id in old {
                self.disconnect(id);
            }
            let Some(target) = target else {
                return;
            };
            let mut active = Vec::new();
            for (name, h) in handlers {
                match self.signal_index(target, &name) {
                    Ok(s) => {
                        let h = h.clone();
                        let guarded: Handler = Rc::new(move |e, args| {
                            if e.read(me, Connections::ENABLED.index).to_boolean() {
                                h(e, args);
                            }
                        });
                        let later = crate::signal::Order::Later;
                        if let Ok(id) =
                            self.connect_ordered(target, s, Some(me), guarded, later)
                        {
                            active.push(id);
                        }
                    }
                    Err(_) if ignore => {}
                    Err(_) => {
                        let on = handler_name(&name);
                        self.warn(format!(
                            "QML Connections: Detected function \"{on}\" in Connections element. This is probably intended to be a function declaration."
                        ));
                    }
                }
            }
            let _ = self.with_mut::<Connections, _>(me, |c| c.active = active);
        });
    }

    /// Makes an object from the `Component` `component`'s template.
    pub fn component_create(
        &self,
        component: ObjectId,
        parent: Option<ObjectId>,
        props: Vec<(String, Value)>,
    ) -> Result<ObjectId, EngineError> {
        self.make(
            Request::component(component)
                .parent(parent)
                .props(props, Initial::Native),
        )
        .map(|(obj, _)| obj)
    }

    /// Sets `props` on `obj`, which exists already, as `how` says the
    /// initial properties of an object being made are set: an item a
    /// script pushes on a `StackView` with properties takes them as one
    /// the view makes does.
    pub fn set_properties_as(
        &self,
        obj: ObjectId,
        props: &[(String, Value)],
        how: &Initial,
    ) -> Result<(), EngineError> {
        let url = self.document_url(obj).unwrap_or_default();
        self.apply_initial(&url, obj, props, how.into()).map(|_| ())
    }

    pub(crate) fn component_template(
        &self,
        component: ObjectId,
    ) -> Result<Rc<Template>, EngineError> {
        let template = self
            .with::<Component, _>(component, |c| c.template.clone())?
            .ok_or_else(|| EngineError::Load("the component is not ready".into()))?;
        let fresh = self.fresh_template(&template);
        if !Rc::ptr_eq(&fresh, &template) {
            self.with_mut::<Component, _>(component, |c| c.template = Some(fresh.clone()))?;
        }
        Ok(fresh)
    }

    /// Where `component` is written, as its warnings begin: a `Component`
    /// written as one, or else the object its instances are made from (the
    /// `Component` made around that has no place of its own).
    pub(crate) fn component_place(&self, component: ObjectId) -> Option<String> {
        self.declared_at(component).or_else(|| {
            let t = self.component_template(component).ok()?;
            let o = t.file.ir.component(t.comp).objects.first()?;
            Some(format!(
                "{}:{}:{}: ",
                t.file.url, o.span.line, o.span.column
            ))
        })
    }

    /// Whether `component` makes an object of a script's initial values
    /// `props`, under `parent` where it is asked for one: Qt's words where
    /// either is not what it takes, though it may make the object anyway.
    // Qt 6.11: `createObject` only warns of a wrong parent, a Date, a RegExp
    // and a value type; no number, text or array is an object to read.
    pub(crate) fn takes_arguments(
        &self,
        component: ObjectId,
        parent: Option<&Value>,
        props: &Value,
    ) -> bool {
        // A list of the engine's too: compiled, a script's array is one.
        let refused = matches!(
            props,
            Value::Bool(_)
                | Value::Int(_)
                | Value::Real(_)
                | Value::Enum(_)
                | Value::String(_)
                | Value::List(_)
        ) || self.is_js_array(props)
            || (parent.is_some() && matches!(props, Value::Null));
        let suitable = match props {
            Value::Undefined | Value::Map(_) => true,
            Value::Js(_) => !matches!(
                self.js_qt_class(props),
                Some("QDateTime" | "QRegularExpression")
            ),
            _ => false,
        };
        let warned = parent.is_some_and(|parent| {
            let under = match parent {
                Value::Object(_) | Value::Null => true,
                Value::Undefined => matches!(props, Value::Undefined),
                _ => false,
            };
            !under || !suitable || refused
        });
        if !warned && !refused {
            return true;
        }
        // A file's component is written nowhere.
        let of_a_file = self.declared_at(component).is_none()
            && self
                .component_template(component)
                .is_ok_and(|t| t.outer.is_none());
        let at = match self.component_place(component) {
            Some(at) if !of_a_file => at,
            _ => "<Unknown File>: ".to_owned(),
        };
        if warned {
            self.warn(format!(
                "{at}QML Component: Unsuitable arguments passed to createObject(). The first argument should be a QObject* or null, and the second argument should be a JavaScript object or a QVariantMap"
            ));
        }
        if refused {
            self.warn(format!(
                "{at}QML Component: createObject: value is not an object"
            ));
        }
        !refused
    }

    /// Whether the template of `component` is written in a file of Ljós's
    /// API (`import Ljos.Ui`).
    pub(crate) fn written_in_ljos_ui(&self, component: ObjectId) -> bool {
        self.with::<Component, _>(component, |c| {
            c.template.as_ref().is_some_and(|t| t.file.is_ljos_ui())
        })
        .unwrap_or(false)
    }
}

/// What is written `{ … }`: a script hands it over as its own value
/// ([`Value::Js`]), code compiled ahead of time as a record
/// ([`Value::Map`]), and both have the same fields to whoever is handed
/// one. Without the `js` feature `js_absent.rs` answers these for records.
#[cfg(feature = "js")]
impl Engine {
    /// The entries of a JS object or a record; none for any other value.
    pub fn js_object_entries(&self, v: &Value) -> Vec<(String, Value)> {
        self.entries_as(v, |s, v| self.js_to_value(s, v, &crate::TypeTag::Var))
    }

    /// [`Engine::js_object_entries`] of the values an object to be made is
    /// given (`createObject`'s properties), each on its way to a property:
    /// a list of objects is still the property's it was read from.
    pub fn js_initial_values(&self, v: &Value) -> Vec<(String, Value)> {
        self.entries_as(v, |s, v| self.js_to_value_held(s, v, &crate::TypeTag::Var))
    }

    fn entries_as(
        &self,
        v: &Value,
        read: impl Fn(&Scope<'_>, JsValue) -> Value,
    ) -> Vec<(String, Value)> {
        let Value::Js(h) = v else {
            return v.record_entries();
        };
        let r = h.0.clone();
        self.run_js("properties", |s| {
            let entries = s.entries(&r)?;
            Ok(entries.into_iter().map(|(k, v)| (k, read(s, v))).collect())
        })
        .unwrap_or_default()
    }

    /// One member of a JS object (`source` of a regular expression) or a
    /// record; `None` for any other value and for a member it does not
    /// have.
    pub fn js_member(&self, v: &Value, key: &str) -> Option<Value> {
        let Value::Js(h) = v else {
            return v.record_member(key);
        };
        let r = h.0.clone();
        let out = self.run_js("member", |s| {
            let field = s.get_field(&r, key)?;
            Ok(self.js_to_value(s, field, &crate::TypeTag::Var))
        })?;
        (!matches!(out, Value::Undefined)).then_some(out)
    }

    /// The own field `key` of a plain JS object or a record; `undefined`
    /// for one it only inherits, and for any other value.
    pub(crate) fn js_own_member(&self, v: &Value, key: &str) -> Value {
        let Value::Js(h) = v else {
            return v.record_member(key).unwrap_or_default();
        };
        let r = h.0.clone();
        self.run_js("member", |s| {
            let field = s.own_field(&r, key)?;
            Ok(self.js_to_value(s, field, &crate::TypeTag::Var))
        })
        .unwrap_or_default()
    }

    /// The time of a Date in milliseconds since 1970, NaN for an invalid
    /// one; `None` for any other value.
    pub(crate) fn js_date(&self, v: &Value) -> Option<f64> {
        let Value::Js(h) = v else {
            return None;
        };
        if !h.0.is_date() {
            return None;
        }
        let r = JsValue::Handle(h.0.clone());
        self.run_js("date", |s| Ok(s.number(&r)))
    }

    /// The C++ class of a Date, a `URL` or a RegExp; `None` for any other
    /// value.
    pub fn js_qt_class(&self, v: &Value) -> Option<&'static str> {
        let Value::Js(h) = v else {
            return None;
        };
        let r = h.0.clone();
        self.run_js("class", |s| Ok(s.qt_class(&r)))?
    }

    /// Whether `v` is an array a script made.
    pub fn is_js_array(&self, v: &Value) -> bool {
        matches!(v, Value::Js(h) if h.0.is_array())
    }

    /// Runs `f` on the script's own value `v`, for Rust that copies it out
    /// of this engine (a message to a worker's runtime) before any script
    /// runs again. `f` is handed, with the value, what tells an object the
    /// engine made from what a script made: `Some` of what it stands for
    /// (an object of the scene, a list property's list, a point, a colour),
    /// `None` for a script's own object, array, Date or function. `None`
    /// when `v` is not a script's value or the script could not be read.
    pub fn with_js_value<R>(
        &self,
        v: &Value,
        f: impl for<'js> FnOnce(
            &ljos_js::rquickjs::Value<'js>,
            &mut dyn FnMut(&ljos_js::rquickjs::Object<'js>) -> Option<Value>,
        ) -> R,
    ) -> Option<R> {
        let Value::Js(h) = v else {
            return None;
        };
        let r = h.0.clone();
        self.run_js("copy", |s| {
            let value = s.restore(&r)?;
            Ok(f(&value, &mut |o| self.host_value(s, o)))
        })
    }

    /// What the engine object `o` stands for, as [`Engine::with_js_value`]
    /// tells it; `None` for an object a script made.
    fn host_value<'js>(&self, s: &Scope<'js>, o: &ljos_js::rquickjs::Object<'js>) -> Option<Value> {
        // An array is the script's, and reading one copies it whole.
        if o.is_array() || o.is_function() {
            return None;
        }
        match s.from_value(o.as_value()).ok()? {
            JsValue::Handle(r) => self
                .face_list(&r)
                .or_else(|| Some(Value::Object(crate::js::u64_to_obj(s.wrapped(&r)?)))),
            v @ (JsValue::Object(_)
            | JsValue::LiveList { .. }
            | JsValue::Color(_)
            | JsValue::InvalidColor(_)
            | JsValue::Typed(..)) => Some(self.js_to_value(s, v, &crate::TypeTag::Var)),
            _ => None,
        }
    }

    /// A value of this engine's scripts that `make` builds: what comes from
    /// outside it (a worker's answer) made into a script's own value, for
    /// a signal to carry. `None` when `make` failed or there is no JS.
    pub fn make_js_value(
        &self,
        make: impl for<'js> FnOnce(
            &ljos_js::rquickjs::Ctx<'js>,
        ) -> ljos_js::rquickjs::Result<ljos_js::rquickjs::Value<'js>>,
    ) -> Option<Value> {
        self.run_js("make", |s| {
            let made = make(s.ctx())?;
            let v = s.from_value_kept(&made)?;
            Ok(self.js_to_value(s, v, &crate::TypeTag::Var))
        })
    }

    /// `String(v)` for a JS object, as a script prints it: a Date's time,
    /// an array's items. `None` for any other value.
    pub fn js_text(&self, v: &Value) -> Option<String> {
        let Value::Js(h) = v else {
            return None;
        };
        let r = JsValue::Handle(h.0.clone());
        self.try_run_js("text", |s| Ok(s.display(&r))).ok()
    }

    /// Whether `v` is a JS function, as `QJSValue::isCallable` tells: what
    /// [`Engine::call_js`] can call. A plain object, a number or a QML
    /// object is not.
    pub fn is_callable(&self, v: &Value) -> bool {
        let Value::Js(h) = v else {
            return false;
        };
        let r = h.0.clone();
        self.try_run_js("is_callable", |s| Ok(s.is_function(&r)))
            .unwrap_or(false)
    }

    /// The number JavaScript makes of what a script holds (`{}`, a Date);
    /// `None` for a function, and for any other value.
    pub fn js_number(&self, v: &Value) -> Option<f64> {
        let Value::Js(h) = v else {
            return None;
        };
        let r = h.0.clone();
        self.try_run_js("number", |s| {
            Ok((!s.is_function(&r)).then(|| s.number(&JsValue::Handle(r))))
        })
        .ok()
        .flatten()
    }

    /// What a binding is warned when its value `v` is refused, as qml6
    /// words it: a function is what only a var takes, a Date, a `URL` and a
    /// RegExp are named by their C++ types, and an object, a group and the
    /// type asked for by their classes.
    pub(crate) fn refusal(&self, v: &Value, e: &EngineError) -> String {
        let EngineError::Convert(c) = e else {
            return e.to_string();
        };
        if c.at.is_some() {
            return e.to_string();
        }
        let class = match v {
            Value::Js(h) => {
                let r = h.0.clone();
                let of = self.try_run_js("refusal", |s| {
                    let class = match s.qt_class(&r) {
                        Some(class) => Some(class.to_owned()),
                        None => Engine::group_class_of(s, &r).map(|group| group.name),
                    };
                    Ok((s.is_function(&r), class))
                });
                match of {
                    Ok((true, _)) => {
                        return "Unable to assign a function to a property of any type other than \
                                var."
                            .into();
                    }
                    Ok((_, class)) => class,
                    Err(_) => None,
                }
            }
            Value::Object(o) => self.meta_of(*o).map(|meta| self.printed_class(&meta)),
            _ => None,
        };
        let to = match c.to.as_str() {
            "QtObject" => "QObject*".to_owned(),
            to => self.class_named(&Atom::intern(to)),
        };
        crate::types::ConvertError::new(class.unwrap_or_else(|| c.from.clone()), to).to_string()
    }

    /// A copy of the bytes of an ArrayBuffer, or of the part of one a typed
    /// array or `DataView` looks at; `None` for any other value. Directly,
    /// as a large buffer would be slow and twice as large as a JS string.
    pub fn js_bytes(&self, v: &Value) -> Option<Vec<u8>> {
        let Value::Js(h) = v else {
            return None;
        };
        let r = h.0.clone();
        self.run_js("bytes", |s| {
            let v = s.restore(&r)?;
            let whole = |buffer: &ljos_js::rquickjs::ArrayBuffer| {
                // Copied before JS runs again, which is what keeps it valid.
                buffer.as_raw().map(|raw| unsafe { raw.as_ref().to_vec() })
            };
            if let Some(buffer) = ljos_js::rquickjs::ArrayBuffer::from_value(v.clone()) {
                return Ok(whole(&buffer));
            }
            let array_buffer: ljos_js::rquickjs::Object = s.ctx().globals().get("ArrayBuffer")?;
            let is_view: ljos_js::rquickjs::Function = array_buffer.get("isView")?;
            if !is_view.call::<_, bool>((v.clone(),))? {
                return Ok(None);
            }
            let Some(view) = v.as_object() else {
                return Ok(None);
            };
            let offset: usize = view.get("byteOffset")?;
            let length: usize = view.get("byteLength")?;
            let buffer: ljos_js::rquickjs::ArrayBuffer = view.get("buffer")?;
            Ok(whole(&buffer).and_then(|all| all.get(offset..offset + length).map(<[u8]>::to_vec)))
        })
        .flatten()
    }

    /// An ArrayBuffer of `bytes`, which it owns from here on: they are not
    /// copied and do not count towards the JS heap's limit.
    pub fn js_array_buffer(&self, bytes: Vec<u8>) -> Option<Value> {
        self.run_js("bytes", |s| {
            let buffer = ljos_js::rquickjs::ArrayBuffer::new(s.ctx().clone(), bytes)?;
            Ok(Value::Js(crate::JsHandle(s.keep(buffer.into_value()))))
        })
    }

    /// Calls a JS function a property holds (`SpinBox.textFromValue`).
    /// `None` when `f` is not a function or it threw; the exception is
    /// logged as Qt logs it. [`Engine::try_call_js`] gives the error back
    /// instead.
    pub fn call_js(&self, f: &Value, args: &[Value]) -> Option<Value> {
        let Value::Js(h) = f else {
            return None;
        };
        let r = h.0.clone();
        let args: Vec<JsValue> = args.iter().map(|a| self.to_js(a)).collect();
        self.run_js("call", |s| {
            let out = s.call_ref(&r, &JsValue::Undefined, &args)?;
            Ok(self.js_to_value(s, out, &crate::TypeTag::Var))
        })
    }

    /// [`Engine::call_js`] for a caller that reports the failure itself:
    /// the thrown error (its message, where it was thrown and the QML
    /// trace) or [`JsError::NotCallable`] comes back, and nothing is
    /// logged.
    pub fn try_call_js(&self, f: &Value, args: &[Value]) -> Result<Value, JsError> {
        self.try_call(&JsValue::Undefined, f, args)
    }

    /// [`Engine::call_value`] for a caller that reports the failure itself,
    /// as [`Engine::try_call_js`].
    pub fn try_call_value(
        &self,
        this: ObjectId,
        func: &Value,
        args: &[Value],
    ) -> Result<Value, JsError> {
        self.try_call(&JsValue::Object(crate::js::obj_to_u64(this)), func, args)
    }

    fn try_call(&self, this: &JsValue, f: &Value, args: &[Value]) -> Result<Value, JsError> {
        let Value::Js(h) = f else {
            return Err(JsError::NotCallable);
        };
        if !self.is_callable(f) {
            return Err(JsError::NotCallable);
        }
        let r = h.0.clone();
        let args: Vec<JsValue> = args.iter().map(|a| self.to_js(a)).collect();
        self.try_run_js("call", |s| {
            let out = s.call_ref(&r, this, &args)?;
            Ok(self.js_to_value(s, out, &crate::TypeTag::Var))
        })
    }

    /// Calls a JS function a property holds with `this` bound to `this`
    /// (`CheckBox.nextCheckState`). `None` when it is not a function or it
    /// threw, logged as [`Engine::call_js`] logs it;
    /// [`Engine::try_call_value`] gives the error back instead.
    pub fn call_value(&self, this: ObjectId, func: &Value, args: &[Value]) -> Option<Value> {
        let Value::Js(h) = func else {
            return None;
        };
        let r = h.0.clone();
        let this_js = JsValue::Object(crate::js::obj_to_u64(this));
        let js_args: Vec<JsValue> = args.iter().map(|a| self.to_js(a)).collect();
        self.run_js("callback", |s| {
            let out = s.call_ref(&r, &this_js, &js_args)?;
            Ok(self.js_to_value(s, out, &crate::TypeTag::Var))
        })
    }
}

/// `foo` → `onFoo`.
pub fn handler_name(signal: &str) -> String {
    let mut c = signal.chars();
    match c.next() {
        Some(f) => format!("on{}{}", f.to_uppercase(), c.as_str()),
        None => "on".into(),
    }
}

/// The meta of a native type, as a [`crate::MetaRef`].
trait MetaRefOf {
    fn meta_ref() -> crate::MetaRef;
}

impl<T: LjosType> MetaRefOf for T {
    fn meta_ref() -> crate::MetaRef {
        crate::MetaRef::Static(T::static_meta())
    }
}
