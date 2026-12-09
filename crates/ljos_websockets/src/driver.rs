//! The Engine thread's side: which socket has which connection, and what
//! each connection's news does to its socket.
//!
//! Every connection a socket opens gets a new generation. News from an
//! older one (a connection being let go while a new `url` opens) finds a
//! socket that has moved on, and is dropped.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use ljos_engine::{Engine, ObjectId, Value};
use ljos_platform::{LiveSource, Platform, is_started, live_source};
use tokio::task::AbortHandle;

use crate::Network;
use crate::net::{self, Event, Out, Outbox, Refused};
use crate::types::{WebSocket, status};

/// Qt 6.11: what a send on a socket that is not open says.
const NOT_OPEN: &str = "Messages can only be sent when the socket is open.";
/// What a send says when its peer has not taken enough of what was sent
/// before (`net::OUTBOX_BUDGET`). The socket stays open: the peer may
/// catch up.
const FULL: &str = "The message was not sent: the peer has not yet taken what was sent before.";

#[derive(Default)]
pub(crate) struct Hub {
    socks: RefCell<HashMap<ObjectId, Sock>>,
    /// Sockets past their completion: those Ljos.Lifecycle reaches.
    known: RefCell<HashSet<ObjectId>>,
    generation: Cell<u64>,
    network: Cell<Network>,
}

struct Sock {
    generation: u64,
    url: String,
    /// Taken to close the connection: the task sends a close frame when
    /// the channel ends.
    out: Option<Outbox>,
    abort: AbortHandle,
    open: bool,
    /// While it is held, the application has a source of news the harness
    /// gives real time to (`ljos_platform::live_source`).
    _live: LiveSource,
}

impl Sock {
    /// Lets the connection go, telling the application nothing: an open
    /// one closes with a close frame, one still opening stops at once.
    fn let_go(self) {
        if !self.open {
            self.abort.abort();
        }
    }
}

fn hub(e: &Engine) -> Rc<Hub> {
    e.extension::<Hub>()
}

pub(crate) fn set_network(e: &Engine, network: Network) {
    hub(e).network.set(network);
}

pub(crate) fn completed(e: &Engine, me: ObjectId) {
    hub(e).known.borrow_mut().insert(me);
    follow(e, me);
}

/// Connects, reconnects or closes `me` to match its `url`, its `active`
/// and whether the application is started.
pub(crate) fn follow(e: &Engine, me: ObjectId) {
    let hub = hub(e);
    if !hub.known.borrow().contains(&me) {
        return;
    }
    let Ok((active, url)) = e.with(me, |w: &WebSocket| (w.active, w.url.0.to_string())) else {
        return;
    };
    if !active || url.is_empty() || !is_started(e) {
        close(e, me);
        return;
    }
    let old = {
        let mut socks = hub.socks.borrow_mut();
        match socks.get(&me) {
            Some(s) if s.url == url && s.out.is_some() => return,
            _ => socks.remove(&me),
        }
    };
    if let Some(s) = old {
        s.let_go();
    }
    open(e, &hub, me, url);
}

fn open(e: &Engine, hub: &Hub, me: ObjectId, url: String) {
    let generation = hub.generation.get() + 1;
    hub.generation.set(generation);
    let deliver: net::Deliver =
        Arc::new(move |e: &Engine, event| arrived(e, me, generation, event));
    let protocols = e
        .with(me, |w: &WebSocket| w.requested_subprotocols.0.clone())
        .unwrap_or_default();
    let connection = net::connect(
        url.clone(),
        protocols,
        hub.network.get(),
        Platform::of(e).handle(),
        deliver,
    );
    hub.socks.borrow_mut().insert(
        me,
        Sock {
            generation,
            url,
            out: Some(connection.out),
            abort: connection.abort,
            open: false,
            _live: live_source(e),
        },
    );
    let _ = e.set_internal(me, WebSocket::ERROR_STRING, String::new());
    if current(hub, me, generation) {
        let _ = e.set_internal(me, WebSocket::STATUS, status::CONNECTING);
    }
}

fn current(hub: &Hub, me: ObjectId, generation: u64) -> bool {
    hub.socks
        .borrow()
        .get(&me)
        .is_some_and(|s| s.generation == generation)
}

/// Closes `me`'s connection, if it has one: an open one says `Closing`
/// until the server answers the close frame, one still opening is
/// `Closed` at once.
fn close(e: &Engine, me: ObjectId) {
    let hub = hub(e);
    let mut socks = hub.socks.borrow_mut();
    let Some(s) = socks.get_mut(&me) else {
        return;
    };
    if s.out.is_none() {
        return;
    }
    if s.open {
        s.out = None;
        drop(socks);
        let _ = e.set_internal(me, WebSocket::STATUS, status::CLOSING);
    } else if let Some(s) = socks.remove(&me) {
        drop(socks);
        s.let_go();
        // What an earlier url's connection negotiated goes too.
        closed(e, &hub, me);
    }
}

