//! `Controller` (Ljos.Core): a non-visual object that acts on the item it
//! is declared in, its host (docs/DIALECT.md §4.20).
//!
//! Its lifecycle is three signals. `attached(host)` runs once the host is
//! complete: after the host's own `Component.onCompleted`, so what the
//! host sets up there is set up, or at once for a Controller put into a
//! host that is complete already: made in it, or put in its `data`.
//! `detached()` runs as the Controller is destroyed, which its host's
//! destruction does too, or as it leaves its host for another: one put in
//! the `data` of another item acts on that one from then on, and one
//! declared in a popup moves to the popup's new content item. It is
//! attached to the new host.
//! `updated()` runs once after `attached` and then once a frame in which
//! a property of the host changed, before the frame is laid out.
//!
//! What it costs is paid by those that ask: the host's properties are
//! followed only for a Controller that handles `updated`, and a host is
//! told nothing for one that handles none of the three.

use std::cell::{Cell, RefCell};

use ljos_engine::{
    Component, ConnectionId, Cx, Engine, EngineError, LjosList, LjosObject, LjosType, MetaRef,
    ObjectId, QtObject, SignalIndex, ljos_impl,
};
use rustc_hash::FxHashMap;
use smallvec::SmallVec;

use crate::handlers::PointerHandler;
use crate::input::TapHandler;
use crate::item::{is_item, is_unset};
use crate::wheel_handler::WheelHandler;

/// `Controller` (Ljos.Core).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Core", name = "Controller", extends = QtObject, default = "data")]
pub struct Controller {
    #[ljos(base)]
    pub object: QtObject,
    /// The item it is declared in or was last put in the `data` of, or the
    /// host of the Controller it is declared in, or the item a popup it is
    /// declared in keeps its content in, which changes as the popup's
    /// content item is replaced ([`adopt`]). Unset outside all of them.
    #[ljos(notify, readonly, holds = "Item")]
    pub host: Option<ObjectId>,
    /// What is declared in it: other Controllers, gestures, objects of
    /// its own. Those that act on an item act on its host.
    #[ljos(list, holds = "QtObject")]
    pub data: LjosList,
}

#[ljos_impl]
impl Controller {
    /// The host is complete, or the Controller was put into one that is.
    #[ljos(signal)]
    fn attached(host: Option<ObjectId>);
    /// The Controller is going, with its host or alone.
    #[ljos(signal)]
    fn detached();
    /// Once after `attached`, then once a frame in which a property of
    /// the host changed.
    #[ljos(signal)]
    fn updated();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        // Adopted before it was complete: put into a popup that is.
        if let Some(host) = host(e, me) {
            return take(e, me, None, host);
        }
        let Some(host) = host_of(e, me) else {
            return Ok(());
        };
        e.set_internal(me, Controller::HOST, Some(host))?;
        // What acts on an item is found among the item's resources (the
        // gestures are): one declared in a Controller is the host's too.
        let mut owner = e.owner(me);
        while let Some(o) = owner.filter(|o| *o != host) {
            for child in crate::tree::list(e, o, Controller::DATA.index) {
                share_resource(e, host, child)?;
            }
            owner = e.owner(o);
        }
        if listens(e, me) {
            after_host_completes(e, me, host)?;
        }
        Ok(())
    }
}

/// The item `obj` acts on: the one it is declared in, through the
/// Controllers it is declared in. None when what it is declared in is
/// neither. In a window that is its content item.
pub fn host_of(e: &Engine, obj: ObjectId) -> Option<ObjectId> {
    let mut at = e.owner(obj)?;
    loop {
        if is_item(e, at) {
            return Some(crate::window_root::content_of(e, at));
        }
        if !e.inherits(at, Controller::static_meta()) {
            return None;
        }
        at = e.owner(at)?;
    }
}

/// The host a Controller has, once it is complete.
pub fn host(e: &Engine, controller: ObjectId) -> Option<ObjectId> {
    e.get(controller, Controller::HOST).ok().flatten()
}

