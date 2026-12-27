//! `WorkerScript` (doc.qt.io/qt-6/qml-qtqml-workerscript-workerscript.html):
//! a script on a thread of its own ([`ljos_worker`]), sent copies of values
//! and answering with copies, which arrive on the Engine thread through the
//! platform's inbox.
//!
//! Each WorkerScript owns at most one current worker. Changing `source`
//! starts a new one under a new generation and retires the old one, which
//! answers what it was sent before, as Qt's does, for a grace; a script
//! that outlasts it is cut off. What it says is delivered before anything
//! a later source says: each worker answers on a thread of its own, so the
//! new one's answers wait on the Engine thread until the old one's last
//! word ([`Delivery::Ended`]) has come. That holds the new one's `ready`
//! too, as qml6 does: it turns true after the old script's last answer.
//! Destroying the WorkerScript stops every worker it had, and nothing of
//! theirs is delivered after.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ljos_engine::{
    AsPassed, Color, Cx, Engine, EngineError, LjosObject, LogLevel, ObjectId, QtObject, Url, Value,
    ljos_impl,
};
use ljos_worker::{
    Api, Delivery, Refused, Retired, Source, Worker, WorkerConfig, WorkerId, WorkerProbe,
    WorkerValue,
};

use crate::platform::{Job, Platform};

/// What a worker logs is the application's log, under the category the
/// UI's own `console` writes to.
pub(crate) const LOG_CATEGORY: &str = "qml";

/// Which type owns a worker. Both share this file's machinery: the owners,
/// what is delivered, how a message is sent. They differ in the script a
/// worker runs and the names they say things by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Qt's `WorkerScript`: a `.js` or `.mjs` file, sent with
    /// `sendMessage`.
    Script,
    /// Ljós's `Worker` (`crate::worker`): a module the compiler shipped,
    /// sent with `postMessage`.
    Typed,
}

impl Kind {
    /// The owner's type, as QML names it.
    pub(crate) fn type_name(self) -> &'static str {
        match self {
            Self::Script => "WorkerScript",
            Self::Typed => "Worker",
        }
    }

    /// The method a message is sent with, for the warnings about it.
    fn send_name(self) -> &'static str {
        match self {
            Self::Script => "sendMessage",
            Self::Typed => "postMessage",
        }
    }

    /// Sets the owner's `ready`.
    fn set_ready(self, e: &Engine, me: ObjectId, ready: bool) {
        let set = match self {
            Self::Script => e.set_internal(me, WorkerScript::READY, ready),
            Self::Typed => e.set_internal(me, crate::worker::Worker::READY, ready),
        };
        if let Err(err) = set {
            e.log(LogLevel::Warning, LOG_CATEGORY, err.to_string());
        }
    }
}

/// `WorkerScript`.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQml", name = "WorkerScript", extends = QtObject)]
pub struct WorkerScript {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub source: Url,
    /// Set once the script has run, or could not (a warning said why):
    /// what was sent before is answered from then on.
    #[ljos(notify, readonly)]
    pub ready: bool,
}

#[ljos_impl]
impl WorkerScript {
    /// What the script sent with `WorkerScript.sendMessage`, copied.
    #[ljos(signal)]
    fn message(message_object: Value);

    /// Copies `message` to the script's `WorkerScript.onMessage`. Without
    /// a source it goes nowhere, as in Qt.
    #[ljos(invokable)]
    fn send_message(cx: &Cx, message: AsPassed) -> Result<(), EngineError> {
        follow_source(cx.engine, cx.this);
        send(cx.engine, cx.this, &message.0);
        Ok(())
    }

    /// Starts the script, unless a message sent from an earlier
    /// completion already did, and follows `source` from then on.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        follow_source(e, me);
        e.watch(me, WorkerScript::SOURCE.index, move |e, _| {
            follow_source(e, me)
        })?;
        Ok(())
    }
}

/// Registers `WorkerScript` in `QtQml` and in `QtQml.WorkerScript`, the
/// module Qt documents it in; `QtQuick` re-exports `QtQml`.
pub(crate) fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQml" 2.0 => [WorkerScript]));
    engine.register_module(ljos_engine::module!("QtQml.WorkerScript" 2.0 => [WorkerScript]));
}

/// Every WorkerScript's workers, per engine.
#[derive(Default)]
struct Workers {
    owners: RefCell<HashMap<ObjectId, Owner>>,
    /// Numbers owners for [`WorkerId::owner`], which an observer reads.
    next_owner: Cell<u64>,
    hooked: Cell<bool>,
    /// [`set_worker_time_limit`].
    time_limit: Cell<Option<Duration>>,
    /// [`set_retiring_grace`]; None is [`RETIRING_GRACE`].
    retiring_grace: Cell<Option<Duration>>,
    /// [`set_workers_profiled`]: given to the workers started from now on
    /// as well as those running.
    profiled: Cell<bool>,
    /// The workers that ended while script was recorded, with what they
    /// ran in it: the recording's until it ends ([`recorded_workers`]).
    ended: RefCell<Vec<WorkerInfo>>,
}

impl Workers {
    /// Lets go of `owner`'s retired workers whose threads have ended.
    fn sweep(&self, me: ObjectId, owner: &mut Owner) {
        let (ended, running): (Vec<Retired>, _) = std::mem::take(&mut owner.retired)
            .into_iter()
            .partition(Retired::is_finished);
        owner.retired = running;
        self.keep(me, owner.kind, ended.iter().map(Retired::probe));
    }

