//! What a build without the `worker` feature registers in place of
//! `WorkerScript` and `Worker`: no types, and a reason. A shaken build
//! leaves the workers out when none of its QML reaches them
//! (docs/research/14-tree-shaking.md S5), so a file that makes one anyway
//! (one the build could not read, or a module loaded later) fails to load
//! saying how to build them in, never with a bare "not installed".
//!
//! The functions below it stand in for the workers' own, for hosts that
//! give a program's workers time (a test's driver) and are built either
//! way: a program without workers has none to wait on.

// With the feature on, registration takes the workers' own parts and
// nothing calls the registrations here; the stand-ins are still compiled,
// so a change to them is checked in every build.
#![cfg_attr(feature = "worker", allow(dead_code))]

use std::time::Duration;

use ljos_engine::Engine;

/// Why a `WorkerScript` or a `Worker` is not here, after the error's
/// "module … is not installed: " or "type … is not in module …: ".
pub(crate) const HINT: &str = "its workers were left out of this build, as none of its QML \
                               reached them. Build them in with --with worker (the feature \
                               `worker` of `ljos`)";

/// In place of `QtQml`'s `WorkerScript` and `QtQml.WorkerScript`'s.
pub(crate) fn register_worker_script(engine: &Engine) {
    engine.register_module_hint("QtQml.WorkerScript", HINT);
    engine.register_type_hint("QtQml", "WorkerScript", HINT);
}

/// In place of `Ljos.Core`'s `Worker`.
pub(crate) fn register_worker(engine: &Engine) {
    engine.register_type_hint("Ljos.Core", "Worker", HINT);
}

/// Whether `engine` has a worker: never, in a build without them.
pub fn has_workers(_engine: &Engine) -> bool {
    false
}

/// How many of `engine`'s workers are running: none, in a build without
/// them.
pub fn running_workers(_engine: &Engine) -> usize {
    0
}

/// Whether every worker has answered: there are none that could not have.
pub fn workers_at_rest(_engine: &Engine) -> bool {
    true
}

/// Lets `engine`'s workers run for up to `budget`: there are none to wait
/// on, so every one has answered.
pub fn let_workers_run(_engine: &Engine, _budget: Duration) -> bool {
    true
}

/// [`let_workers_run`] with something else to stop for: there are none to
/// wait on.
pub fn let_workers_run_until(
    _engine: &Engine,
    _budget: Duration,
    _done: &mut dyn FnMut(&Engine) -> bool,
) -> bool {
    true
}
