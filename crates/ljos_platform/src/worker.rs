//! `Worker` (Ljos.Core, docs/DIALECT.md §4.28): a typed module on a thread
//! of its own. The file names a `.lts` or `.ts` module by a relative path
//! written in place; the compiler checks the module, erases its types and
//! ships it, with what it imports, in the file's compiled form. The worker
//! runs that JavaScript: no TypeScript is parsed at run time (rule 5).
//!
//! It shares `WorkerScript`'s machinery ([`crate::worker_script`]): one
//! worker per owner, retired when what it names changes, stopped when the
//! owner goes, its messages copied by the same rules. What differs is what
//! it runs and how the module answers: the module exports
//! `onMessage(message)`, whose result is posted back, a Promise settled
//! first, and the global `postMessage` posts more.

use ljos_engine::{
    Cx, Engine, EngineError, LjosObject, LogLevel, ObjectId, QtObject, Url, Value, ljos_impl,
};
use ljos_worker::{Api, LoweredScript, Source};

use crate::worker_script::{self, Kind, LOG_CATEGORY};

/// `Worker`.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Core", name = "Worker", extends = QtObject)]
pub struct Worker {
    #[ljos(base)]
    pub object: QtObject,
    /// The module, as the file writes it: `"./sort.lts"`. The checker
    /// reads it from the file, so it is a path written in place.
    #[ljos(notify)]
    pub module: String,
    /// Set once the module has run its top level, or could not (a warning
    /// said why): what was sent before is answered from then on.
    #[ljos(notify, readonly)]
    pub ready: bool,
    /// Why the worker cannot run, empty when it can: the module was not
    /// shipped with the file (named at run time, or the file compiled
    /// without it), or the worker was stopped.
    #[ljos(notify, readonly)]
    pub error: String,
}

#[ljos_impl]
impl Worker {
    /// What the module returned from `onMessage`, or posted with
    /// `postMessage`, copied.
    #[ljos(signal)]
    fn message(message: Value);

    /// Copies `message` to the module's `onMessage`. A worker that cannot
    /// run drops it; `error` says why.
    #[ljos(invokable)]
    fn post_message(cx: &Cx, message: Value) -> Result<(), EngineError> {
        follow_module(cx.engine, cx.this);
        worker_script::send(cx.engine, cx.this, &message);
        Ok(())
    }

    /// Stops the worker: what it runs is cut off and what it was sent is
    /// dropped. A later change of `module` starts a new one.
    #[ljos(invokable)]
    fn terminate(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let module = e.untrack(|| e.get(me, Worker::MODULE)).unwrap_or_default();
        let url = Url(module.into());
        // Named, so a message sent after is not taken for one to a module
        // not yet started; then stopped at once, not retired: a retired
        // worker answers for a grace, and a terminated one answers nothing.
        worker_script::start(e, me, Kind::Typed, url, None);
        worker_script::stop(e, me);
        set(e, me, Worker::READY, false);
        set(e, me, Worker::ERROR, "the worker was terminated".to_owned());
        Ok(())
    }

    /// Starts the worker, unless a message sent from an earlier completion
    /// already did, and follows `module` from then on.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        follow_module(e, me);
        e.watch(me, Worker::MODULE.index, move |e, _| follow_module(e, me))?;
        Ok(())
    }
}

/// Registers `Worker` in `Ljos.Core`, beside the module's other types.
pub(crate) fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.Core" 1.0 => [Worker]));
}

/// Starts the worker `module` names unless it has one for it already: on
/// completion, when `module` changes, and before a message is sent, so
/// that what is sent after `module` is written goes to the new module.
fn follow_module(e: &Engine, me: ObjectId) {
    let module = e.untrack(|| e.get(me, Worker::MODULE)).unwrap_or_default();
    let url = Url(module.clone().into());
    if worker_script::follows(e, me, &url) {
        return;
    }
    let launch = if module.is_empty() {
        Ok(None)
    } else {
        shipped(e, me, &module).map(|source| Some((source, Api::Module)))
    };
    let (launch, error) = match launch {
        Ok(launch) => (launch, String::new()),
        Err(why) => {
            e.log(LogLevel::Warning, LOG_CATEGORY, why.clone());
            (None, why)
        }
    };
    if worker_script::start(e, me, Kind::Typed, url, launch) {
        set(e, me, Worker::READY, false);
    }
    set(e, me, Worker::ERROR, error);
}

/// The module `path` as the file that declares `me` shipped it, and what
/// it imports. Or why there is none: the compiler ships only a module
/// written in place, so one named at run time, or a file compiled before
/// the module was there, has none.
fn shipped(e: &Engine, me: ObjectId, path: &str) -> Result<Source, String> {
    let Some(modules) = e.shipped_module(me, path) else {
        let at = e.resolve_url(me, path);
        return Err(format!(
            "{at}: the module was not compiled with the file; a Worker's `module` is a relative path written in place"
        ));
    };
    let entry = modules[0].1.key.clone();
    let scripts = modules
        .into_iter()
        .map(|(url, script)| LoweredScript {
            key: script.key,
            name: url,
            source: script.source,
            imports: script.imports.into_iter().map(|i| i.key).collect(),
        })
        .collect();
    Ok(Source::Lowered { entry, scripts })
}

fn set<T: ljos_engine::LjosValue>(e: &Engine, me: ObjectId, p: ljos_engine::Prop<T>, v: T) {
    if let Err(err) = e.set_internal(me, p, v) {
        e.log(LogLevel::Warning, LOG_CATEGORY, err.to_string());
    }
}