    /// Keeps the counts of workers `me` let go of while script is
    /// recorded, so that what they ran stays in the recording. Called
    /// once their threads have ended: a message cut off by the stop is
    /// counted as its thread unwinds, and one that ran nothing else
    /// would read as having run nothing before.
    fn keep(&self, me: ObjectId, kind: Kind, probes: impl Iterator<Item = WorkerProbe>) {
        if !self.profiled.get() {
            return;
        }
        self.ended.borrow_mut().extend(
            probes
                .filter(|p| p.stats().script_runs > 0)
                .map(|probe| info(me, kind, probe, false)),
        );
    }
}

fn info(owner: ObjectId, kind: Kind, probe: WorkerProbe, current: bool) -> WorkerInfo {
    WorkerInfo {
        owner,
        owner_type: kind.type_name(),
        source: probe.label().to_owned(),
        generation: probe.id().generation,
        current,
        probe,
    }
}

/// How long a worker of an earlier source may go on answering what it was
/// sent. Qt lets it run for ever, so that a script that never returns
/// spins on and the application can no longer quit; past this its script
/// is cut off, quietly. Long enough for the messages a UI sends in the turn
/// it changes the source, not for work it has stopped wanting.
// DECISION: 250 ms.
const RETIRING_GRACE: Duration = Duration::from_millis(250);

struct Owner {
    kind: Kind,
    serial: u64,
    generation: u32,
    /// The generations [`stop`] cut off: nothing they said is delivered,
    /// though it was on its way when they were stopped.
    stopped_through: u32,
    /// The `source` the current worker was started for, as written.
    url: Url,
    /// The script's name, for the warnings about what was sent to it.
    source: String,
    current: Option<Worker>,
    /// Workers of earlier sources, answering what they were sent before.
    retired: Vec<Retired>,
    /// The generations started whose last word ([`Delivery::Ended`]) has
    /// not been delivered: a later generation's deliveries wait for them.
    unended: Vec<u32>,
    /// What later generations said while an earlier one had yet to finish,
    /// in the order it came.
    held: VecDeque<Delivery>,
    /// Whether a send has been refused because the current worker ended:
    /// said once, not once a message.
    told_ended: bool,
}

impl Owner {
    /// Every worker has answered all it was sent, and every answer is
    /// delivered: a worker that ended counts once its last word has come,
    /// as `ready` turns false then, and what a later source said may wait
    /// for it. A worker says it has ended just before its last word, so
    /// whether the current one runs is read after whether it rests.
    fn at_rest(&self) -> bool {
        let runs = |g: u32| {
            self.current
                .as_ref()
                .is_some_and(|w| w.id().generation == g && w.probe().stats().alive)
        };
        self.held.is_empty()
            && self.probes().all(|p| p.at_rest())
            && self.unended.iter().all(|&g| runs(g))
    }

    /// Whether what `generation` says must wait for an earlier one's
    /// answers, which arrive through the same inbox but from another
    /// thread, in no order with its own.
    fn waits(&self, generation: u32) -> bool {
        self.unended.iter().any(|&g| g < generation)
    }

    /// How many of its workers' threads still run.
    fn running(&self) -> usize {
        self.probes().filter(|p| p.stats().alive).count()
    }

    /// Whether `id` is one of this owner's workers, current or retired:
    /// what it says is still wanted. A retired worker's thread may end,
    /// and be swept, before the answers it gave last are delivered, so
    /// this asks whose worker it was, not whether it is still held. A
    /// WorkerScript destroyed takes its owner with it, and one made after
    /// in the same place has a serial of its own.
    fn knows(&self, id: WorkerId) -> bool {
        id.owner == self.serial
            && id.generation > self.stopped_through
            && id.generation <= self.generation
    }

    /// Every worker it has, current or retired.
    fn probes(&self) -> impl Iterator<Item = WorkerProbe> + '_ {
        self.current
            .iter()
            .map(Worker::probe)
            .chain(self.retired.iter().map(Retired::probe))
    }
}

/// Starts the script `source` names unless it runs already. Called on
/// completion, when `source` changes, and before a message is sent: what
/// is sent after `source` is written goes to the new script even when the
/// change has not yet been told (Qt's order), and the change, told after,
/// finds it started.
fn follow_source(e: &Engine, me: ObjectId) {
    let url = e
        .untrack(|| e.get(me, WorkerScript::SOURCE))
        .unwrap_or_default();
    let changed = match e.extension::<Workers>().owners.borrow().get(&me) {
        None => true,
        Some(owner) => owner.url != url,
    };
    if !changed {
        return;
    }
    let launch = (!url.0.is_empty()).then(|| {
        let resolved = e.resolve_url(me, url.0.as_str());
        (source_of(&Platform::of(e), &resolved), Api::WorkerScript)
    });
    // qml6 turns `ready` false for the new script, then true once it ran.
    if start(e, me, Kind::Script, url, launch) {
        Kind::Script.set_ready(e, me, false);
    }
}

/// Whether `me` has a worker for `url`, or has been told it cannot have
/// one: a change of what it names starts again.
pub(crate) fn follows(e: &Engine, me: ObjectId, url: &Url) -> bool {
    e.extension::<Workers>()
        .owners
        .borrow()
        .get(&me)
        .is_some_and(|owner| owner.url == *url)
}

