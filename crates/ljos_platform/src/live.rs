//! Sources the world outside speaks through in its own time: an open
//! connection to a server, which may send at any moment.
//!
//! The application waits for them without working, as it waits for a
//! worker. A harness whose clock is its own gives them the time it lets
//! pass, in real time ([`crate::let_workers_run`]): a server answers on
//! the wall clock, not on the scenario's.

use std::cell::Cell;
use std::rc::Rc;

use ljos_engine::Engine;

#[derive(Default)]
struct Live {
    open: Rc<Cell<usize>>,
}

/// One live source, counted while it is held.
#[derive(Debug)]
pub struct LiveSource(Rc<Cell<usize>>);

impl Drop for LiveSource {
    fn drop(&mut self) {
        self.0.set(self.0.get().saturating_sub(1));
    }
}

/// Counts a source as live until what is returned is dropped.
pub fn live_source(engine: &Engine) -> LiveSource {
    let open = Rc::clone(&engine.extension::<Live>().open);
    open.set(open.get() + 1);
    LiveSource(open)
}

/// Whether any source of the engine is live.
pub fn has_live_sources(engine: &Engine) -> bool {
    engine.extension::<Live>().open.get() > 0
}
