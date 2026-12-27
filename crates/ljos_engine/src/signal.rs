//! Signals and connections (ARCHITECTURE.md §6.2).
//!
//! Handlers run synchronously, inside [`Engine::emit`], in connection
//! order, untracked. A property's change signal (`widthChanged`) is not
//! emitted by hand: connecting to it subscribes to the property's reactive
//! node ([`ljos_reactive::Graph::watch`]), so it fires exactly when the
//! graph says the value changed, after the write that changed it and in
//! the graph's flush order.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::cell::Cell;

use ljos_reactive::NodeId;
use ljos_runtime::slots::{SecondaryTable, Table};
use smallvec::SmallVec;

use crate::engine::{Engine, Tracking};
use crate::error::EngineError;
use crate::ids::{ConnectionId, ObjectId, SignalIndex};
use crate::object::TypeKey;
use crate::value::Value;

/// Where a handler of a change signal runs among the bindings that read the
/// property, as in Qt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Order {
    /// One a document gives the object itself (`onWidthChanged:`): it
    /// runs first and reads those bindings as they were
    /// ([`Graph::watch_ahead`]).
    ///
    /// [`Graph::watch_ahead`]: ljos_reactive::Graph::watch_ahead
    Own,
    /// Such a handler, connected while the object is being made: it is
    /// told of the first value of a binding that has not run yet
    /// ([`Graph::watch_ahead_unrun`]).
    ///
    /// [`Graph::watch_ahead_unrun`]: ljos_reactive::Graph::watch_ahead_unrun
    OwnMade,
    /// One native code makes: in the graph's order.
    Made,
    /// One QML connects later (`Connections`, `connect()`): it runs after
    /// them and their own handlers ([`Graph::watch_behind`]).
    ///
    /// [`Graph::watch_behind`]: ljos_reactive::Graph::watch_behind
    Later,
}

/// A signal handler: the engine and the signal's arguments.
pub type Handler = Rc<dyn Fn(&Engine, &[Value])>;

pub(crate) struct Connection {
    pub(crate) sender: ObjectId,
    pub(crate) signal: SignalIndex,
    pub(crate) receiver: Option<ObjectId>,
    pub(crate) handler: Handler,
    /// The graph subscription behind a change-signal connection.
    pub(crate) watch: Option<NodeId>,
    /// Of a handler the document gives the object itself: how many stand
    /// in for it now ([`Engine::stand_in_handler`]). It runs at none.
    stood_in: Option<Rc<Cell<u32>>>,
    /// Of a stand-in: those it silences while it is connected.
    silences: Vec<Rc<Cell<u32>>>,
}

#[derive(Default)]
pub(crate) struct Signals {
    conns: Table<ConnectionId, Connection>,
    /// Connections per object, as sender or receiver.
    by_object: SecondaryTable<ObjectId, SmallVec<[ConnectionId; 2]>>,
}

impl Signals {
    fn link(&mut self, obj: ObjectId, id: ConnectionId) {
        // An object gone since takes no connection: insert refuses its key.
        if let Some(ids) = self.by_object.get_mut(obj) {
            ids.push(id);
        } else {
            self.by_object.insert(obj, SmallVec::from_elem(id, 1));
        }
    }

    fn unlink(&mut self, obj: ObjectId, id: ConnectionId) {
        if let Some(v) = self.by_object.get_mut(obj) {
            v.retain(|c| *c != id);
        }
    }

    fn insert(&mut self, c: Connection) -> ConnectionId {
        let (sender, receiver) = (c.sender, c.receiver);
        let id = self.conns.insert(c);
        self.link(sender, id);
        if let Some(r) = receiver.filter(|r| *r != sender) {
            self.link(r, id);
        }
        id
    }

    fn remove(&mut self, id: ConnectionId) -> Option<Connection> {
        let c = self.conns.remove(id)?;
        for s in &c.silences {
            s.set(s.get().saturating_sub(1));
        }
        self.unlink(c.sender, id);
        if let Some(r) = c.receiver {
            self.unlink(r, id);
        }
        Some(c)
    }