/// Starts a worker of `kind` for `me` that runs `launch`, retiring the one
/// before; `None` starts none (no script named, or one that cannot run,
/// which the caller said). `url` is what the owner names, as written.
/// Whether there was a worker before.
pub(crate) fn start(
    e: &Engine,
    me: ObjectId,
    kind: Kind,
    url: Url,
    launch: Option<(Source, Api)>,
) -> bool {
    let workers = e.extension::<Workers>();
    if !workers.hooked.replace(true) {
        e.on_destroyed(destroyed);
    }
    let mut owners = workers.owners.borrow_mut();
    let owner = owners.entry(me).or_insert_with(|| {
        let serial = workers.next_owner.get() + 1;
        workers.next_owner.set(serial);
        Owner {
            kind,
            serial,
            generation: 0,
            stopped_through: 0,
            url: Url::default(),
            source: String::new(),
            current: None,
            retired: Vec::new(),
            unended: Vec::new(),
            held: VecDeque::new(),
            told_ended: false,
        }
    });
    workers.sweep(me, owner);
    let was_running = owner.current.is_some();
    if let Some(old) = owner.current.take() {
        let grace = workers.retiring_grace.get().unwrap_or(RETIRING_GRACE);
        owner.retired.push(old.retire_within(grace));
    }
    owner.url = url;
    owner.told_ended = false;
    let Some((source, api)) = launch else {
        owner.source.clear();
        return was_running;
    };
    owner.generation += 1;
    let id = WorkerId {
        owner: owner.serial,
        generation: owner.generation,
    };
    let platform = Platform::of(e);
    let name = source.name();
    owner.source = name.clone();
    // An inspector lists the inbox by its owner and its script, which
    // tells apart two WorkerScripts running the same file and one
    // WorkerScript's scripts as its source changes.
    let owner_label = e
        .label_of(me)
        .unwrap_or_else(|| kind.type_name().to_owned());
    let mut config = WorkerConfig {
        api,
        on_rest: Some(on_rest(&platform)),
        name: Some(format!("{owner_label} ({})", file_name(&name))),
        ..WorkerConfig::default()
    };
    // A worker has the application's script heap limit, the whole of it
    // to itself; a time limit only when the application gave one.
    if let Some(limit) = e.script_memory_limit() {
        config.limits.memory_limit = Some(limit);
    }
    config.limits.deadline = workers.time_limit.get();
    let wrap = move |d: Delivery| -> Job { Box::new(move |e: &Engine| deliver(e, me, d)) };
    match Worker::spawn(config, source, id, platform.handle(), wrap) {
        Ok(worker) => {
            if workers.profiled.get() {
                worker.probe().set_profiled(true);
            }
            owner.unended.push(id.generation);
            owner.current = Some(worker);
        }
        Err(err) => {
            drop(owners);
            e.log(LogLevel::Warning, LOG_CATEGORY, format!("{name}: {err}"));
        }
    }
    was_running
}

/// Stops every worker `me` has, now: what runs is cut off, what waits is
/// dropped, and nothing any of them said is delivered after, though it
/// was on its way. What `me` names is kept, so that what is sent after
/// finds no worker; a change of it starts one.
pub(crate) fn stop(e: &Engine, me: ObjectId) {
    let (gone, kind, probes) = {
        let workers = e.extension::<Workers>();
        let mut owners = workers.owners.borrow_mut();
        let Some(owner) = owners.get_mut(&me) else {
            return;
        };
        owner.stopped_through = owner.generation;
        // Nothing they said is wanted, nor will their last word come.
        owner.unended.clear();
        owner.held.clear();
        let probes: Vec<WorkerProbe> = owner.probes().collect();
        let gone = (owner.current.take(), std::mem::take(&mut owner.retired));
        (gone, owner.kind, probes)
    };
    // Stopped with the owners let go of: joining a thread waits for it.
    drop(gone);
    e.extension::<Workers>().keep(me, kind, probes.into_iter());
}

/// The last part of a script's path or URL, which is how a person names
/// it in a list.
fn file_name(source: &str) -> &str {
    source.rsplit(['/', '\\']).next().unwrap_or(source)
}

/// The script's text when the program carries it, else the file it is,
/// read on the worker's thread. A URL that is neither is left for the
/// worker to fail on, which warns naming it.
fn source_of(platform: &Platform, url: &str) -> Source {
    if let Some(bytes) = platform.resource(url) {
        return Source::Text {
            name: url.to_owned(),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        };
    }
    match platform.file_of(url) {
        Some(path) => Source::File(path),
        None => Source::File(url.into()),
    }
}

/// Run on the worker's thread each time it comes to rest, and when it
/// ends: wakes a harness waiting for it ([`let_workers_run`]). It does not
/// wait, as the worker's thread must not.
fn on_rest(platform: &Platform) -> ljos_worker::OnRest {
    let nudge = platform.nudger();
    Arc::new(move || nudge.nudge())
}

/// What a worker said, on the Engine thread. Nothing is delivered for a
/// WorkerScript that has gone, or from a worker it no longer has. What a
/// worker says waits behind every earlier worker of its owner that has
/// yet to say its last word, and goes once they have, in the order it
/// came: the old script's answers to what was sent before a change of
/// source come first, however the threads ran.
fn deliver(e: &Engine, me: ObjectId, d: Delivery) {
    let mut next = admit(e, me, d);
    while let Some((d, kind, current)) = next {
        pass_on(e, me, d, kind, current);
        next = release(e, me);
    }
}