/// The item a gesture acts on, for its `parent`: its host, or the item
/// that owns it when it has none. What is declared in an object that is no
/// item has none until an item takes it ([`adopt`]), as on Qt.
pub(crate) fn item_of(e: &Engine, gesture: ObjectId) -> Option<ObjectId> {
    host(e, gesture).or_else(|| e.owner(gesture).filter(|o| is_item(e, *o)))
}

/// Gives `obj`, if it is a Controller that does not act on the item that
/// has it already, the item `host` as its host. An item calls this for
/// what is put in its `data`. An object that is not an item but keeps what
/// is declared in it in one (a popup and its content item) calls it for
/// each object declared in it once that item is known, and again when it
/// is replaced. The Controller leaves the item it had, and is detached
/// from it, and is attached to the new one. What is declared in the
/// Controller goes with it.
// Qt 6.11: a pointer handler acts on the item it was last put in the
// `data` of, whichever it was declared in.
pub fn adopt(e: &Engine, obj: ObjectId, host: ObjectId) -> Result<(), EngineError> {
    if !e.inherits(obj, Controller::static_meta()) || !is_item(e, host) {
        return Ok(());
    }
    let had = self::host(e, obj);
    if had == Some(host) {
        return Ok(());
    }
    let complete = e
        .flags(obj)
        .is_some_and(|f| f.contains(ljos_engine::ObjectFlags::COMPLETED));
    // One an item has acts on that item, whatever else lists it: it does
    // already, or it takes that item when it completes.
    if let Some(on) = host_of(e, obj)
        && (!complete || had == Some(on))
    {
        return Ok(());
    }
    e.set_internal(obj, Controller::HOST, Some(host))?;
    // One not complete yet takes its host when it completes.
    if !complete {
        return Ok(());
    }
    if let Some(had) = had {
        Controllers::of(e).detach(e, obj)?;
        leave(e, obj, had)?;
    }
    take(e, obj, had, host)
}

/// A Controller adopted by `host`: it and what is declared in it go among
/// the host's resources and its `data`, and a gesture takes the host for
/// its `parent` and its `target` as it did `had`, the host it had.
fn take(
    e: &Engine,
    me: ObjectId,
    had: Option<ObjectId>,
    host: ObjectId,
) -> Result<(), EngineError> {
    share_resource(e, host, me)?;
    for child in crate::tree::list(e, me, Controller::DATA.index) {
        if e.inherits(child, Controller::static_meta()) {
            adopt(e, child, host)?;
        } else {
            share_resource(e, host, child)?;
        }
    }
    if e.is::<PointerHandler>(me) || e.is::<TapHandler>(me) || e.is::<WheelHandler>(me) {
        follow_host(e, me, had, host)?;
    }
    if listens(e, me) {
        after_host_completes(e, me, host)?;
    }
    Ok(())
}

/// Gives the gesture `me` the item `host` for its `parent`, unless that is
/// an item other than the host it `had`, which somebody gave it. Outside
/// an item it had none, or what it was declared in. Its `target` goes along
/// when it was the parent, or when nobody has given one (`null` is one).
fn follow_host(
    e: &Engine,
    me: ObjectId,
    had: Option<ObjectId>,
    host: ObjectId,
) -> Result<(), EngineError> {
    let (Some(parent), Some(target)) =
        (e.find_property(me, "parent"), e.find_property(me, "target"))
    else {
        return Ok(());
    };
    let object = |p| e.untrack(|| e.read(me, p)).as_object();
    let was = object(parent);
    if was.is_some_and(|p| is_item(e, p) && Some(p) != had) {
        return Ok(());
    }
    let follows = is_unset(e, me, target) || (was.is_some() && object(target) == was);
    for p in [Some(parent), follows.then_some(target)]
        .into_iter()
        .flatten()
    {
        e.write_internal(
            me,
            p,
            ljos_engine::Value::Object(host),
            ljos_engine::WriteKind::Imperative,
        )?;
    }
    Ok(())
}

