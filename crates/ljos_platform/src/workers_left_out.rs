//! What a build without the `js` feature has in place of `WorkerScript`
//! and `Worker`: a worker runs a script on a thread of its own, and with
//! no JS engine there is nothing to run it, so neither type is registered.
//!
//! The functions below stand in for the workers' own, for hosts that give
//! a program's workers time (a test's driver) and are built either way: a
//! program without workers has none to wait on.

use std::time::Duration;

use ljos_engine::Engine;

/// In place of `QtQml`'s `WorkerScript` and `QtQml.WorkerScript`'s.
pub(crate) fn register_worker_script(_engine: &Engine) {}

/// In place of `Ljos.Core`'s `Worker`.
pub(crate) fn register_worker(_engine: &Engine) {}

/// Whether `engine` has a worker: never, in a build without them.
pub fn has_workers(_engine: &Engine) -> bool {
    false
}

/// How many of `engine`'s workers are running: none, in a build without
/// them.
pub fn running_workers(_engine: &Engine) -> usize {
    0
}

/// Lets `engine`'s workers run for up to `budget`: there are none to wait
/// on, so every one has answered.
pub fn let_workers_run(_engine: &Engine, _budget: Duration) -> bool {
    true
}