/// `d`, with its owner's kind and whether it is from the current worker,
/// when it is to be delivered now; None when it is not wanted, or is held.
fn admit(e: &Engine, me: ObjectId, d: Delivery) -> Option<(Delivery, Kind, bool)> {
    if !e.is_alive(me) {
        return None;
    }
    let id = d.id();
    let workers = e.extension::<Workers>();
    let mut owners = workers.owners.borrow_mut();
    let owner = owners.get_mut(&me)?;
    if !owner.knows(id) {
        return None;
    }
    if owner.waits(id.generation) {
        owner.held.push_back(d);
        return None;
    }
    if let Delivery::Ended { .. } = d {
        owner.unended.retain(|&g| g != id.generation);
    }
    workers.sweep(me, owner);
    let current = owner.current.as_ref().map(Worker::id) == Some(id);
    Some((d, owner.kind, current))
}

/// The first held delivery no earlier worker holds back any more, if any:
/// after a last word, what waited for it.
fn release(e: &Engine, me: ObjectId) -> Option<(Delivery, Kind, bool)> {
    let d = {
        let workers = e.extension::<Workers>();
        let mut owners = workers.owners.borrow_mut();
        let owner = owners.get_mut(&me)?;
        let at = owner
            .held
            .iter()
            .position(|d| !owner.waits(d.id().generation))?;
        owner.held.remove(at)?
    };
    admit(e, me, d)
}

/// Delivers `d`, which [`admit`] let through.
fn pass_on(e: &Engine, me: ObjectId, d: Delivery, kind: Kind, current: bool) {
    // Called with the owners let go of: a handler of `message` may send.
    match d {
        Delivery::Ready { .. } => {
            if current {
                kind.set_ready(e, me, true);
            }
        }
        Delivery::Reply { value, .. } => {
            let v = e
                .make_js_value(|ctx| value.to_js(ctx))
                .unwrap_or(Value::Undefined);
            if let Err(err) = e.emit_by_name(me, "message", &[v]) {
                e.log(LogLevel::Warning, LOG_CATEGORY, err.to_string());
            }
        }
        Delivery::Warning { text, .. } => e.log(LogLevel::Warning, LOG_CATEGORY, text),
        Delivery::Log { level, text, .. } => e.log(log_level(level), LOG_CATEGORY, text),
        Delivery::Fault { fault, .. } => {
            e.report_fault_in(Some(me), fault.to_fault(), fault.label())
        }
        // A worker ends of itself only when it panicked (a fault said so)
        // or could not run; a retired one is let go of by a later sweep.
        Delivery::Ended { .. } => {
            if current {
                kind.set_ready(e, me, false);
            }
        }
    }
}

fn log_level(level: ljos_worker::LogLevel) -> LogLevel {
    match level {
        ljos_worker::LogLevel::Debug => LogLevel::Debug,
        ljos_worker::LogLevel::Info => LogLevel::Info,
        ljos_worker::LogLevel::Warning => LogLevel::Warning,
        ljos_worker::LogLevel::Critical => LogLevel::Critical,
    }
}

/// Stops every worker of the WorkerScripts destroyed. Dropping a worker
/// stops its script and joins its thread; what it had sent and not yet
/// delivered finds no owner.
fn destroyed(e: &Engine, ids: &[ObjectId]) {
    let workers = e.extension::<Workers>();
    let gone: Vec<(ObjectId, Owner)> = {
        let mut owners = workers.owners.borrow_mut();
        if owners.is_empty() {
            return;
        }
        ids.iter()
            .filter_map(|id| owners.remove(id).map(|owner| (*id, owner)))
            .collect()
    };
    let probes: Vec<(ObjectId, Kind, Vec<WorkerProbe>)> = gone
        .iter()
        .map(|(id, owner)| (*id, owner.kind, owner.probes().collect()))
        .collect();
    drop(gone);
    for (id, kind, probes) in probes {
        workers.keep(id, kind, probes.into_iter());
    }
}

/// Copies `message` to `me`'s current worker. The caller has made sure
/// the worker follows what `me` names now.
pub(crate) fn send(e: &Engine, me: ObjectId, message: &Value) {
    let Some(kind) = e
        .extension::<Workers>()
        .owners
        .borrow()
        .get(&me)
        .map(|owner| owner.kind)
    else {
        return;
    };
    // Copied before the owners are borrowed: reading a script's object
    // can run its getters.
    let copied = copy_in(e, kind, message);
    let warning = {
        let workers = e.extension::<Workers>();
        let mut owners = workers.owners.borrow_mut();
        let Some(owner) = owners.get_mut(&me) else {
            return;
        };
        let Some(worker) = &owner.current else {
            return;
        };
        let sent = owner.kind.send_name();
        match copied {
            Err(why) => Some(format!("{}: {sent}: {why}", owner.source)),
            Ok(value) => match worker.send(value) {
                Ok(()) | Err(Refused::Full { first: false, .. }) => None,
                Err(full @ Refused::Full { first: true, .. }) => {
                    Some(format!("{}: {sent}: {full}", owner.source))
                }
                // Qt has no worker that ends; one here ended of a fault,
                // which was told, and what is sent to it after is dropped.
                Err(Refused::Stopped) if owner.told_ended => None,
                Err(Refused::Stopped) => {
                    owner.told_ended = true;
                    Some(format!(
                        "{}: {sent}: the worker has stopped; the message is dropped",
                        owner.source
                    ))
                }
            },
        }
    };
    if let Some(text) = warning {
        e.log(LogLevel::Warning, LOG_CATEGORY, text);
    }
}

