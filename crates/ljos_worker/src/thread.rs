//! The worker's own thread: its runtime, its loop, and how what goes wrong
//! in it is told.
//!
//! Everything QuickJS here is made on this thread and never leaves it
//! (rquickjs's runtime is not `Send` in Ljós's build). The thread sleeps in
//! the inbox's `recv` inside a current-thread tokio runtime that has no I/O
//! or timer driver, so only a message, or its owner letting go of the
//! inbox, wakes it.

use std::cell::Cell;
use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use ljos_js::JsFault;
use ljos_runtime::observe;
use ljos_runtime::{SendError, UiHandle};
use rquickjs::context::EvalOptions;
use rquickjs::function::{Opt, Rest, This};
use rquickjs::promise::PromiseState;
use rquickjs::{
    Array, Coerced, Context, Ctx, Function, Module, Object, Persistent, Runtime, Value, qjs,
};
use tokio::sync::mpsc::{self, error::TryRecvError};

use crate::counters::{LOADING, Shared};
use crate::load::{Beside, Files, FromDisk};
use crate::{
    Api, Delivery, LogLevel, LoweredScript, Source, WorkerConfig, WorkerFault, WorkerValue, park,
};

/// What the owner puts in a worker's inbox.
pub(crate) enum Entry {
    Message(WorkerValue),
    /// Panics the worker's thread: how the panic scenario and the tests
    /// make the one fault a script cannot.
    Panic(String),
}

/// What a worker's thread is started with.
pub(crate) struct Start<M> {
    pub(crate) shared: Arc<Shared>,
    pub(crate) inbox: mpsc::Receiver<Entry>,
    pub(crate) source: Source,
    pub(crate) config: WorkerConfig,
    pub(crate) ui: UiHandle<M>,
    pub(crate) wrap: Box<dyn Fn(Delivery) -> M + Send>,
}

/// Why the interrupt handler stopped the script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    /// The worker is stopping: nothing is said.
    Stop,
    /// Its owner moved on while this message ran: nothing is said.
    Cut,
    /// The message ran past the time limit: a fault.
    Deadline,
}

/// The time limit of the message running now, shared with the interrupt
/// handler.
#[derive(Default)]
struct Clock {
    deadline: Cell<Option<Instant>>,
    fired: Cell<Option<Why>>,
    /// What the message running now waited for room in the UI inbox.
    waited: Cell<Duration>,
}

impl Clock {
    /// Time spent waiting for room in the UI inbox is the UI's, not the
    /// script's: it moves the limit on, and is not counted as the script's
    /// time.
    fn extend(&self, by: Duration) {
        self.waited.set(self.waited.get().saturating_add(by));
        if let Some(at) = self.deadline.get() {
            self.deadline.set(Some(at + by));
        }
    }
}

/// Where deliveries go: the UI inbox, behind the owner's own message type.
trait Sink {
    /// Sends `d`, waiting for room if `wait`. Returns how long it waited.
    fn send(&self, shared: &Shared, d: Delivery, wait: bool) -> Duration;
}

struct UiSink<M> {
    ui: UiHandle<M>,
    wrap: Box<dyn Fn(Delivery) -> M + Send>,
}

impl<M: Send + 'static> Sink for UiSink<M> {
    fn send(&self, shared: &Shared, d: Delivery, wait: bool) -> Duration {
        let message = match self.ui.send((self.wrap)(d)) {
            Ok(()) => return Duration::ZERO,
            Err(SendError::Disconnected(_)) => {
                // Nobody reads what this worker says any more.
                shared.request_stop();
                return Duration::ZERO;
            }
            Err(SendError::Full(message)) => message,
        };
        if !wait || shared.stopping() {
            return Duration::ZERO;
        }
        // A reply is not dropped for want of room: the script waits, as a
        // sender that must not lose messages does. The wait ends early when
        // the worker is stopped, so a UI that stops it while its own inbox
        // is full never waits for itself.
        let began = Instant::now();
        let sent = park::block_on(async {
            tokio::select! {
                biased;
                () = shared.stopped.notified() => None,
                sent = self.ui.send_async(message) => Some(sent),
            }
        });
        if let Some(Err(_)) = sent {
            shared.request_stop();
        }
        began.elapsed()
    }
}