    /// Whether one of `objects` has a handler for `destroyed`.
    pub(crate) fn any_destroyed_handler(&self, objects: &[ObjectId]) -> bool {
        objects.iter().any(|obj| {
            self.by_object.get(*obj).is_some_and(|ids| {
                ids.iter().any(|id| {
                    self.conns
                        .get(*id)
                        .is_some_and(|c| c.sender == *obj && c.signal == SignalIndex::DESTROYED)
                })
            })
        })
    }

    /// Takes out the `destroyed` connections of `objects`, in their
    /// order and then in connection order, so that each runs once.
    pub(crate) fn take_destroyed(&mut self, objects: &[ObjectId]) -> Vec<(ObjectId, Handler)> {
        let mut out = Vec::new();
        for obj in objects {
            let ids: SmallVec<[ConnectionId; 2]> = match self.by_object.get(*obj) {
                Some(ids) => ids
                    .iter()
                    .copied()
                    .filter(|id| {
                        self.conns
                            .get(*id)
                            .is_some_and(|c| c.sender == *obj && c.signal == SignalIndex::DESTROYED)
                    })
                    .collect(),
                None => continue,
            };
            for id in ids {
                if let Some(c) = self.remove(id) {
                    out.push((*obj, c.handler));
                }
            }
        }
        out
    }

    /// Drops every connection that involves one of `objects`.
    pub(crate) fn remove_objects(&mut self, objects: &[ObjectId]) -> Vec<Connection> {
        let mut out = Vec::new();
        for obj in objects {
            let Some(ids) = self.by_object.remove(*obj) else {
                continue;
            };
            for id in ids {
                if let Some(c) = self.remove(id) {
                    out.push(c);
                }
            }
        }
        out
    }
}

impl Engine {
    pub fn signal_index(&self, obj: ObjectId, name: &str) -> Result<SignalIndex, EngineError> {
        let store = self.inner.store.borrow();
        let h = store
            .objects
            .get(obj)
            .ok_or_else(|| EngineError::dead(obj))?;
        h.meta
            .signal_index(name)
            .or((name == "destroyed").then_some(SignalIndex::DESTROYED))
            .ok_or_else(|| EngineError::UnknownSignal {
                ty: h.meta.name.to_string(),
                name: name.into(),
            })
    }

    /// Connects `handler` to `obj`'s `signal`. Every object has
    /// [`SignalIndex::DESTROYED`] (`"destroyed"` by name), whose handler
    /// runs once as the object is destroyed.
    pub fn connect(
        &self,
        obj: ObjectId,
        signal: SignalIndex,
        handler: impl Fn(&Engine, &[Value]) + 'static,
    ) -> Result<ConnectionId, EngineError> {
        self.connect_impl(obj, signal, None, Rc::new(handler), Order::Made)
    }

    pub fn connect_by_name(
        &self,
        obj: ObjectId,
        name: &str,
        handler: impl Fn(&Engine, &[Value]) + 'static,
    ) -> Result<ConnectionId, EngineError> {
        let s = self.signal_index(obj, name)?;
        self.connect(obj, s, handler)
    }

    /// Like [`Engine::connect`], but dropped when `receiver` is destroyed
    /// too (a `Connections` element, a handler in another component).
    pub fn connect_to(
        &self,
        obj: ObjectId,
        signal: SignalIndex,
        receiver: ObjectId,
        handler: impl Fn(&Engine, &[Value]) + 'static,
    ) -> Result<ConnectionId, EngineError> {
        if !self.is_alive(receiver) {
            return Err(EngineError::DeadObject(receiver));
        }
        self.connect_impl(obj, signal, Some(receiver), Rc::new(handler), Order::Made)
    }

    /// [`Engine::connect_to`] in the order Qt runs a QML handler of a
    /// change signal in: before the bindings that read the property, for
    /// one a document gives the object itself; after them, for one
    /// connected later.
    pub(crate) fn connect_ordered(
        &self,
        obj: ObjectId,
        signal: SignalIndex,
        receiver: Option<ObjectId>,
        handler: Handler,
        order: Order,
    ) -> Result<ConnectionId, EngineError> {
        if let Some(r) = receiver
            && !self.is_alive(r)
        {
            return Err(EngineError::DeadObject(r));
        }
        self.connect_impl(obj, signal, receiver, handler, order)
    }