/// `message` as the worker is given it, by the rules Qt copies by.
fn copy_in(e: &Engine, kind: Kind, message: &Value) -> Result<WorkerValue, String> {
    let mut failed = None;
    let copied = copy_value(e, kind, message, &mut failed);
    failed.map_or(Ok(copied), Err)
}

/// `v` copied for the worker, the first refusal kept in `failed`. A
/// script's value inside the host's is copied as it is on its own, but
/// for one in a list a `WorkerScript` is sent ([`host_list`]).
fn copy_value(e: &Engine, kind: Kind, v: &Value, failed: &mut Option<String>) -> WorkerValue {
    let mut script = |inner: &Value| copy_value(e, kind, inner, failed);
    if !matches!(v, Value::Js(_)) {
        return value_with(v, kind, &mut script);
    }
    let copied = e.with_js_value(v, |value, host| {
        WorkerValue::from_js_with(value, &mut |o| {
            host(o).map(|h| value_with(&h, kind, &mut script))
        })
    });
    match copied {
        Some(Ok(v)) => v,
        Some(Err(why)) => {
            failed.get_or_insert_with(|| why.to_string());
            WorkerValue::Undefined
        }
        None => WorkerValue::Undefined,
    }
}

/// A `list<>` property (an item's `children` too) as qml6 gives it to a
/// worker, sent whole or inside a value: not an array but an object of its
/// indices, with a `length` when it holds objects (measured with qml6
/// 6.11.2). Its objects are `undefined`, and so is a script's value in it
/// (a record a script put in a `list<var>`).
///
/// DECISION: Ljós's `Worker` is given an array. Its checker types a
/// `list<T>` as a readonly array, and a module written to that type would
/// find no `length`, `map` or `for … of` on qml6's object of indices.
/// `WorkerScript` keeps qml6's shape for the scripts written to it.
fn host_list(items: &[Value], kind: Kind, script: &mut Script<'_>) -> WorkerValue {
    if kind == Kind::Typed {
        return array(items, kind, script);
    }
    let mut fields: Vec<(String, WorkerValue)> = items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let item = match item {
                Value::Js(_) => WorkerValue::Undefined,
                item => value_with(item, kind, script),
            };
            (i.to_string(), item)
        })
        .collect();
    // DECISION: the list's entries tell what it holds, for no type comes
    // with it: an empty list is a list of values, `{}`, where qml6 gives
    // an empty list of objects `{ length: 0 }`.
    if items
        .iter()
        .any(|item| matches!(item, Value::Object(_) | Value::Null))
    {
        fields.push(("length".to_owned(), WorkerValue::Number(items.len() as f64)));
    }
    WorkerValue::Object(fields)
}

fn array(items: &[Value], kind: Kind, script: &mut Script<'_>) -> WorkerValue {
    let items = items.iter().map(|item| in_record(item, kind, script));
    WorkerValue::Array(items.collect())
}

/// What a record holds, which is what code compiled ahead of time sends
/// for `{ … }`.
///
/// DECISION: a list in it is an array, as `[…]` written there is to a
/// script. Compiled code hands a `list<>` property over as the same list,
/// so in `{ kept: root.numbers }` and `[root.numbers]` a `WorkerScript` is
/// given an array too, where a script's own object or array gives it qml6's
/// object of indices.
fn in_record(v: &Value, kind: Kind, script: &mut Script<'_>) -> WorkerValue {
    match v {
        Value::List(items) => array(items, kind, script),
        v => value_with(v, kind, script),
    }
}

/// What a script's value inside a host value is copied as.
type Script<'a> = dyn FnMut(&Value) -> WorkerValue + 'a;

/// A host value as the worker is given it, with no script's value in it.
#[cfg(test)]
fn worker_value_of(v: &Value, kind: Kind) -> WorkerValue {
    value_with(v, kind, &mut |_| WorkerValue::Undefined)
}