/// What the worker says, and the clock its waits move.
struct Outbox {
    shared: Arc<Shared>,
    clock: Rc<Clock>,
    sink: Box<dyn Sink>,
}

impl Outbox {
    /// Says `d`. Once the worker is stopping its owner is not listening:
    /// a destroyed WorkerScript answers nothing.
    fn deliver(&self, d: Delivery) {
        if self.shared.stopping() {
            return;
        }
        let waited = self.sink.send(&self.shared, d, true);
        self.clock.extend(waited);
    }

    /// Says how the worker ended. Waited for only when the worker ends of
    /// itself; when stopped, sent if there is room.
    fn last_word(&self, d: Delivery) {
        let wait = !self.shared.stopping();
        self.sink.send(&self.shared, d, wait);
    }

    fn warn(&self, text: String) {
        let id = self.shared.id;
        self.deliver(Delivery::Warning { id, text });
    }

    fn fault(&self, fault: WorkerFault) {
        Shared::count(&self.shared.faults);
        let id = self.shared.id;
        self.deliver(Delivery::Fault { id, fault });
    }

    /// Copies what the script sent and delivers it, or says why it could
    /// not be copied.
    fn post(&self, value: &Value<'_>) {
        match WorkerValue::from_js(value) {
            Ok(value) => {
                let id = self.shared.id;
                self.deliver(Delivery::Reply { id, value });
            }
            Err(e) => self.warn(format!("{}: {e}", self.shared.label)),
        }
    }
}

/// The `Qt` a WorkerScript's script sees: the constructors of the values a
/// message may carry, as plain objects of their fields in the order Qt's
/// copy gives them, so that one sent back arrives as the same fields. What
/// else Qt's worker `Qt` has (formatting, colours, `include`, the UI's
/// objects) is left out: a worker computes, and the UI shows.
/// `Qt.vector2d`, `vector3d`, `vector4d` and `quaternion` return
/// `undefined` in Qt 6.11's worker; here they make their fields.
const QT_VALUES: &str = r#"(function () {
    function arity(args, n) {
        if (args.length < n) throw new Error("Insufficient arguments")
        if (args.length > n) throw new Error("Too many arguments")
    }
    function named(o, text) {
        Object.defineProperty(o, "toString", { value: text, writable: true, configurable: true })
        return o
    }
    const Qt = {}
    Qt.point = function (x, y) {
        arity(arguments, 2)
        return named({ x: +x, y: +y }, function () { return "QPointF(" + this.x + ", " + this.y + ")" })
    }
    Qt.size = function (width, height) {
        arity(arguments, 2)
        return named({ width: +width, height: +height },
                     function () { return "QSizeF(" + this.width + ", " + this.height + ")" })
    }
    Qt.rect = function (x, y, width, height) {
        arity(arguments, 4)
        const r = { x: +x, y: +y, width: +width, height: +height }
        Object.defineProperties(r, {
            left: { get: function () { return this.x }, enumerable: true },
            right: { get: function () { return this.x + this.width }, enumerable: true },
            top: { get: function () { return this.y }, enumerable: true },
            bottom: { get: function () { return this.y + this.height }, enumerable: true }
        })
        return named(r, function () {
            return "QRectF(" + this.x + ", " + this.y + ", " + this.width + ", " + this.height + ")"
        })
    }
    function vector(type, keys) {
        return function () {
            arity(arguments, keys.length)
            const v = {}
            for (let i = 0; i < keys.length; i++) v[keys[i]] = +arguments[i]
            return named(v, function () {
                return type + "(" + keys.map(function (k) { return this[k] }, this).join(", ") + ")"
            })
        }
    }
    Qt.vector2d = vector("QVector2D", ["x", "y"])
    Qt.vector3d = vector("QVector3D", ["x", "y", "z"])
    Qt.vector4d = vector("QVector4D", ["x", "y", "z", "w"])
    Qt.quaternion = function (scalar, x, y, z) {
        arity(arguments, 4)
        return named({ scalar: +scalar, x: +x, y: +y, z: +z }, function () {
            return "QQuaternion(scalar:" + this.scalar + ", vector:(" + this.x + ", " + this.y + ", " + this.z + "))"
        })
    }
    return Qt
})()"#;