    /// Connects `handler` in place of the handlers the document gives
    /// `obj` itself for `signal` (and of the stand-ins before it): those
    /// do not run until the connection is gone. A `PropertyChanges`
    /// does this with the handler it is given, as Qt's does.
    pub fn stand_in_handler(
        &self,
        obj: ObjectId,
        signal: SignalIndex,
        handler: impl Fn(&Engine, &[Value]) + 'static,
    ) -> Result<ConnectionId, EngineError> {
        let id = self.connect_impl(obj, signal, None, Rc::new(handler), Order::Own)?;
        let mut signals = self.inner.signals.borrow_mut();
        let own: Vec<Rc<Cell<u32>>> = signals
            .by_object
            .get(obj)
            .into_iter()
            .flatten()
            .filter(|c| **c != id)
            .filter_map(|c| signals.conns.get(*c))
            .filter(|c| c.sender == obj && c.signal == signal)
            .filter_map(|c| c.stood_in.clone())
            .collect();
        for s in &own {
            s.set(s.get() + 1);
        }
        if let Some(c) = signals.conns.get_mut(id) {
            c.silences = own;
        }
        Ok(id)
    }

    fn connect_impl(
        &self,
        obj: ObjectId,
        signal: SignalIndex,
        receiver: Option<ObjectId>,
        handler: Handler,
        order: Order,
    ) -> Result<ConnectionId, EngineError> {
        let stood_in = matches!(order, Order::Own | Order::OwnMade).then(|| Rc::new(Cell::new(0)));
        let handler: Handler = match &stood_in {
            Some(s) => {
                let s = s.clone();
                Rc::new(move |e: &Engine, args: &[Value]| {
                    if s.get() == 0 {
                        handler(e, args);
                    }
                })
            }
            None => handler,
        };
        let notify_of = {
            let store = self.inner.store.borrow();
            let h = store
                .objects
                .get(obj)
                .ok_or_else(|| EngineError::dead(obj))?;
            // Whoever connects, a handler in a document or a script's
            // `Component.destruction.connect`: from here on what goes is
            // told.
            if crate::qtqml::is_destruction(&h.meta, signal) {
                self.inner.destruction_handlers.set(true);
            }
            match h.meta.signal(signal) {
                Some(_) => h.meta.notifies(signal),
                None if signal == SignalIndex::DESTROYED => None,
                None => {
                    return Err(EngineError::UnknownSignal {
                        ty: h.meta.name.to_string(),
                        name: format!("#{}", signal.0),
                    });
                }
            }
        };
        let watch = match notify_of {
            Some(prop) => {
                self.tell_watched(obj, prop);
                let n = self.watched_node(obj, prop, order == Order::OwnMade)?;
                let scope = self.ensure_scope(obj)?;
                let weak = Rc::downgrade(&self.inner);
                let h = handler.clone();
                let run = move |_: &_, v: &Value| {
                    if let Some(inner) = weak.upgrade() {
                        let engine = Engine::from_inner(inner);
                        let _t = Tracking::pause(&engine.inner.tracking);
                        // The new value goes along: Qt's change signals
                        // carry it (`textChanged(text)`), and a handler
                        // compiled against Qt's description names it. One
                        // that names nothing ignores it.
                        let args = core::slice::from_ref(v);
                        // A panic ends this handler only (fault.rs).
                        engine.guarded(receiver.unwrap_or(obj), || h(&engine, args));
                    }
                };
                let g = &self.inner.graph;
                Some(match order {
                    Order::Own => g.watch_ahead(scope, n, run)?,
                    Order::OwnMade => g.watch_ahead_unrun(scope, n, run)?,
                    Order::Made => g.watch(scope, n, run)?,
                    Order::Later => g.watch_behind(scope, n, run)?,
                })
            }
            None => None,
        };
        Ok(self.inner.signals.borrow_mut().insert(Connection {
            sender: obj,
            signal,
            receiver,
            handler,
            watch,
            stood_in,
            silences: Vec::new(),
        }))
    }