/// A host value as the worker is given it. Objects are `undefined`, a
/// value type is a plain object of its members in the order qml6 lists
/// them (measured with qml6 6.11.2), a url is its text, and a script's
/// value is what `script` copies it as.
fn value_with(v: &Value, kind: Kind, script: &mut Script<'_>) -> WorkerValue {
    let number = |x: f64| WorkerValue::Number(x);
    let members = |names: &[&str], script: &mut Script<'_>| {
        WorkerValue::Object(
            names
                .iter()
                .map(|&name| {
                    let m = v
                        .member(name)
                        .map_or(WorkerValue::Undefined, |m| value_with(&m, kind, script));
                    (name.to_owned(), m)
                })
                .collect(),
        )
    };
    match v {
        Value::Undefined => WorkerValue::Undefined,
        Value::Null => WorkerValue::Null,
        Value::Bool(b) => WorkerValue::Bool(*b),
        Value::Int(i) => number(f64::from(*i)),
        Value::Real(x) => number(*x),
        Value::Enum(en) => number(f64::from(en.value)),
        // DECISION: a url crosses as its text, which a worker can use; qml6
        // gives it `{}`.
        Value::String(s) | Value::Url(s) => WorkerValue::String(s.to_string()),
        Value::Point(_) | Value::IntPoint(_) => members(&["x", "y"], script),
        Value::Size(_) => members(&["width", "height"], script),
        Value::Rect(_) => members(
            &[
                "x", "y", "width", "height", "left", "right", "top", "bottom",
            ],
            script,
        ),
        Value::Vector2d(_) => members(&["x", "y"], script),
        Value::Vector3d(_) => members(&["x", "y", "z"], script),
        Value::Vector4d(_) => members(&["x", "y", "z", "w"], script),
        Value::Quaternion(_) => members(&["scalar", "x", "y", "z"], script),
        Value::Font(_) => font_value(v, kind, script),
        Value::Color(c) => color_value(*c),
        Value::List(items) => host_list(items, kind, script),
        Value::Map(fields) => WorkerValue::Object(
            fields
                .iter()
                .map(|(k, v)| (k.to_string(), in_record(v, kind, script)))
                .collect(),
        ),
        Value::Js(_) => script(v),
        Value::Object(_) | Value::Custom(_) => WorkerValue::Undefined,
    }
}

/// A font's members in qml6's order. `features` and `variableAxes` are
/// script objects the worker cannot be given; qml6 gives `{}` for a font
/// that sets none.
fn font_value(v: &Value, kind: Kind, script: &mut Script<'_>) -> WorkerValue {
    const NAMES: [&str; 18] = [
        "family",
        "styleName",
        "bold",
        "weight",
        "italic",
        "underline",
        "overline",
        "strikeout",
        "pointSize",
        "pixelSize",
        "capitalization",
        "letterSpacing",
        "wordSpacing",
        "hintingPreference",
        "kerning",
        "preferShaping",
        "contextFontMerging",
        "preferTypoLineMetrics",
    ];
    let mut fields: Vec<(String, WorkerValue)> = NAMES
        .iter()
        .map(|&name| {
            let m = v
                .member(name)
                .map_or(WorkerValue::Undefined, |m| value_with(&m, kind, script));
            (name.to_owned(), m)
        })
        .collect();
    // qml6 lists them after preferShaping.
    let at = NAMES
        .iter()
        .position(|&n| n == "preferShaping")
        .unwrap_or(0)
        + 1;
    fields.insert(
        at,
        ("variableAxes".to_owned(), WorkerValue::Object(Vec::new())),
    );
    fields.insert(at, ("features".to_owned(), WorkerValue::Object(Vec::new())));
    WorkerValue::Object(fields)
}

/// A colour's members in qml6's order: channels, HSV, HSL as single
/// precision fractions of 16-bit numbers, as a colour's members read in
/// a script. The hue of a grey is -1.
fn color_value(c: Color) -> WorkerValue {
    const U: f64 = 65535.0;
    let single = |x: f64| WorkerValue::Number(f64::from(x as f32));
    let [r, g, b, a] = c.to_rgba_f();
    let [hue, sat, val] = c.hsv16();
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta == 0.0 { -1.0 } else { hue / 36000.0 };
    let lightness = ((max + min) / 2.0 * U).round() / U;
    let hsl_sat = if delta == 0.0 {
        0.0
    } else if lightness < 0.5 {
        (delta / (max + min) * U).round() / U
    } else {
        (delta / (2.0 - max - min) * U).round() / U
    };
    WorkerValue::Object(vec![
        ("r".to_owned(), single(r)),
        ("g".to_owned(), single(g)),
        ("b".to_owned(), single(b)),
        ("a".to_owned(), single(a)),
        ("hsvHue".to_owned(), single(hue)),
        ("hsvSaturation".to_owned(), single(sat / U)),
        ("hsvValue".to_owned(), single(val / U)),
        ("hslHue".to_owned(), single(hue)),
        ("hslSaturation".to_owned(), single(hsl_sat)),
        ("hslLightness".to_owned(), single(lightness)),
        ("valid".to_owned(), WorkerValue::Bool(c.is_valid())),
    ])
}

/// Whether any WorkerScript of `engine` has a worker, running or ending.
pub fn has_workers(engine: &Engine) -> bool {
    engine
        .extension::<Workers>()
        .owners
        .borrow()
        .values()
        .any(|owner| owner.current.is_some() || !owner.retired.is_empty() || !owner.at_rest())
}

/// How many workers' threads run for the engine's WorkerScripts: their
/// current ones and those of earlier sources still ending. An observer's
/// count, and a harness's.
pub fn running_workers(engine: &Engine) -> usize {
    let workers = engine.extension::<Workers>();
    let mut owners = workers.owners.borrow_mut();
    owners
        .iter_mut()
        .map(|(&me, owner)| {
            workers.sweep(me, owner);
            owner.running()
        })
        .sum()
}

/// Panics the thread of `object`'s current worker once it takes this from
/// its inbox: the one fault no script can make, for a harness that shows a
/// panic stays the worker's own. False when `object` has no worker.
pub fn panic_worker(engine: &Engine, object: ObjectId, message: &str) -> bool {
    let workers = engine.extension::<Workers>();
    let owners = workers.owners.borrow();
    owners
        .get(&object)
        .and_then(|owner| owner.current.as_ref())
        .is_some_and(|worker| worker.panic(message).is_ok())
}