/// `me` is closed. Qt 6.11: what was negotiated is forgotten first. A
/// handler of that which opened the socket again keeps what it opened.
fn closed(e: &Engine, hub: &Hub, me: ObjectId) {
    let _ = e.set_internal(me, WebSocket::NEGOTIATED_SUBPROTOCOL, String::new());
    if !reopened(hub, me) {
        let _ = e.set_internal(me, WebSocket::STATUS, status::CLOSED);
    }
}

fn arrived(e: &Engine, me: ObjectId, generation: u64, event: Event) {
    let hub = hub(e);
    if !current(&hub, me, generation) {
        return;
    }
    match event {
        Event::Opened(protocol) => {
            if let Some(s) = hub.socks.borrow_mut().get_mut(&me) {
                s.open = true;
            }
            let _ = e.set_internal(me, WebSocket::STATUS, status::OPEN);
            // Qt 6.11: open, then what was negotiated.
            if current(&hub, me, generation) {
                let _ = e.set_internal(me, WebSocket::NEGOTIATED_SUBPROTOCOL, protocol);
            }
        }
        Event::Text(text) => {
            let _ = e.emit_by_name(me, "textMessageReceived", &[Value::from(text.as_str())]);
        }
        Event::Binary(bytes) => {
            if let Some(buffer) = e.js_array_buffer(bytes) {
                let _ = e.emit_by_name(me, "binaryMessageReceived", &[buffer]);
            }
        }
        Event::Pong(took, payload) => {
            if let Some(buffer) = e.js_array_buffer(payload) {
                let _ = e.emit_by_name(me, "pong", &[Value::from(took), buffer]);
            }
        }
        Event::Closed => {
            hub.socks.borrow_mut().remove(&me);
            // Closed by the server, an open socket says it is closing
            // first, as one closed by its application does.
            if e.with(me, |w: &WebSocket| w.status)
                .is_ok_and(|s| s == status::OPEN)
            {
                let _ = e.set_internal(me, WebSocket::STATUS, status::CLOSING);
            }
            if !reopened(&hub, me) {
                closed(e, &hub, me);
            }
        }
        Event::Failed(why) => {
            hub.socks.borrow_mut().remove(&me);
            // Qt 6.11: the error is said, then the socket is closed and the
            // reason cleared. Each change is heard by handlers, and one
            // that opened the socket again (a new `url`) keeps what it
            // opened: nothing after it is said.
            let _ = e.set_internal(me, WebSocket::ERROR_STRING, why);
            if !reopened(&hub, me) {
                let _ = e.set_internal(me, WebSocket::STATUS, status::ERROR);
            }
            if !reopened(&hub, me) {
                let _ = e.set_internal(me, WebSocket::ERROR_STRING, String::new());
            }
            if !reopened(&hub, me) {
                closed(e, &hub, me);
            }
        }
    }
}

/// Which connection `me` has, if any.
fn generation_of(hub: &Hub, me: ObjectId) -> Option<u64> {
    hub.socks.borrow().get(&me).map(|s| s.generation)
}

/// Whether a handler, told of a change, opened `me` again.
fn reopened(hub: &Hub, me: ObjectId) -> bool {
    hub.socks.borrow().contains_key(&me)
}

fn send(e: &Engine, me: ObjectId, len: usize, out: Out) -> f64 {
    let hub = hub(e);
    let sent = hub
        .socks
        .borrow()
        .get(&me)
        .filter(|s| s.open)
        .and_then(|s| s.out.as_ref())
        .map_or(Err(Refused::Gone), |tx| tx.send(out));
    match sent {
        Ok(()) => len as f64,
        Err(Refused::Full) => {
            let _ = e.set_internal(me, WebSocket::ERROR_STRING, FULL.to_owned());
            0.0
        }
        Err(Refused::Gone) => {
            let before = generation_of(&hub, me);
            let _ = e.set_internal(me, WebSocket::ERROR_STRING, NOT_OPEN.to_owned());
            // A handler of the reason that opened the socket keeps what it
            // opened.
            if generation_of(&hub, me) == before {
                let _ = e.set_internal(me, WebSocket::STATUS, status::ERROR);
            }
            0.0
        }
    }
}

pub(crate) fn send_text(e: &Engine, me: ObjectId, text: String) -> f64 {
    send(e, me, text.len(), Out::Text(text))
}

pub(crate) fn send_binary(e: &Engine, me: ObjectId, bytes: Vec<u8>) -> f64 {
    send(e, me, bytes.len(), Out::Binary(bytes))
}

pub(crate) fn ping(e: &Engine, me: ObjectId, payload: Vec<u8>) {
    send(e, me, payload.len(), Out::Ping(payload));
}

/// The application was shown or hidden: every socket follows.
pub(crate) fn lifecycle(e: &Engine, _started: bool) {
    let known: Vec<ObjectId> = hub(e).known.borrow().iter().copied().collect();
    for me in known {
        follow(e, me);
    }
}

pub(crate) fn destroyed(e: &Engine, objs: &[ObjectId]) {
    let hub = hub(e);
    for me in objs {
        hub.known.borrow_mut().remove(me);
        let gone = hub.socks.borrow_mut().remove(me);
        if let Some(s) = gone {
            s.let_go();
        }
    }
}