/// Takes an adopted Controller, and what is declared in it but not
/// adopted with it, out of the resources of the host it had, so that a
/// gesture no longer acts on that item. The Controllers declared in it
/// leave it as they are adopted.
fn leave(e: &Engine, me: ObjectId, had: ObjectId) -> Result<(), EngineError> {
    if !e.is_alive(had) {
        return Ok(());
    }
    crate::tree::forget_resource(e, had, me)?;
    for child in crate::tree::list(e, me, Controller::DATA.index) {
        if !e.inherits(child, Controller::static_meta()) && !is_item(e, child) {
            crate::tree::forget_resource(e, had, child)?;
        }
    }
    Ok(())
}

const ATTACHED: &str = "attached";
const DETACHED: &str = "detached";
const UPDATED: &str = "updated";

/// A signal of the lifecycle. The same index in every derived type: the
/// tables are flattened base first.
fn signal(name: &str) -> SignalIndex {
    Controller::static_meta()
        .signal_index(name)
        .expect("declared by #[ljos_impl]")
}

/// Whether anything is told of the Controller's lifecycle.
fn listens(e: &Engine, me: ObjectId) -> bool {
    [ATTACHED, DETACHED, UPDATED]
        .iter()
        .any(|s| e.signal_connected(me, signal(s)))
}

/// Puts `child` among `host`'s resources, where what acts on an item is
/// looked for, and in its `data`, unless it is an item (which is a child
/// of what it is declared in). The one place a moved Controller is put:
/// `data` is resources and children together, and what reads `data` (a
/// popup's `contentData`, a host handing its Controllers on to the next
/// content item) has to find it there as it finds a declared one.
fn share_resource(e: &Engine, host: ObjectId, child: ObjectId) -> Result<(), EngineError> {
    if is_item(e, child) {
        return Ok(());
    }
    crate::tree::keep_resource(e, host, child)
}

/// Attaches `me` once `host` has run its own completion handlers: at
/// once if it has (the Controller was made into a complete host), or
/// when the host's attached `Component` says it completed.
fn after_host_completes(e: &Engine, me: ObjectId, host: ObjectId) -> Result<(), EngineError> {
    let whole = crate::window_root::declared_with(e, host);
    let complete = e
        .flags(whole)
        .is_some_and(|f| f.contains(ljos_engine::ObjectFlags::COMPLETED));
    if complete {
        return attach(e, me, host);
    }
    let component = e.attached_object(whole, &MetaRef::Static(Component::static_meta()))?;
    let once = Cell::new(false);
    e.connect_to(
        component,
        e.signal_index(component, "completed")?,
        me,
        move |e, _| {
            // Moved to another host before this one completed: that one
            // attaches it.
            if !once.replace(true)
                && e.is_alive(me)
                && e.is_alive(host)
                && self::host(e, me) == Some(host)
            {
                warn(e, attach(e, me, host));
            }
        },
    )?;
    Ok(())
}

fn attach(e: &Engine, me: ObjectId, host: ObjectId) -> Result<(), EngineError> {
    let follows = e.signal_connected(me, signal(UPDATED));
    let controllers = Controllers::of(e);
    let first = controllers.watched.borrow_mut().insert(me);
    if first {
        e.connect(me, SignalIndex::DESTROYED, move |e, _| {
            let controllers = Controllers::of(e);
            controllers.watched.borrow_mut().remove(&me);
            // Going: there is nobody left to tell that the handler failed.
            let _ = controllers.detach(e, me);
        })?;
    }
    controllers.attached.borrow_mut().insert(me, follows);
    Controller::emit_attached(&Cx::new(e, me), Some(host))?;
    if follows && e.is_alive(me) && e.is_alive(host) {
        controllers.follow(e, me, host)?;
    }
    Ok(())
}

fn warn(e: &Engine, r: Result<(), EngineError>) {
    if let Err(err) = r {
        e.warn(format!("Controller: {err}"));
    }
}