/// A worker of the engine's, as an inspector lists it ([`workers`]).
#[derive(Clone, Debug)]
pub struct WorkerInfo {
    /// The `WorkerScript` or `Worker` that owns it.
    pub owner: ObjectId,
    /// `WorkerScript` or `Worker`.
    pub owner_type: &'static str,
    /// The script it runs, as its owner named it resolved: a path or URL.
    pub source: String,
    /// Which of its owner's workers it is, counting from 1: each change of
    /// source starts the next.
    pub generation: u32,
    /// Whether it is its owner's current worker. One that is not runs a
    /// source its owner has left, answering what it was sent before.
    pub current: bool,
    /// Its counters and names, read without asking its thread.
    pub probe: WorkerProbe,
}

/// Every worker of the engine's WorkerScripts and Workers, current ones and
/// those of earlier sources still ending, by owner then generation: an
/// inspector's list. Reading it touches no worker's thread.
pub fn workers(engine: &Engine) -> Vec<WorkerInfo> {
    let workers = engine.extension::<Workers>();
    let mut owners = workers.owners.borrow_mut();
    let mut out = Vec::new();
    for (&owner, o) in owners.iter_mut() {
        workers.sweep(owner, o);
        let current = o.current.as_ref().map(|w| (w.probe(), true));
        let retired = o.retired.iter().map(|r| (r.probe(), false));
        for (probe, is_current) in retired.chain(current) {
            out.push(info(owner, o.kind, probe, is_current));
        }
    }
    // The map's order is a hash's: sorted, two reads list alike.
    out.sort_by_key(|w| (w.owner, w.generation));
    out
}

/// The workers whose script the recording timed ([`set_workers_profiled`]):
/// those [`workers`] lists, and those that ended while it ran, whose time
/// in it stays the recording's until it ends. Off a recording, what
/// [`workers`] lists.
pub fn recorded_workers(engine: &Engine) -> Vec<WorkerInfo> {
    let mut out = workers(engine);
    out.extend(engine.extension::<Workers>().ended.borrow().iter().cloned());
    out.sort_by_key(|w| (w.owner, w.generation));
    out
}

/// Has every worker, those running and those started from now on, time
/// each message's script while `on` ([`ljos_worker::WorkerStats::script`]):
/// what a recording of script time reads. Turning it on starts the counts
/// again.
pub fn set_workers_profiled(engine: &Engine, on: bool) {
    let workers = engine.extension::<Workers>();
    if workers.profiled.replace(on) == on {
        return;
    }
    // What ended in the recording before was its own.
    workers.ended.borrow_mut().clear();
    for owner in workers.owners.borrow().values() {
        for probe in owner.probes() {
            probe.set_profiled(on);
        }
    }
}

/// Interrupts a worker's message that runs longer than `limit` as its
/// fault, for the workers started from now on. None, the default: a worker
/// is where long work goes, and it takes as long as it needs.
pub fn set_worker_time_limit(engine: &Engine, limit: Option<Duration>) {
    engine.extension::<Workers>().time_limit.set(limit);
}

/// How long a worker of an earlier source may go on answering, for the
/// sources changed from now on: 250 ms unless set. For a harness that must
/// see a retired worker still running at a moment of its choosing, which
/// the default leaves to how quickly threads start on a loaded machine.
pub fn set_retiring_grace(engine: &Engine, grace: Duration) {
    engine
        .extension::<Workers>()
        .retiring_grace
        .set(Some(grace));
}

/// The most real time a harness gives the workers at once: further than
/// anyone waits, and near enough for the clock to count to.
const LONGEST_BUDGET: Duration = Duration::from_secs(24 * 60 * 60);

/// Lets the engine's workers run for up to `budget` of real time, delivering
/// what they say as it arrives, held answers or not, and returns as soon
/// as every worker has answered everything it was sent and its answers
/// are delivered: true then, false when `budget` ran out first.
///
/// For a harness whose clock is its own: the application's timers move
/// with it, a worker's thread does not, so time the harness lets pass is
/// given to the workers too, and no more than they need. An engine without
/// workers returns at once.
pub fn let_workers_run(engine: &Engine, budget: Duration) -> bool {
    let_workers_run_until(engine, budget, &mut |_| false)
}

/// Whether every worker has answered all it was sent and its answers are
/// delivered, so that [`let_workers_run`] would return at once. True of an
/// engine without workers.
pub fn workers_at_rest(engine: &Engine) -> bool {
    let workers = engine.extension::<Workers>();
    let owners = workers.owners.borrow();
    !has_workers(engine)
        || (owners.values().all(Owner::at_rest) && Platform::of(engine).is_drained())
}