    /// Removes a connection. Returns false if it was already gone. A
    /// handler disconnected during an emission is not called afterwards.
    pub fn disconnect(&self, id: ConnectionId) -> bool {
        let c = self.inner.signals.borrow_mut().remove(id);
        match c {
            Some(c) => {
                if let Some(w) = c.watch {
                    let _ = self.inner.graph.dispose(w);
                }
                drop(c);
                true
            }
            None => false,
        }
    }

    /// Emits `signal` on `obj`: calls its handlers now, in connection
    /// order. Arguments are coerced to the declared parameter types where
    /// they can be. Emitting a change signal notifies the property.
    pub fn emit(
        &self,
        obj: ObjectId,
        signal: SignalIndex,
        args: &[Value],
    ) -> Result<(), EngineError> {
        let (notify_of, mut args) = {
            let store = self.inner.store.borrow();
            let h = store
                .objects
                .get(obj)
                .ok_or_else(|| EngineError::dead(obj))?;
            let s = h
                .meta
                .signal(signal)
                .ok_or_else(|| EngineError::UnknownSignal {
                    ty: h.meta.name.to_string(),
                    name: format!("#{}", signal.0),
                })?;
            let mut out: SmallVec<[Value; 4]> = args.iter().cloned().collect();
            for (i, (_, ty)) in s.params.iter().enumerate() {
                match out.get_mut(i) {
                    Some(v) => {
                        if let Ok(c) = ty.coerce_argument(v) {
                            *v = c;
                        }
                    }
                    None => out.push(Value::Undefined),
                }
            }
            (h.meta.notifies(signal), out)
        };
        self.objects_in_args(obj, signal, &mut args);
        if let Some(prop) = notify_of {
            return self.notify(obj, prop);
        }
        self.tell_trace(obj, signal, &args);
        let ids: SmallVec<[ConnectionId; 4]> = {
            let signals = self.inner.signals.borrow();
            match signals.by_object.get(obj) {
                Some(ids) => ids
                    .iter()
                    .copied()
                    .filter(|id| {
                        signals
                            .conns
                            .get(*id)
                            .is_some_and(|c| c.sender == obj && c.signal == signal)
                    })
                    .collect(),
                None => return Ok(()),
            }
        };
        for id in ids {
            let handler = self
                .inner
                .signals
                .borrow()
                .conns
                .get(id)
                .map(|c| (c.handler.clone(), c.receiver));
            if let Some((h, receiver)) = handler {
                // A panic ends this handler only (fault.rs).
                self.guarded(receiver.unwrap_or(obj), || {
                    self.untrack(|| h(self, &args));
                });
            }
        }
        Ok(())
    }

    pub fn emit_by_name(
        &self,
        obj: ObjectId,
        name: &str,
        args: &[Value],
    ) -> Result<(), EngineError> {
        let s = self.signal_index(obj, name)?;
        self.emit(obj, s, args)
    }

    /// Emits a signal of the native type `owner` (generated `emit_*`
    /// helpers), checking `obj` is one.
    pub fn emit_typed(
        &self,
        obj: ObjectId,
        owner: &TypeKey,
        signal: SignalIndex,
        args: &[Value],
    ) -> Result<(), EngineError> {
        self.check_owner(obj, owner)?;
        self.emit(obj, signal, args)
    }

    /// Whether anything is connected to `obj`'s `signal`. For a signal
    /// whose event counts as taken once a handler has seen it (the
    /// per-key signals of `Keys`), where "no handler" must not take it.
    pub fn signal_connected(&self, obj: ObjectId, signal: SignalIndex) -> bool {
        let signals = self.inner.signals.borrow();
        signals.by_object.get(obj).is_some_and(|ids| {
            ids.iter().any(|id| {
                signals
                    .conns
                    .get(*id)
                    .is_some_and(|c| c.sender == obj && c.signal == signal)
            })
        })
    }

    /// Whether `obj` sends or receives through any connection: none of
    /// its signals is heard when it has none, which is said without
    /// finding a signal by its name.
    pub fn any_connection(&self, obj: ObjectId) -> bool {
        let signals = self.inner.signals.borrow();
        signals
            .by_object
            .get(obj)
            .is_some_and(|ids| !ids.is_empty())
    }

    /// Number of live connections.
    pub fn connection_count(&self) -> usize {
        self.inner.signals.borrow().conns.len()
    }
}
