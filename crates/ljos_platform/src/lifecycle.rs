//! Whether the application is started: whether its user can see it.
//!
//! A source that costs while it runs (a WebSocket's connection, a
//! subscription to a server) follows this, as ARCHITECTURE.md §8.2 asks: it
//! stops when the application stops and starts again when it starts, so a
//! hidden application holds nothing open it cannot show. The host says
//! which it is ([`set_started`]): a desktop when no window of the
//! application is shown, a phone when its user leaves the application. An
//! application is started until its host says otherwise.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_engine::Engine;

type Listener = Rc<dyn Fn(&Engine, bool)>;

#[derive(Default)]
struct Lifecycle {
    stopped: Cell<bool>,
    listeners: RefCell<Vec<Listener>>,
}

/// Whether the application is started: shown to its user, in front or
/// behind another application's window.
pub fn is_started(engine: &Engine) -> bool {
    !engine.extension::<Lifecycle>().stopped.get()
}

/// The host says whether the application is started. Each listener
/// ([`on_lifecycle`]) is told of a change, once.
pub fn set_started(engine: &Engine, started: bool) {
    let lifecycle = engine.extension::<Lifecycle>();
    if lifecycle.stopped.replace(!started) == !started {
        return;
    }
    // A listener may start or stop sources that listen in their turn.
    let listeners = lifecycle.listeners.borrow().clone();
    for listener in listeners {
        listener(engine, started);
    }
}

/// Calls `f` with whether the application is started, each time that
/// changes: once a module, not once an object, as a module's sources are
/// its own to find.
pub fn on_lifecycle(engine: &Engine, f: impl Fn(&Engine, bool) + 'static) {
    engine
        .extension::<Lifecycle>()
        .listeners
        .borrow_mut()
        .push(Rc::new(f));
}