/// Why a shipped module could not be made.
enum Unmade {
    /// It threw, or rquickjs refused it: told as any script error is.
    Js(rquickjs::Error),
    /// The list it came in is not whole: told as a warning.
    Missing(String),
}

/// Where a message goes in the script.
enum Handler {
    /// The script could not start: messages are dropped, as Qt drops them.
    None,
    /// `WorkerScript.onMessage`, read for each message: a script may set
    /// it again.
    Global,
    /// The module's exported `onMessage`.
    Export(Persistent<Function<'static>>),
}

/// The worker's state on its thread.
struct Serve {
    shared: Arc<Shared>,
    config: WorkerConfig,
    clock: Rc<Clock>,
    out: Rc<Outbox>,
    handler: Handler,
    /// Set when a message ran out of heap: the heap is collected once the
    /// runtime is free again.
    collect: Cell<bool>,
}

/// The worker's thread, from start to end. Never panics out: a panic in it
/// is caught, told as the worker's fault, and ends the worker.
pub(crate) fn run<M: Send + 'static>(start: Start<M>) {
    let Start {
        shared,
        inbox,
        source,
        config,
        ui,
        wrap,
    } = start;
    let on_rest = config.on_rest.clone();
    let clock = Rc::new(Clock::default());
    let out = Rc::new(Outbox {
        shared: shared.clone(),
        clock: clock.clone(),
        sink: Box::new(UiSink { ui, wrap }),
    });

    let made = Runtime::new().and_then(|rt| Context::full(&rt).map(|ctx| (rt, ctx)));
    let (rt, ctx) = match made {
        Ok(made) => made,
        Err(e) => {
            out.warn(format!(
                "{}: cannot make a script runtime: {e}",
                shared.label
            ));
            end(&shared, &out, on_rest.as_deref());
            return;
        }
    };
    configure(&rt, &ctx, &shared, &clock, &config);

    let mut serve = Serve {
        shared: shared.clone(),
        config,
        clock,
        out: out.clone(),
        handler: Handler::None,
        collect: Cell::new(false),
    };
    let served = panic::catch_unwind(AssertUnwindSafe(|| serve.serve(&rt, &ctx, &source, inbox)));
    shared.ready.store(false, Ordering::Release);
    match served {
        Ok(()) => {
            // A persistent value must go before its runtime does.
            serve.handler = Handler::None;
            drop(serve);
            drop(ctx);
            drop(rt);
        }
        Err(payload) => {
            // The panic may have left QuickJS mid-call, with values on its
            // stack that freeing the runtime would trip over: what it holds
            // is leaked instead. A panic is rare and ends the worker.
            let handler = std::mem::replace(&mut serve.handler, Handler::None);
            std::mem::forget(handler);
            std::mem::forget(ctx);
            std::mem::forget(rt);
            let message = panic_text(payload.as_ref());
            Shared::count(&shared.faults);
            out.last_word(Delivery::Fault {
                id: shared.id,
                fault: WorkerFault::Panic {
                    label: shared.label.clone(),
                    message,
                },
            });
        }
    }
    end(&shared, &out, on_rest.as_deref());
}

fn end(shared: &Shared, out: &Outbox, on_rest: Option<&(dyn Fn() + Send + Sync)>) {
    shared.ready.store(false, Ordering::Release);
    shared.running.store(0, Ordering::Release);
    shared.depth.store(0, Ordering::Relaxed);
    shared.alive.store(false, Ordering::Release);
    out.last_word(Delivery::Ended { id: shared.id });
    if let Some(on_rest) = on_rest {
        on_rest();
    }
}

fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "a panic that said nothing".to_owned()
    }
}

/// The runtime's limits and its interrupt handler.
fn configure(
    rt: &Runtime,
    ctx: &Context,
    shared: &Arc<Shared>,
    clock: &Rc<Clock>,
    config: &WorkerConfig,
) {
    if let Some(limit) = config.limits.memory_limit {
        rt.set_memory_limit(limit);
    }
    let stack = ljos_js::stack_for_this_thread(config.limits.max_stack);
    let raw = ctx.with(|c| c.as_raw());
    // SAFETY: the runtime is alive and only this thread uses it. Set
    // directly, as the UI's host sets it: rquickjs's setter turns anything
    // over 16 MiB into no limit at all, and the stack top is taken here, at
    // the bottom of the worker's own thread.
    unsafe {
        let rt = qjs::JS_GetRuntime(raw.as_ptr());
        qjs::JS_UpdateStackTop(rt);
        qjs::JS_SetMaxStackSize(rt, stack as _);
    }

    let shared = shared.clone();
    let clock = clock.clone();
    // QuickJS calls this every few thousand opcodes: three loads and, with
    // a time limit, one clock read.
    rt.set_interrupt_handler(Some(Box::new(move || {
        let why = if shared.stopping() {
            Some(Why::Stop)
        } else if shared.cut_off() {
            Some(Why::Cut)
        } else if clock.deadline.get().is_some_and(|at| Instant::now() >= at) {
            Some(Why::Deadline)
        } else {
            None
        };
        if why.is_some() {
            clock.fired.set(why);
        }
        why.is_some()
    })));

    let files = Files {
        transform: config.transform.clone(),
    };
    rt.set_loader(Beside, FromDisk(files));
}

impl Serve {
    fn serve(
        &mut self,
        rt: &Runtime,
        ctx: &Context,
        source: &Source,
        mut inbox: mpsc::Receiver<Entry>,
    ) {
        let tokio_rt = match tokio::runtime::Builder::new_current_thread().build() {
            Ok(tokio_rt) => tokio_rt,
            Err(e) => {
                self.out.warn(format!(
                    "{}: cannot start the worker's loop: {e}",
                    self.shared.label
                ));
                return;
            }
        };

        self.shared.running.store(LOADING, Ordering::Release);
        self.arm();
        let handler = ctx.with(|ctx| {
            self.install(&ctx);
            self.load(&ctx, source)
        });
        self.handler = handler;
        self.settle(rt);
        if self.shared.stopping() {
            return;
        }
        self.shared.ready.store(true, Ordering::Release);
        self.out.deliver(Delivery::Ready { id: self.shared.id });

        // A LocalSet, so that what a later step runs beside the loop (an
        // async host function's future) may hold the runtime's `!Send`
        // values.
        let local = tokio::task::LocalSet::new();
        local.block_on(&tokio_rt, async {
            let mut seq: u64 = 0;
            loop {
                let entry = match inbox.try_recv() {
                    Ok(entry) => entry,
                    Err(TryRecvError::Disconnected) => break,
                    Err(TryRecvError::Empty) => {
                        self.idle(rt);
                        match inbox.recv().await {
                            Some(entry) => {
                                Shared::count(&self.shared.wakes);
                                entry
                            }
                            None => break,
                        }
                    }
                };
                self.shared.depth.fetch_sub(1, Ordering::Relaxed);
                Shared::bump(&self.shared.drained);
                if self.shared.stopping() {
                    break;
                }
                match entry {
                    Entry::Panic(message) => panic!("{message}"),
                    Entry::Message(value) => {
                        seq += 1;
                        self.shared.running.store(seq, Ordering::Release);
                        self.arm();
                        // One flag load a message while nobody records.
                        let timed = self
                            .shared
                            .profiled
                            .load(Ordering::Relaxed)
                            .then(Instant::now);
                        ctx.with(|ctx| self.handle(&ctx, &value));
                        if let Some(began) = timed {
                            let waited = self.clock.waited.get();
                            self.shared
                                .record_script(began.elapsed().saturating_sub(waited));
                        }
                        self.settle(rt);
                    }
                }
            }
        });
    }

