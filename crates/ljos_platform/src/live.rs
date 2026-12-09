//! Sources the world outside speaks through in its own time: an open
//! connection to a server, which may send at any moment.
//!
//! The application waits for them without working, as it waits for a
//! worker. A harness whose clock is its own gives them the time it lets
//! pass, in real time ([`let_live_sources_run`]): a server answers on the
//! wall clock, not on the scenario's.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use ljos_engine::Engine;

use crate::Platform;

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

/// Lets the engine's live sources run in real time until the deadline
/// `until` gives, delivering what they say as it arrives, held answers or
/// not; sooner when the last of them closes. `until` is asked again after
/// each delivery, as what was said may bring the deadline nearer (a timer
/// it started); `None` ends the wait. An engine without a live source
/// returns at once. True unless the deadline passed.
///
/// For a harness whose clock is its own, between two of its stops: a
/// server may speak at any moment, so it is given the time that passes
/// before the application's next timer, not all of it up front, or an
/// answer to what the application sent at one timer would arrive only
/// after the next had fired.
pub fn let_live_sources_run(
    engine: &Engine,
    until: &mut dyn FnMut(&Engine) -> Option<Instant>,
) -> bool {
    if !has_live_sources(engine) {
        return true;
    }
    Platform::of(engine).deliver_while(engine, &mut |e| {
        if has_live_sources(e) { until(e) } else { None }
    })
}