/// The Controllers that handle `updated`, by host. Per engine.
#[derive(Default)]
pub(crate) struct Controllers {
    hosts: RefCell<FxHashMap<ObjectId, Followed>>,
    /// Hosts that changed since their Controllers were last told, in the
    /// order they changed.
    due: RefCell<Vec<ObjectId>>,
    /// The host whose Controllers are being told: what they write does
    /// not make it due again.
    telling: Cell<Option<ObjectId>>,
    /// The Controllers attached to a host, each with whether it follows
    /// the host for `updated`.
    attached: RefCell<FxHashMap<ObjectId, bool>>,
    /// The Controllers whose destruction detaches them: connected once,
    /// however many hosts they are attached to in turn.
    watched: RefCell<rustc_hash::FxHashSet<ObjectId>>,
}

#[derive(Default)]
struct Followed {
    controllers: SmallVec<[ObjectId; 2]>,
    /// The host's change signals, connected while a Controller follows.
    connections: Vec<ConnectionId>,
}

impl Controllers {
    fn of(e: &Engine) -> std::rc::Rc<Self> {
        e.extension::<Self>()
    }

    fn follow(&self, e: &Engine, me: ObjectId, host: ObjectId) -> Result<(), EngineError> {
        let first = {
            let mut hosts = self.hosts.borrow_mut();
            let f = hosts.entry(host).or_default();
            f.controllers.push(me);
            f.controllers.len() == 1
        };
        if first {
            let signals: Vec<SignalIndex> = e
                .meta_of(host)
                .map(|m| m.properties.iter().filter_map(|p| p.notify).collect())
                .unwrap_or_default();
            let mut connections = Vec::with_capacity(signals.len());
            for s in signals {
                connections.push(e.connect(host, s, move |e, _| changed(e, host))?);
            }
            if let Some(f) = self.hosts.borrow_mut().get_mut(&host) {
                f.connections = connections;
            }
        }
        // Once after `attached`.
        self.make_due(e, host);
        Ok(())
    }

    /// Detaches `me` from its host if it is attached: as it is destroyed,
    /// or as it leaves the host for another.
    fn detach(&self, e: &Engine, me: ObjectId) -> Result<(), EngineError> {
        let Some(follows) = self.attached.borrow_mut().remove(&me) else {
            return Ok(());
        };
        if follows {
            self.unfollow(e, me);
        }
        Controller::emit_detached(&Cx::new(e, me))
    }

    fn unfollow(&self, e: &Engine, me: ObjectId) {
        let gone = {
            let mut hosts = self.hosts.borrow_mut();
            let Some((&host, f)) = hosts.iter_mut().find(|(_, f)| f.controllers.contains(&me))
            else {
                return;
            };
            f.controllers.retain(|c| *c != me);
            if f.controllers.is_empty() {
                hosts.remove(&host).map(|f| f.connections)
            } else {
                None
            }
        };
        for c in gone.into_iter().flatten() {
            e.disconnect(c);
        }
    }

    fn make_due(&self, e: &Engine, host: ObjectId) {
        if self.telling.get() == Some(host) {
            return;
        }
        let mut due = self.due.borrow_mut();
        if due.contains(&host) {
            return;
        }
        due.push(host);
        drop(due);
        crate::scene::updates_wanted(e);
    }
}

fn changed(e: &Engine, host: ObjectId) {
    Controllers::of(e).make_due(e, host);
}

/// Whether a Controller is to be told its host was updated.
pub(crate) fn pending(e: &Engine) -> bool {
    !Controllers::of(e).due.borrow().is_empty()
}

/// Tells the Controllers of the hosts that changed: once each, in the
/// order the hosts changed. A frame's step, before layout.
pub(crate) fn tell_updated(e: &Engine) {
    let me = Controllers::of(e);
    let due = std::mem::take(&mut *me.due.borrow_mut());
    for host in due {
        let controllers = match me.hosts.borrow().get(&host) {
            Some(f) => f.controllers.clone(),
            None => continue,
        };
        me.telling.set(Some(host));
        e.batch(|| {
            for c in controllers {
                if e.is_alive(c) {
                    warn(e, Controller::emit_updated(&Cx::new(e, c)));
                }
            }
        });
        me.telling.set(None);
    }
}