    /// Starts the time limit of what runs next.
    fn arm(&self) {
        self.clock.fired.set(None);
        self.clock.waited.set(Duration::ZERO);
        let deadline = self
            .config
            .limits
            .deadline
            .map(|limit| Instant::now() + limit);
        self.clock.deadline.set(deadline);
    }

    /// After a message, with the runtime free again.
    fn settle(&self, rt: &Runtime) {
        self.shared.running.store(0, Ordering::Release);
        self.clock.deadline.set(None);
        if self.collect.take() {
            rt.run_gc();
        }
    }

    /// The inbox is empty: what an observer reads of an idle worker. The
    /// heap is measured now, between messages, because measuring walks it
    /// and needs the runtime free; no clock asks for it, and nobody but an
    /// observer reads it, so it is measured only while one is attached.
    fn idle(&self, rt: &Runtime) {
        if observe::is_enabled() {
            let usage = rt.memory_usage();
            // At least 1: 0 says it was never measured.
            let bytes = u64::try_from(usage.malloc_size).unwrap_or(0).max(1);
            self.shared.heap_bytes.store(bytes, Ordering::Relaxed);
        }
        // Caught up: the next full inbox is a new spell, and warns again.
        self.shared.full_spell.store(false, Ordering::Release);
        let drained = self.shared.drained.load(Ordering::Relaxed);
        self.shared.rested.store(drained, Ordering::Release);
        if let Some(on_rest) = &self.config.on_rest {
            on_rest();
        }
    }