/// [`let_workers_run`], stopping also once `done` holds, which is asked
/// after each delivery: for a harness that waits for one thing a worker
/// says while the worker may go on for as long as it likes. It is not
/// asked while every worker is at rest: nothing they said is new then.
/// False only when `budget` ran out first.
pub fn let_workers_run_until(
    engine: &Engine,
    budget: Duration,
    done: &mut dyn FnMut(&Engine) -> bool,
) -> bool {
    if workers_at_rest(engine) {
        return true;
    }
    // A test may wait for as long as a number can say.
    let deadline = Instant::now() + budget.min(LONGEST_BUDGET);
    Platform::of(engine).deliver_until(engine, deadline, &mut |e| done(e) || workers_at_rest(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(mut v: WorkerValue) -> Vec<(String, WorkerValue)> {
        match &mut v {
            WorkerValue::Object(fields) => std::mem::take(fields),
            other => panic!("not an object: {other:?}"),
        }
    }

    #[test]
    fn red_has_the_members_qml6_gives_a_worker() {
        let red = fields(color_value(Color::parse("red").expect("red parses")));
        let names: Vec<&str> = red.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            names,
            [
                "r",
                "g",
                "b",
                "a",
                "hsvHue",
                "hsvSaturation",
                "hsvValue",
                "hslHue",
                "hslSaturation",
                "hslLightness",
                "valid"
            ]
        );
        let get = |name: &str| red.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
        assert_eq!(
            get("hslLightness"),
            Some(WorkerValue::Number(0.5000076293945312))
        );
        assert_eq!(get("hsvHue"), Some(WorkerValue::Number(0.0)));
        assert_eq!(get("hslSaturation"), Some(WorkerValue::Number(1.0)));
        assert_eq!(get("valid"), Some(WorkerValue::Bool(true)));
    }

    #[test]
    fn a_rect_crosses_with_its_edges() {
        let rect = Value::Rect(Arc::new(ljos_engine::Rect {
            x: 1.5,
            y: 2.0,
            width: 3.0,
            height: 4.0,
        }));
        let names: Vec<String> = fields(worker_value_of(&rect, Kind::Script))
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(
            names,
            [
                "x", "y", "width", "height", "left", "right", "top", "bottom"
            ]
        );
    }

    #[test]
    fn a_worker_script_with_no_source_has_no_worker() {
        let engine = Engine::new();
        start(
            &engine,
            ObjectId::default(),
            Kind::Script,
            Url::default(),
            None,
        );
        assert!(!has_workers(&engine));
    }

    /// A panic ends the worker's thread before what it said last is
    /// delivered. A harness that took it for at rest there would go on
    /// with `ready` still true.
    #[test]
    fn a_worker_that_ended_rests_once_its_last_word_is_delivered() {
        let e = Engine::new();
        crate::register(&e);
        let me = e
            .create_native(WorkerScript::default(), None)
            .expect("made");
        let script = Source::Text {
            name: "worker.js".to_owned(),
            text: String::new(),
        };
        let launch = Some((script, Api::WorkerScript));
        start(&e, me, Kind::Script, Url::default(), launch);
        let long = Duration::from_secs(10);
        assert!(let_workers_run(&e, long), "the script runs");
        assert!(e.get(me, WorkerScript::READY).expect("ready"));

        assert!(panic_worker(&e, me, "boom"));
        // Nothing is delivered meanwhile.
        let by = Instant::now() + long;
        while running_workers(&e) > 0 {
            assert!(Instant::now() < by, "the thread ends");
            std::thread::yield_now();
        }
        let at_rest = || e.extension::<Workers>().owners.borrow()[&me].at_rest();
        assert!(!at_rest(), "its last word is not delivered");

        assert!(let_workers_run(&e, long), "its last word comes");
        assert!(at_rest());
        assert!(!e.get(me, WorkerScript::READY).expect("ready"));
    }

    #[test]
    fn a_host_list_of_values_is_an_object_of_its_indices_whole_or_inside() {
        let list = Value::list(vec![Value::Int(3)]);
        let indices = WorkerValue::Object(vec![("0".to_owned(), WorkerValue::Number(3.0))]);
        assert_eq!(worker_value_of(&list, Kind::Script), indices);
    }

    #[test]
    fn a_host_list_of_objects_has_its_length_too() {
        let object = ObjectId::default();
        let list = Value::list(vec![Value::Object(object), Value::Object(object)]);
        let indices = WorkerValue::Object(vec![
            ("0".to_owned(), WorkerValue::Undefined),
            ("1".to_owned(), WorkerValue::Undefined),
            ("length".to_owned(), WorkerValue::Number(2.0)),
        ]);
        assert_eq!(worker_value_of(&list, Kind::Script), indices);
    }

    #[test]
    fn a_host_list_sent_to_a_typed_worker_is_the_array_it_is_typed_as() {
        let object = ObjectId::default();
        let list = Value::list(vec![Value::Int(3), Value::Object(object)]);
        let array = WorkerValue::Array(vec![WorkerValue::Number(3.0), WorkerValue::Undefined]);
        assert_eq!(worker_value_of(&list, Kind::Typed), array);
        let inside = Value::map([("items", list)]);
        let record = WorkerValue::Object(vec![("items".to_owned(), array)]);
        assert_eq!(worker_value_of(&inside, Kind::Typed), record);
    }

    #[test]
    fn a_list_in_a_record_is_an_array_to_either_worker() {
        let list = Value::list(vec![Value::Int(3)]);
        let deep = Value::list(vec![Value::map([("of", list.clone())]), list]);
        let array = WorkerValue::Array(vec![WorkerValue::Number(3.0)]);
        let of = WorkerValue::Object(vec![("of".to_owned(), array.clone())]);
        let want = WorkerValue::Object(vec![(
            "deep".to_owned(),
            WorkerValue::Array(vec![of, array]),
        )]);
        let sent = Value::map([("deep", deep)]);
        for kind in [Kind::Script, Kind::Typed] {
            assert_eq!(worker_value_of(&sent, kind), want);
        }
    }
}