    /// The globals a worker's script has beside the language's own: no
    /// timers and nothing of the UI; of `Qt`, only what makes a value.
    fn install<'js>(&self, ctx: &Ctx<'js>) {
        let globals = ctx.globals();
        let made = (|| -> rquickjs::Result<()> {
            let console = Object::new(ctx.clone())?;
            for (name, level) in [
                ("log", LogLevel::Debug),
                ("debug", LogLevel::Debug),
                ("info", LogLevel::Info),
                ("warn", LogLevel::Warning),
                ("error", LogLevel::Critical),
            ] {
                console.set(name, self.logger(ctx, level)?)?;
            }
            globals.set("console", console)?;
            globals.set("print", self.logger(ctx, LogLevel::Debug)?)?;

            let out = self.out.clone();
            let send = Function::new(ctx.clone(), move |value: Opt<Value<'js>>| {
                if let Some(value) = value.0 {
                    out.post(&value);
                } else {
                    let id = out.shared.id;
                    out.deliver(Delivery::Reply {
                        id,
                        value: WorkerValue::Undefined,
                    });
                }
            })?;
            match self.config.api {
                Api::WorkerScript => {
                    let worker = Object::new(ctx.clone())?;
                    worker.set("sendMessage", send)?;
                    worker.set("onMessage", Value::new_undefined(ctx.clone()))?;
                    globals.set("WorkerScript", worker)?;
                    let mut options = EvalOptions::default();
                    options.strict = true;
                    options.filename = Some("Qt".to_owned());
                    let qt: Object = ctx.eval_with_options(QT_VALUES, options)?;
                    globals.set("Qt", qt)?;
                }
                Api::Module => globals.set("postMessage", send)?,
            }
            Ok(())
        })();
        if let Err(e) = made {
            self.failed(ctx, e);
        }
    }

    /// `console.*` at `level`: the arguments as text, space-separated.
    fn logger<'js>(&self, ctx: &Ctx<'js>, level: LogLevel) -> rquickjs::Result<Function<'js>> {
        let out = self.out.clone();
        Function::new(ctx.clone(), move |args: Rest<Value<'js>>| {
            let text = args
                .0
                .iter()
                .map(|v| v.get::<Coerced<String>>().map(|c| c.0).unwrap_or_default())
                .collect::<Vec<_>>()
                .join(" ");
            let id = out.shared.id;
            out.deliver(Delivery::Log { id, level, text });
        })
    }

    /// Runs the script's top level, and says where messages go.
    fn load<'js>(&self, ctx: &Ctx<'js>, source: &Source) -> Handler {
        let name = source.name();
        let files = Files {
            transform: self.config.transform.clone(),
        };
        let text = match source {
            Source::File(path) => files.read(path),
            Source::Text { name, text } => files.script(Path::new(name), text.clone()),
            Source::Lowered { entry, scripts } => {
                return self.load_lowered(ctx, &name, entry, scripts);
            }
        };
        let text = match text {
            Ok(text) => text,
            Err(why) => {
                self.out.warn(why);
                return Handler::None;
            }
        };

        if !source.is_module(self.config.api) {
            let mut options = EvalOptions::default();
            // Qt runs a worker's `.js` file as a sloppy script.
            options.strict = false;
            options.filename = Some(name);
            if let Err(e) = ctx.eval_with_options::<(), _>(text, options) {
                self.failed(ctx, e);
                return Handler::None;
            }
            self.run_jobs(ctx);
            return Handler::Global;
        }

        let declared = match Module::declare(ctx.clone(), name.clone(), text) {
            Ok(declared) => declared,
            Err(e) => {
                self.failed(ctx, e);
                return Handler::None;
            }
        };
        let (module, promise) = match declared.eval() {
            Ok(evaluated) => evaluated,
            Err(e) => {
                self.failed(ctx, e);
                return Handler::None;
            }
        };
        self.run_jobs(ctx);
        if promise.state() == PromiseState::Rejected {
            if let Some(Err(e)) = promise.result::<Value>() {
                self.failed(ctx, e);
            }
            return Handler::None;
        }
        match self.config.api {
            Api::WorkerScript => Handler::Global,
            Api::Module => {
                let export = module
                    .namespace()
                    .and_then(|ns| ns.get::<_, Value>("onMessage"));
                match export {
                    Ok(v) if v.is_function() => match v.into_function() {
                        Some(f) => Handler::Export(Persistent::save(ctx, f)),
                        None => Handler::None,
                    },
                    Ok(_) => {
                        self.out
                            .warn(format!("{name}: the module exports no onMessage function"));
                        Handler::None
                    }
                    Err(e) => {
                        self.failed(ctx, e);
                        Handler::None
                    }
                }
            }
        }
    }

    /// A module the compiler shipped: each module it imports made first,
    /// once, then the entry, whose exported `onMessage` takes the messages.
    fn load_lowered<'js>(
        &self,
        ctx: &Ctx<'js>,
        name: &str,
        entry: &str,
        scripts: &[LoweredScript],
    ) -> Handler {
        let mut made = HashMap::new();
        let exports = match self.make(ctx, entry, scripts, &mut made, &mut Vec::new()) {
            Ok(exports) => exports,
            Err(Unmade::Js(e)) => {
                self.failed(ctx, e);
                return Handler::None;
            }
            Err(Unmade::Missing(why)) => {
                self.out.warn(why);
                return Handler::None;
            }
        };
        self.run_jobs(ctx);
        let export = exports
            .as_object()
            .map(|o| o.get::<_, Value>("onMessage"))
            .transpose();
        match export {
            Ok(Some(v)) if v.is_function() => match v.into_function() {
                Some(f) => Handler::Export(Persistent::save(ctx, f)),
                None => Handler::None,
            },
            Ok(_) => {
                self.out
                    .warn(format!("{name}: the module exports no onMessage function"));
                Handler::None
            }
            Err(e) => {
                self.failed(ctx, e);
                Handler::None
            }
        }
    }

    /// What the shipped module `key` exports: its imports made before it,
    /// each module once however many import it, as an ECMAScript module is.
    fn make<'js>(
        &self,
        ctx: &Ctx<'js>,
        key: &str,
        scripts: &[LoweredScript],
        made: &mut HashMap<String, Value<'js>>,
        chain: &mut Vec<String>,
    ) -> Result<Value<'js>, Unmade> {
        if let Some(exports) = made.get(key) {
            return Ok(exports.clone());
        }
        let Some(script) = scripts.iter().find(|s| s.key == key) else {
            return Err(Unmade::Missing(format!(
                "{}: the module {key} was not shipped with the worker",
                self.shared.label
            )));
        };
        // The compiler refuses imports that go round; a list made by hand
        // could still hold one, and would recurse without end.
        if chain.iter().any(|k| k == key) {
            chain.push(key.to_owned());
            return Err(Unmade::Missing(format!(
                "{}: its imports go round: {}",
                script.name,
                chain.join(" -> ")
            )));
        }
        chain.push(key.to_owned());
        let mut imports = Vec::with_capacity(script.imports.len());
        for import in &script.imports {
            imports.push(self.make(ctx, import, scripts, made, chain)?);
        }
        chain.pop();
        let mut options = EvalOptions::default();
        options.strict = true;
        options.filename = Some(script.name.clone());
        let maker: Function = ctx
            .eval_with_options(script.source.clone(), options)
            .map_err(Unmade::Js)?;
        let list = Array::new(ctx.clone()).map_err(Unmade::Js)?;
        for (index, import) in imports.into_iter().enumerate() {
            list.set(index, import).map_err(Unmade::Js)?;
        }
        let exports: Value = maker
            .call((script.name.clone(), list))
            .map_err(Unmade::Js)?;
        made.insert(key.to_owned(), exports.clone());
        Ok(exports)
    }

    /// One message: the handler, then the promise jobs it made.
    fn handle<'js>(&self, ctx: &Ctx<'js>, value: &WorkerValue) {
        let called = match &self.handler {
            Handler::None => return,
            Handler::Global => {
                let target = ctx
                    .globals()
                    .get::<_, Object>("WorkerScript")
                    .and_then(|w| Ok((w.get::<_, Value>("onMessage")?, w)));
                let Ok((on_message, worker)) = target else {
                    return;
                };
                let Some(on_message) = on_message.into_function() else {
                    // No handler set: dropped, as Qt drops it.
                    return;
                };
                value
                    .to_js(ctx)
                    .and_then(|arg| on_message.call::<_, Value>((This(worker), arg)))
            }
            Handler::Export(on_message) => on_message.clone().restore(ctx).and_then(|f| {
                let arg = value.to_js(ctx)?;
                f.call::<_, Value>((arg,))
            }),
        };
        match called {
            Ok(answer) => {
                if self.config.api == Api::Module {
                    self.answer(ctx, answer);
                }
            }
            Err(e) => self.failed(ctx, e),
        }
        self.run_jobs(ctx);
    }

    /// What a module's `onMessage` returned: posted, a promise once it
    /// settles; `undefined` posts nothing.
    fn answer<'js>(&self, ctx: &Ctx<'js>, answer: Value<'js>) {
        if answer.is_undefined() {
            return;
        }
        let Some(promise) = answer.as_promise().cloned() else {
            self.out.post(&answer);
            return;
        };
        let attached = (|| -> rquickjs::Result<()> {
            let out = self.out.clone();
            let on_done = Function::new(ctx.clone(), move |v: Opt<Value<'js>>| {
                if let Some(v) = v.0.filter(|v| !v.is_undefined()) {
                    out.post(&v);
                }
            })?;
            let out = self.out.clone();
            let label = self.shared.label.clone();
            let on_failed = Function::new(ctx.clone(), move |reason: Opt<Value<'js>>| {
                if let Some(reason) = reason.0 {
                    report_thrown(&out, &label, &reason, &Cell::new(false));
                }
            })?;
            let then: Function = promise.then()?;
            then.call::<_, Value>((This(promise.clone()), on_done, on_failed))?;
            Ok(())
        })();
        if let Err(e) = attached {
            self.failed(ctx, e);
        }
    }

    /// Runs the promise jobs pending, the ones they make included. A job
    /// that cannot finish (interrupted, out of heap) ends the run.
    fn run_jobs<'js>(&self, ctx: &Ctx<'js>) {
        loop {
            let mut job_ctx = std::ptr::null_mut();
            // SAFETY: the runtime is this context's, locked by the `with`
            // this runs in; one context per runtime, so a job that fails
            // leaves its exception on this one.
            let ran = unsafe {
                let rt = qjs::JS_GetRuntime(ctx.as_raw().as_ptr());
                qjs::JS_ExecutePendingJob(rt, &mut job_ctx)
            };
            if ran == 0 {
                return;
            }
            if ran < 0 {
                let thrown = ctx.catch();
                self.thrown(&thrown);
                return;
            }
        }
    }

    /// A call that failed: an exception is told by [`Serve::thrown`], any
    /// other error as a warning.
    fn failed<'js>(&self, ctx: &Ctx<'js>, error: rquickjs::Error) {
        if matches!(error, rquickjs::Error::Exception) {
            let thrown = ctx.catch();
            self.thrown(&thrown);
        } else {
            // What rquickjs refused before running anything (a name with a
            // NUL in it, say): the interrupt cannot have fired.
            self.out.warn(format!("{}: {error}", self.shared.label));
        }
    }

    /// What the script threw, or what stopped it.
    fn thrown(&self, thrown: &Value<'_>) {
        match self.clock.fired.take() {
            Some(Why::Deadline) => {
                let after = self.config.limits.deadline.unwrap_or_default();
                self.out.fault(WorkerFault::Interrupted {
                    label: self.shared.label.clone(),
                    after,
                });
                return;
            }
            // Stopped or cut off: its owner has moved on and is not told.
            Some(Why::Stop | Why::Cut) => return,
            None => {}
        }
        report_thrown(&self.out, &self.shared.label, thrown, &self.collect);
    }
}

/// An exception as a warning in Qt's words (`file:line: Name: message`,
/// `file:line:column:` for a syntax error), or running out of heap as the
/// worker's fault.
fn report_thrown(out: &Outbox, label: &str, thrown: &Value<'_>, collect: &Cell<bool>) {
    match ljos_js::describe_thrown(thrown, label) {
        JsFault::JsOutOfMemory { .. } => {
            collect.set(true);
            out.fault(WorkerFault::OutOfMemory {
                label: label.to_owned(),
            });
        }
        JsFault::JsException {
            message,
            stack,
            file,
            line,
            ..
        } => {
            let place = match (file, line) {
                (Some(file), Some(line)) => {
                    let column = message
                        .starts_with("SyntaxError")
                        .then(|| column_of(&stack, &file, line))
                        .flatten();
                    match column {
                        Some(column) => format!("{file}:{line}:{column}"),
                        None => format!("{file}:{line}"),
                    }
                }
                (Some(file), None) => file,
                (None, _) => label.to_owned(),
            };
            out.warn(format!("{place}: {message}"));
        }
        other => out.warn(format!("{label}: {other}")),
    }
}

/// The column of `file:line:column` in a stack, which QuickJS writes for
/// where a syntax error was found.
fn column_of(stack: &str, file: &str, line: u32) -> Option<u32> {
    let at = format!("{file}:{line}:");
    let rest = &stack[stack.find(&at)? + at.len()..];
    let digits = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..digits].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_syntax_errors_column_is_read_from_its_stack() {
        let stack = "    at /w/broken.js:2:1\n";
        assert_eq!(column_of(stack, "/w/broken.js", 2), Some(1));
        assert_eq!(column_of(stack, "/w/broken.js", 3), None);
    }
}
