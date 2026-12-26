use std::{
    any::Any,
    cell::{Cell, RefCell},
    ops::Deref,
    panic::{AssertUnwindSafe, catch_unwind},
    ptr::NonNull,
    rc::{Rc, Weak},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use rquickjs::{
    Array, Context, Ctx, Exception, Function, Module, Object, Persistent, Runtime, Type, Value,
    function::{Args, Rest, This},
    object::{Accessor, Property},
};
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SlotMap, new_key_type};

mod answer;
mod direct;
mod live_list;
mod namespace;
mod signal_fn;
mod snapshot;
pub use direct::{DirectCall, DirectParam};

use crate::{
    Bytecode, HostError, HostObjects, HostTypeId, JsConfig, JsFault, JsRef, JsValue, MethodDef,
    MethodFace, PlainValue, PropDef, Seen, SignalDef, Slice, SourceMapper, SourceText, TypeDef,
    ValueKind,
    heap::{Counted, HeapCount, MallocOwners, MallocPeak, ObjectDigest, is_oom_error},
    objects::{
        HostWrapper, JS_SetComparedAsFirst, new_wrapper, register_wrapper_class, wrapper_id,
        wrapper_named,
    },
    value::{DateAt, Pending, WeakRef},
};

unsafe extern "C" {
    // Ljós's patch to the vendored quickjs.c (vendor/QUICKJS.md).
    fn JS_PollInterruptSoon(ctx: *mut rquickjs::qjs::JSContext);
}

/// A Rust function callable from JS as a global (see
/// [`JsHost::set_global_function`]).
pub type HostFn = Rc<dyn for<'js> Fn(&Scope<'js>, &[JsValue]) -> Result<JsValue, HostError>>;

new_key_type! {
    /// A function exported from a loaded module (or otherwise registered).
    pub struct FnId;
}

struct FnEntry {
    func: Persistent<Function<'static>>,
    /// `module::export`, used as the label in budget logs.
    name: Rc<str>,
}

/// What the interrupt handler reads. Separate from [`HostState`] so the
/// handler stored in the runtime does not keep the whole state alive.
///
/// Each run has a deadline of its own: a run nested in a dispatch (the
/// `Component.onCompleted` of an object a handler makes) gets a whole
/// slice, and the time it took is given back to the runs it is in. Native
/// work a script asks for ([`JsHost::native`]) is given back to all of
/// them. Two limits are never given time back for nested runs: `cap`, on
/// the dispatch's JavaScript as a whole, and `ceiling`, on its time with
/// native work included. Runs nested in native work (the bindings of the
/// objects it makes) are that work's, and given back to `cap` with it.
///
/// `cap` and `ceiling` are the dispatch's script's to meet: one passed while
/// a nested run polls is held (`held`) until control comes back to the
/// script, which then polls at once and is stopped, so the fault names the
/// run that overran and the nested run, within its own slice, finishes
/// (#1072). QuickJS counts polls across all runs, so a script that only
/// sets nested runs off, or waits on native work making many objects, may
/// hardly poll itself: nested work is let run one more slice past the limit
/// at most, then stopped where it polls.
///
/// The deadlines are on the wall clock, which costs almost nothing to read,
/// and time the thread did not have the processor is excused from all of
/// them. The thread's own clock can be a system call, and most runs end
/// before the first poll, so it is read at the first poll of a dispatch and
/// again only when a deadline looks passed.
#[derive(Default)]
struct InterruptState {
    /// The earliest of the innermost run's deadline, `cap` and `ceiling`:
    /// what the handler compares the clock with.
    due: Cell<Option<Instant>>,
    /// The innermost run's deadline.
    deadline: Cell<Option<Instant>>,
    /// The deadlines of the runs it is nested in, outermost first.
    outer: RefCell<Vec<Instant>>,
    cap: Cell<Option<Instant>>,
    ceiling: Cell<Option<Instant>>,
    /// The time given back so far in this dispatch, for a run or native
    /// call around others to give back only what they did not.
    given: Cell<Duration>,
    /// The time given back to `cap` so far in this dispatch, for native
    /// work around other native work to give back only what it did not.
    capped: Cell<Duration>,
    /// How deep in native work the dispatch is: a run that ends in it gives
    /// its time back to `cap` as it ends, before the work around it does.
    in_native: Cell<u32>,
    /// How many runs deep the dispatch is, past its own.
    nested: Cell<u32>,
    /// Set once `cap` or `ceiling` passed while a nested run polled: until
    /// when the nested work may go on before it is stopped instead.
    held: Cell<Option<Instant>>,
    /// The dispatch's hard slice: how long `held` lets nested work go on.
    hard: Cell<Duration>,
    /// A poll was asked for ([`JsHost::poll_soon_if_held`]), which is not 10k
    /// jumps and calls of work.
    asked: Cell<bool>,
    /// The native work in this dispatch, for the warning of an interrupt.
    native: Cell<Duration>,
    fired: Cell<bool>,
    /// The nested run an interrupt stopped, named for the dispatch's fault.
    stopped_in: RefCell<Option<String>>,
    clock: RefCell<Option<JsClock>>,
    /// When the dispatch began, until its first poll.
    began: Cell<Option<Instant>>,
    /// The wall clock and the thread's clock at the dispatch's first poll.
    polled: Cell<Option<(Instant, Instant)>>,
    /// The time off the processor excused since `polled`.
    excused: Cell<Duration>,
    /// How many times QuickJS has polled the handler: once per 10k jumps
    /// and calls, a count of script work that no clock moves.
    polls: Cell<u64>,
}

/// What the time is, for the limits on a run of JavaScript; a test sets
/// one in place of the wall clock ([`JsHost::set_clock`]). It is told what
/// the time is read for.
pub type JsClock = Rc<dyn Fn(Timing) -> Instant>;

/// What a [`JsClock`] is read for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timing {
    /// The interrupt handler, about every 10k opcodes.
    Poll,
    /// A run of JavaScript begins.
    Enter,
    /// A run of JavaScript ends.
    Leave,
    /// Native work a script asked for begins ([`JsHost::native`]).
    NativeBegin,
    /// That native work ends.
    NativeEnd,
    /// The time the thread has had the processor, read in place of the
    /// system's clock for it, to tell the time it lost from the time it
    /// used. Only differences between two readings mean anything.
    Thread,
}

/// Counts a [`JsHost::native`] call, or a nested run, as under way until
/// it returns or unwinds.
struct Within<'a>(&'a Cell<u32>);

impl<'a> Within<'a> {
    fn enter(depth: &'a Cell<u32>) -> Self {
        depth.set(depth.get() + 1);
        Self(depth)
    }
}

impl Drop for Within<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get().saturating_sub(1));
    }
}

/// How many slices one dispatch's JavaScript may take with its nested runs.
const CAP: u32 = 4;
/// How many slices one dispatch may take with its native work included.
const CEILING: u32 = 50;

impl InterruptState {
    fn now(&self, at: Timing) -> Instant {
        match &*self.clock.borrow() {
            Some(clock) => clock(at),
            None => Instant::now(),
        }
    }

    /// The thread's clock; `None` on a target that has none, where the
    /// limits count all the time that passes.
    fn thread_now(&self) -> Option<Instant> {
        match &*self.clock.borrow() {
            Some(clock) => Some(clock(Timing::Thread)),
            None => crate::thread_time::now(),
        }
    }

    /// What the interrupt handler asks, about every 10k opcodes.
    fn overdue(&self) -> bool {
        if self.due.get().is_none() {
            return false;
        }
        let now = self.now(Timing::Poll);
        if let Some(began) = self.began.take() {
            // Only 10k opcodes at most ran before this poll: what took time
            // until now was native work or the processor being away, and
            // with no earlier reading nothing tells them apart. Neither is
            // the script's.
            if let Some(thread) = self.thread_now() {
                self.polled.set(Some((now, thread)));
                self.excuse((now - began).saturating_sub(self.given.get()));
            }
        } else if self.due.get().is_some_and(|due| now >= due)
            && let Some((wall, thread)) = self.polled.get()
            && let Some(thread_now) = self.thread_now()
        {
            let off = (now - wall).saturating_sub(thread_now - thread);
            self.excuse(off.saturating_sub(self.excused.replace(off)));
        }
        let passed = |d: Option<Instant>| d.is_some_and(|d| now >= d);
        if passed(self.deadline.get()) {
            return true;
        }
        if !passed(self.cap.get()) && !passed(self.ceiling.get()) {
            // Given back or excused since it was held.
            if self.held.take().is_some() {
                self.settle();
            }
            return false;
        }
        if self.outermost() {
            return true;
        }
        match self.held.get() {
            Some(until) => now >= until,
            None => {
                self.held.set(Some(now + self.hard.get()));
                self.settle();
                false
            }
        }
    }

    /// Whether the dispatch's own script is what runs now, not a run nested
    /// in it or native work it waits on.
    fn outermost(&self) -> bool {
        self.nested.get() == 0 && self.in_native.get() == 0
    }

    /// Moves every limit on by time that was nobody's work.
    fn excuse(&self, off: Duration) {
        let on = |d: Option<Instant>| d.map(|d| d + off);
        self.deadline.set(on(self.deadline.get()));
        for d in self.outer.borrow_mut().iter_mut() {
            *d += off;
        }
        self.cap.set(on(self.cap.get()));
        self.ceiling.set(on(self.ceiling.get()));
        self.held.set(on(self.held.get()));
        self.settle();
    }

    fn settle(&self) {
        // Once held, the limits have passed: only the end of the hold, or
        // the innermost run's own deadline, is still to come.
        let limits = match self.held.get() {
            Some(until) => [Some(until), None],
            None => [self.cap.get(), self.ceiling.get()],
        };
        let due = [self.deadline.get()]
            .into_iter()
            .chain(limits)
            .flatten()
            .min();
        self.due.set(due);
    }

    /// Arms a dispatch that began at `start`; `None` disarms.
    fn arm(&self, start: Instant, slice: Option<Slice>) {
        self.outer.borrow_mut().clear();
        self.given.set(Duration::ZERO);
        self.capped.set(Duration::ZERO);
        self.in_native.set(0);
        self.nested.set(0);
        self.held.set(None);
        self.asked.set(false);
        self.hard.set(slice.map_or(Duration::ZERO, |s| s.hard));
        self.native.set(Duration::ZERO);
        self.deadline.set(slice.map(|s| start + s.hard));
        self.cap.set(slice.map(|s| start + s.hard * CAP));
        self.ceiling.set(slice.map(|s| start + s.hard * CEILING));
        self.began.set(slice.map(|_| start));
        self.polled.set(None);
        self.excused.set(Duration::ZERO);
        self.settle();
    }

    /// Moves the deadlines on by what a run or a native call that took
    /// `took`, from when `given` was `before`, has not given back already.
    fn give_back(&self, took: Duration, before: Duration, native: bool) {
        let extra = took.saturating_sub(self.given.get().saturating_sub(before));
        self.given.set(before + took);
        let on = |d: Option<Instant>| d.map(|d| d + extra);
        self.deadline.set(on(self.deadline.get()));
        for d in self.outer.borrow_mut().iter_mut() {
            *d += extra;
        }
        if native {
            self.native.set(self.native.get() + extra);
        }
        self.settle();
    }

    /// Moves `cap` on by native work that took `took`, from when `capped`
    /// was `before`, the runs nested in it included: they are its work (the
    /// bindings of the objects it makes), not the dispatch's script, each
    /// is held to its own slice, and `ceiling` still holds them all.
    /// `now` is when the native work ended: a hold on a `cap` that is ahead
    /// of it again is over, so a `cap` passed later is held anew.
    fn give_back_cap(&self, took: Duration, before: Duration, now: Instant) {
        let extra = took.saturating_sub(self.capped.get().saturating_sub(before));
        self.capped.set(before + took);
        self.cap.set(self.cap.get().map(|d| d + extra));
        let ahead = |d: Option<Instant>| d.is_none_or(|d| now < d);
        if ahead(self.cap.get()) && ahead(self.ceiling.get()) {
            self.held.set(None);
        }
        self.settle();
    }
}

/// A method of an object by its number, as scripts have it.
type KeptMethod = (u32, Persistent<Function<'static>>);

pub(crate) struct HostState {
    fns: RefCell<SlotMap<FnId, FnEntry>>,
    /// Prototype per registered type, indexed by [`HostTypeId`]; None
    /// where one was let go of, for the next type to take.
    types: RefCell<Vec<Option<Persistent<Object<'static>>>>>,
    /// The names each prototype of [`HostState::types`] has, in the order
    /// they were given it, for a type made from it to list them in.
    listings: RefCell<Vec<Option<Rc<Listing>>>>,
    /// Engine-owned wrappers. Kept strongly so identity is stable and so the
    /// Engine decides when a wrapper may die ([`JsHost::drop_wrapper`]).
    wrappers: RefCell<FxHashMap<u64, Kept>>,
    /// The methods read off each object by a name that is a property to
    /// some file ([`TypeDef::shadowed`]), by their number: no wrapper can
    /// keep them ([`keep_method`]), and each is one function to whoever
    /// reads it. They hold numbers only ([`make_method`]), so none keeps
    /// its object.
    methods: RefCell<FxHashMap<u64, Vec<KeptMethod>>>,
    host: RefCell<Option<Rc<dyn HostObjects>>>,
    released: Rc<RefCell<Vec<u64>>>,
    /// The objects scripts own ([`JsHost::give_to_script`]), each with
    /// how many of the wrappers made for it are still alive. One at most
    /// is reachable; one more may be dead and not yet reported.
    owned: RefCell<FxHashMap<u64, u32>>,
    /// Made with the first wrapper of a script-owned object.
    owned_face: RefCell<Option<OwnedFace>>,
    mapper: RefCell<Option<Rc<SourceMapper>>>,
    text: RefCell<Option<Rc<SourceText>>>,
    entered: Cell<bool>,
    /// Something may have let go of a script value since the collector
    /// last ran, or since [`JsHost::may_hold_garbage`] last found nothing
    /// had: a run that did not run out (one that did owes a collection
    /// instead, [`JsHost::wants_idle_collect`]), or the host dropping a
    /// value it held. What it let go of may be cycles only the collector
    /// frees, with the heap no bigger for it.
    let_go: Cell<bool>,
    /// A run nested in this dispatch was interrupted: the dispatch is over,
    /// and the script that called back is stopped as it gets control back.
    stopped: Cell<bool>,
    /// JS values held by Rust through [`JsRef`].
    handles: RefCell<FxHashMap<u64, Held>>,
    /// The reference given out for each held JS object, by the object's
    /// address, so one object has one [`JsRef`] while any is held and
    /// equal references mean the same object. The address cannot be
    /// another object's while the entry in `handles` keeps this one alive.
    by_object: RefCell<FxHashMap<usize, (u64, WeakRef)>>,
    /// Whether an array crosses to the embedder by reference
    /// ([`HostObjects::arrays_by_reference`]).
    arrays_by_reference: Cell<bool>,
    next_handle: Cell<u64>,
    /// Keys of dropped [`JsRef`]s. A mutex because a `JsRef` may be dropped
    /// on any thread; only this host ever drains it.
    handle_release: Arc<Mutex<Vec<u64>>>,
    /// The buffers a drain works in, kept between drains: nested runs drain
    /// often, and each would otherwise leave the queue to grow again from
    /// nothing and collect into a new list.
    release_spare: RefCell<(Vec<u64>, Vec<Held>)>,
    /// Made by the first colour that crosses; most hosts never see one
    /// before their first QML file does.
    color: RefCell<Option<ColorFace>>,
    /// Indexed by [`ValueKind`].
    kinds: RefCell<Vec<KindFace>>,
    /// A panic in a raw accessor ([`raw_accessor`]), which cannot unwind
    /// through QuickJS: kept until the dispatch is back in Rust.
    panicked: RefCell<Option<Box<dyn Any + Send>>>,
    /// The QuickJS class of every wrapper (objects::register_wrapper_class).
    wrapper_class: rquickjs::qjs::JSClassID,
    /// The class of [`JsValue::LiveList`] (live_list.rs), its prototype
    /// and an object that keeps the prototype's shape, made with the first
    /// list, and the atom of `length` it answers.
    list_class: rquickjs::qjs::JSClassID,
    list_proto: RefCell<Option<(Persistent<Object<'static>>, Persistent<Object<'static>>)>>,
    length_atom: rquickjs::qjs::JSAtom,
    /// The class of what a script reads of a signal (signal_fn.rs), and
    /// whether `Function.prototype` has `connect` and `disconnect` yet:
    /// they are given with the first host type, so a host without objects
    /// is left as QuickJS makes it.
    signal_class: rquickjs::qjs::JSClassID,
    /// The class of what a script reads of a signal's handler.
    handler_class: rquickjs::qjs::JSClassID,
    connect_installed: Cell<bool>,
    /// The class of a global with constants ([`JsHost::set_namespace`]).
    namespace_class: rquickjs::qjs::JSClassID,
    /// Those globals, in the order they were made. A script can put
    /// something else under the name, and what is made over one later is
    /// over the one the host made all the same.
    namespaces: RefCell<Vec<Persistent<Object<'static>>>>,
    /// The functions of [`JsHost::set_global_function`], by the `magic`
    /// QuickJS calls them with.
    globals: RefCell<Vec<HostFn>>,
}

/// One JS value held for Rust.
struct Held {
    value: Persistent<Value<'static>>,
    /// Its key in `by_object`, when it is an object.
    object: Option<usize>,
}

/// The JS side of one [`ValueKind`].
struct KindFace {
    make: Persistent<Function<'static>>,
    /// The prototype of every value of the kind, held so that its address
    /// stays its own.
    #[allow(dead_code, reason = "held for `proto_at`")]
    proto: Persistent<Object<'static>>,
    /// The address of `proto`: what tells a value of the kind from any
    /// other object, without a lookup in JS.
    proto_at: usize,
    /// Shared, so that reading a value does not copy the names.
    fields: Rc<[String]>,
    /// `Object.isFrozen`, as it was when the kind was defined.
    is_frozen: Persistent<Function<'static>>,
    /// The values of the kind that crossed last, newest first, with their
    /// fields. Only frozen ones: their fields cannot change, so the same
    /// fields are the same object, which a kind that keeps one object per
    /// value would give anyway. A value read and written back, such as a
    /// font whose member a script sets, then costs neither a `make` nor a
    /// read of each field.
    recent: RefCell<Vec<(Persistent<Object<'static>>, Vec<JsValue>)>>,
}

/// How many values of a kind [`KindFace::recent`] keeps.
const RECENT_VALUES: usize = 4;

/// Finds the wrapper of a script-owned object while a script still holds
/// it, so the object is one object to the script however often it crosses.
/// Held weakly: the collector is what says nobody holds it any more.
struct OwnedFace {
    get: Persistent<Function<'static>>,
    set: Persistent<Function<'static>>,
}

const OWNED_FACE: &str = r"
(function () {
  const live = new Map();
  let sweepAt = 64;
  return {
    get(key) {
      const ref = live.get(key);
      return ref === undefined ? undefined : ref.deref();
    },
    set(key, made) {
      live.set(key, new WeakRef(made));
      if (live.size >= sweepAt) {
        for (const [k, w] of live) if (w.deref() === undefined) live.delete(k);
        sweepAt = Math.max(64, live.size * 2);
      }
    },
  };
})()
";

/// The JS side of [`JsValue::Color`] (see [`crate::color`]).
struct ColorFace {
    make: Persistent<Function<'static>>,
    /// What tells a colour from any other object coming back from JS.
    proto: Persistent<Object<'static>>,
    /// The address of `proto`, as [`KindFace::proto_at`].
    proto_at: usize,
}

impl HostState {
    /// Frees the JS values of dropped [`JsRef`]s. The values are removed from
    /// the table first and dropped after the borrow ends, because freeing an
    /// object can run finalisers.
    fn drain_handles(&self) {
        // Taken out, not borrowed, as a finaliser may drain again.
        let (mut keys, mut freed) = std::mem::take(&mut *self.release_spare.borrow_mut());
        match self.handle_release.lock() {
            Ok(mut q) if !q.is_empty() => std::mem::swap(&mut *q, &mut keys),
            _ => {
                *self.release_spare.borrow_mut() = (keys, freed);
                return;
            }
        }
        {
            let mut handles = self.handles.borrow_mut();
            let mut by_object = self.by_object.borrow_mut();
            freed.extend(keys.iter().filter_map(|k| {
                let held = handles.remove(k)?;
                // The object may have been given a new reference since
                // this one was dropped; that entry stays.
                if let Some(at) = held.object
                    && by_object.get(&at).is_some_and(|(key, _)| key == k)
                {
                    by_object.remove(&at);
                }
                Some(held)
            }));
        }
        if !freed.is_empty() {
            self.let_go.set(true);
        }
        keys.clear();
        freed.clear();
        *self.release_spare.borrow_mut() = (keys, freed);
    }

    fn host(&self) -> Result<Rc<dyn HostObjects>, rquickjs::Error> {
        self.host.borrow().clone().ok_or_else(|| {
            rquickjs::Error::new_from_js_message("host", "objects", "no HostObjects installed")
        })
    }
}

/// Access to the entered context, passed to [`JsHost::enter`] closures and to
/// [`HostObjects`] callbacks. It is cheap to clone.
#[derive(Clone)]
pub struct Scope<'js> {
    ctx: Ctx<'js>,
    state: Rc<HostState>,
}

impl std::fmt::Debug for Scope<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scope").finish_non_exhaustive()
    }
}

impl<'js> Deref for Scope<'js> {
    type Target = Ctx<'js>;
    fn deref(&self) -> &Ctx<'js> {
        &self.ctx
    }
}

impl<'js> Scope<'js> {
    pub fn ctx(&self) -> &Ctx<'js> {
        &self.ctx
    }

    /// What a host callback gives back to the script that called it. Once a
    /// run nested in the dispatch has been interrupted, the script is
    /// interrupted too, uncatchably: QuickJS asks whether to interrupt only
    /// every so many steps, and that can keep landing in the nested runs
    /// while the script around them never stops.
    fn back<T>(&self, r: rquickjs::Result<T>) -> rquickjs::Result<T> {
        if !self.state.stopped.get() {
            return r;
        }
        if matches!(r, Err(rquickjs::Error::Exception)) {
            let _ = self.ctx.catch();
        }
        let e = Exception::from_message(self.ctx.clone(), "interrupted")?;
        // SAFETY: both are alive for the call; the flag only marks the
        // error object, as QuickJS marks the one its own interrupt throws.
        unsafe {
            rquickjs::qjs::JS_SetUncatchableError(
                self.ctx.as_raw().as_ptr(),
                e.as_value().as_raw(),
            );
        }
        Err(self.ctx.throw(e.into_value()))
    }

    /// Calls an exported function. Safe to use from inside a [`HostObjects`]
    /// callback (re-entrancy): it runs on the context that is already entered.
    pub fn call(&self, f: FnId, args: &[JsValue]) -> rquickjs::Result<JsValue> {
        let func = {
            let fns = self.state.fns.borrow();
            fns.get(f).map(|e| e.func.clone())
        };
        let Some(func) = func else {
            return Err(Exception::throw_message(&self.ctx, "stale function handle"));
        };
        let func = func.restore(&self.ctx)?;
        let mut a = Args::new(self.ctx.clone(), args.len());
        for arg in args {
            a.push_arg(self.to_value(arg)?)?;
        }
        let out: Value<'js> = func.call_arg(a)?;
        self.script_value(&out)
    }

    /// Calls an exported function with an explicit `this` (signal handlers
    /// run with `this` bound to their scope object).
    pub fn call_with_this(
        &self,
        f: FnId,
        this: &JsValue,
        args: &[JsValue],
    ) -> rquickjs::Result<JsValue> {
        let func = {
            let fns = self.state.fns.borrow();
            fns.get(f).map(|e| e.func.clone())
        };
        let Some(func) = func else {
            return Err(Exception::throw_message(&self.ctx, "stale function handle"));
        };
        let func = func.restore(&self.ctx)?;
        self.invoke(&func, this, args)
    }

    /// Calls a function held through a [`JsRef`] (a handler given to
    /// `connect`, a `Qt.binding` function, a `callLater` target).
    pub fn call_ref(
        &self,
        f: &JsRef,
        this: &JsValue,
        args: &[JsValue],
    ) -> rquickjs::Result<JsValue> {
        let value = self.restore(f)?;
        let Some(func) = value.into_function() else {
            return Err(Exception::throw_type(&self.ctx, "not a function"));
        };
        self.invoke(&func, this, args)
    }

    /// After a call of the function `export` of `file`'s module threw:
    /// a `not a function` thrown by that function's own code, at a call
    /// `root.a.name(...)` whose `root` is one of its `params`, is worded
    /// as Qt's engine words it, with what `root.a` is: `Property 'name' of
    /// object QQuickItem(0x…) is not a function`. A call of one of the
    /// names in `takes`, the function's own parameters, which `args` hold
    /// after `params`, says what it was given: `7 is not a function`. The
    /// function's values are gone once it has thrown, but its parameters
    /// are the caller's `args`; what is called through a local of its own,
    /// or a parameter it gives another value, keeps QuickJS's words. Only
    /// a call that threw pays for this. Gives the exception back, pending
    /// again.
    pub fn retell_failed_call(
        &self,
        file: &str,
        export: &str,
        params: &[&str],
        takes: &[&str],
        args: &[JsValue],
    ) -> rquickjs::Error {
        let thrown = self.ctx.catch();
        let _ = self.retell(&thrown, file, export, params, takes, args);
        // What the retelling threw is dropped; the call's error stands.
        let _ = self.ctx.catch();
        self.ctx.throw(thrown)
    }

    fn retell(
        &self,
        thrown: &Value<'js>,
        file: &str,
        export: &str,
        params: &[&str],
        takes: &[&str],
        args: &[JsValue],
    ) -> Option<()> {
        let e = Exception::from_object(thrown.as_object()?.clone())?;
        if e.message()? != "not a function" {
            return None;
        }
        let stack = e.stack()?;
        // It threw in the function itself, or in the method it applies; in
        // one nested in it a parameter's name may be a local of its own.
        let mut frames = named_frames(&stack);
        let (name, at) = frames.next()?;
        if name != export && (frames.next()? != ("apply", "native") || frames.next()?.0 != export) {
            return None;
        }
        let mut place = at.rsplitn(3, ':');
        let (col, line, module) = (place.next()?, place.next()?, place.next()?);
        let (line, col) = (line.parse().ok()?, col.parse().ok()?);
        let mapper = self.state.mapper.borrow().clone()?;
        if mapper(module, line)?.0 != file {
            return None;
        }
        let text = self.state.text.borrow().clone()?;
        let (path, prop) = called_member(&text(module, line)?, col)?;
        let lines = |l| text(module, l);
        // What a name of the function's own holds: one of `params`, one of
        // `takes` it has not given another value, or a local it declared
        // as a path of those and has not given another value since.
        let value_of = |path: &[String]| -> Option<Value<'js>> {
            let (root, rest) = path.split_first()?;
            let mut v = if let Some(at) = params.iter().position(|p| *p == root.as_str()) {
                self.to_value(args.get(at)?).ok()?
            } else {
                let at = takes.iter().position(|p| *p == root.as_str())?;
                if rebound_before(&lines, export, line, col, root)? {
                    return None;
                }
                // A parameter the caller left out holds undefined.
                match args.get(params.len() + at) {
                    Some(a) => self.to_value(a).ok()?,
                    None => Value::new_undefined(self.ctx.clone()),
                }
            };
            for m in rest {
                v = v.as_object()?.get(m.as_str()).ok()?;
            }
            Some(v)
        };
        let through_local = |name: &str| -> Option<Value<'js>> {
            let chain = local_alias(&lines, export, line, col, name)?;
            // A local of a local is not followed.
            if !params.contains(&chain[0].as_str()) && !takes.contains(&chain[0].as_str()) {
                return None;
            }
            value_of(&chain)
        };
        let shown = |v: Value<'js>| {
            v.get::<rquickjs::convert::Coerced<String>>()
                .ok()
                .map(|c| c.0)
        };
        if path.is_empty() {
            let v = value_of(std::slice::from_ref(&prop)).or_else(|| through_local(&prop))?;
            return e
                .as_object()
                .set("message", format!("{} is not a function", shown(v)?))
                .ok();
        }
        let mut v = value_of(&path[..1]).or_else(|| through_local(&path[0]))?;
        for m in &path[1..] {
            v = v.as_object()?.get(m.as_str()).ok()?;
        }
        e.as_object()
            .set(
                "message",
                format!(
                    "Property '{prop}' of object {} is not a function",
                    shown(v)?
                ),
            )
            .ok()
    }

    fn invoke(
        &self,
        func: &Function<'js>,
        this: &JsValue,
        args: &[JsValue],
    ) -> rquickjs::Result<JsValue> {
        let mut a = Args::new(self.ctx.clone(), args.len());
        a.this(self.to_value(this)?)?;
        for arg in args {
            a.push_arg(self.to_value(arg)?)?;
        }
        let out: Value<'js> = func.call_arg(a)?;
        self.script_value(&out)
    }

    /// The JS value behind a [`JsRef`]. An array made on the Rust side
    /// ([`JsRef::array`]) becomes a JS array here, the first time.
    pub fn restore(&self, r: &JsRef) -> rquickjs::Result<Value<'js>> {
        let Some(key) = r.key() else {
            return self.materialise(r);
        };
        match self.handle(key) {
            Some(p) => p.restore(&self.ctx),
            None => Err(self.stale()),
        }
    }

    /// What is held under `key`, with no error made where nothing is.
    fn handle(&self, key: u64) -> Option<Persistent<Value<'static>>> {
        let handles = self.state.handles.borrow();
        handles.get(&key).map(|h| h.value.clone())
    }

    /// [`Scope::restore`] for a walk that only measures: what is live, and
    /// `None` for the rest, with nothing made or thrown.
    pub(crate) fn live_value(&self, key: u64) -> Option<Value<'js>> {
        self.handle(key)?.restore(&self.ctx).ok()
    }

    fn stale(&self) -> rquickjs::Error {
        Exception::throw_reference(
            &self.ctx,
            "stale JS reference (from another host, or already released)",
        )
    }

    fn materialise(&self, r: &JsRef) -> rquickjs::Result<Value<'js>> {
        let Some(pending) = r.take_pending() else {
            return Err(self.stale());
        };
        let made = (|| match &pending {
            Pending::Array(items) => {
                let arr = Array::new(self.ctx.clone())?;
                for (i, item) in items.iter().enumerate() {
                    arr.set(i, self.to_value(item)?)?;
                }
                if let Some(kind) = r.kind()
                    && let Ok(made) = self
                        .ctx
                        .globals()
                        .get::<_, rquickjs::Function<'js>>("__ljos_arrayMade")
                {
                    return made.call::<_, Value<'js>>((arr, kind));
                }
                Ok(arr.into_value())
            }
            Pending::Object(fields) => {
                let o = Object::new(self.ctx.clone())?;
                for (k, v) in fields {
                    o.set(k.as_str(), self.to_value(v)?)?;
                }
                Ok(o.into_value())
            }
            Pending::List => {
                let (obj, prop) = r.as_list().ok_or_else(|| self.stale())?;
                let list = self.state.host()?.held_list(self, obj, prop);
                self.to_value(&list)
            }
            Pending::Date(at) => self.date_at(*at),
        })();
        let v = match made {
            Ok(v) => v,
            Err(e) => {
                r.restore_pending(pending);
                return Err(e);
            }
        };
        let key = self.next_key();
        let at = object_address(&v);
        self.state.handles.borrow_mut().insert(
            key,
            Held {
                value: Persistent::save(&self.ctx, v.clone()),
                object: at,
            },
        );
        if let Some(at) = at {
            let mut known = self.state.by_object.borrow_mut();
            // The object of a held list may have a reference already, which
            // stays the one it is known by.
            if known.get(&at).is_none_or(|(_, w)| w.upgrade().is_none()) {
                known.insert(at, (key, r.downgrade()));
            }
        }
        r.set_live(key, self.state.handle_release.clone());
        Ok(v)
    }

    /// A new Date at `at`.
    fn date_at(&self, at: DateAt) -> rquickjs::Result<Value<'js>> {
        let ms = match at {
            DateAt::Utc(ms) => ms,
            DateAt::Local { .. } => 0.0,
        };
        // SAFETY: the context is entered; the new Date is owned by the
        // Value made of it.
        let date = unsafe {
            Value::from_raw(
                self.ctx.clone(),
                rquickjs::qjs::JS_NewDate(self.ctx.as_raw().as_ptr(), ms),
            )
        };
        if let DateAt::Local {
            year,
            month,
            day,
            ms,
        } = at
            && let Some(o) = date.as_object()
        {
            // Not `new Date(year, …)`, which takes a year before 100 for
            // one of the 1900s.
            let day_of: Function<'js> = o.get("setFullYear")?;
            day_of.call::<_, f64>((This(o.clone()), year, month - 1, day))?;
            let time_of: Function<'js> = o.get("setHours")?;
            time_of.call::<_, f64>((This(o.clone()), 0, 0, 0, ms))?;
        }
        Ok(date)
    }

    fn next_key(&self) -> u64 {
        let key = self.state.next_handle.get();
        self.state.next_handle.set(key + 1);
        key
    }

    /// The reference Rust holds of the object `v` is, if it holds one.
    fn known(&self, v: &Value<'js>) -> Option<JsRef> {
        let at = object_address(v)?;
        let known = self.state.by_object.borrow();
        known.get(&at).and_then(|(_, weak)| weak.upgrade())
    }

    /// Keeps a JS value alive for Rust. An object that is held already
    /// gives the reference it has.
    pub fn keep(&self, v: Value<'js>) -> JsRef {
        if let Some(r) = self.known(&v) {
            return r;
        }
        let at = object_address(&v);
        let key = self.next_key();
        // A proxy answers as what it stands for; it is not that array.
        let array = !v.is_proxy() && v.is_array();
        // SAFETY: the live object `v` holds; its class is all that is read.
        let date = unsafe { rquickjs::qjs::JS_IsDate(v.as_raw()) };
        self.state.handles.borrow_mut().insert(
            key,
            Held {
                value: Persistent::save(&self.ctx, v),
                object: at,
            },
        );
        let r = JsRef::new(key, self.state.handle_release.clone(), array, date);
        if let Some(at) = at {
            self.state
                .by_object
                .borrow_mut()
                .insert(at, (key, r.downgrade()));
        }
        r
    }

    /// What the array behind `r` holds now: its entries as
    /// [`Scope::from_value`] gives them, so an array inside it is a copy.
    pub fn array_items(&self, r: &JsRef) -> rquickjs::Result<Vec<JsValue>> {
        if let Some(items) = r.pending_items() {
            return Ok(items);
        }
        let v = self.restore(r)?;
        let Some((o, len)) = array_like(&v)? else {
            return Ok(Vec::new());
        };
        let mut out = Vec::with_capacity(len);
        for i in 0..len {
            out.push(self.read_value_at(&o.get::<_, Value>(i as u32)?, 1)?);
        }
        Ok(out)
    }

    /// How many entries the array behind `r` has now.
    pub fn array_len(&self, r: &JsRef) -> rquickjs::Result<usize> {
        if let Some(len) = r.with_pending(<[JsValue]>::len) {
            return Ok(len);
        }
        let v = self.restore(r)?;
        Ok(array_like(&v)?.map_or(0, |(_, len)| len))
    }

    /// One entry of the array behind `r`, as [`Scope::array_items`] gives
    /// it; `undefined` past the end.
    pub fn array_entry(&self, r: &JsRef, index: usize) -> rquickjs::Result<JsValue> {
        if let Some(entry) = r.with_pending(|items| items.get(index).cloned()) {
            return Ok(entry.unwrap_or(JsValue::Undefined));
        }
        let v = self.restore(r)?;
        let Some((o, len)) = array_like(&v)? else {
            return Ok(JsValue::Undefined);
        };
        if index >= len {
            return Ok(JsValue::Undefined);
        }
        let item: Value = o.get(index as u32)?;
        self.read_value_at(&item, 1)
    }

    pub fn is_function(&self, r: &JsRef) -> bool {
        self.restore(r).is_ok_and(|v| v.is_function())
    }

    /// JS `===` on two references.
    pub fn same_value(&self, a: &JsRef, b: &JsRef) -> bool {
        if JsRef::ptr_eq(a, b) {
            return true;
        }
        match (self.restore(a), self.restore(b)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
    }

    /// One field of the object behind `r` (`undefined` when missing).
    pub fn get_field(&self, r: &JsRef, key: &str) -> rquickjs::Result<JsValue> {
        let v = self.restore(r)?;
        match v.as_object() {
            Some(o) => {
                let field: Value<'js> = o.get(key)?;
                self.from_value(&field)
            }
            None => Ok(JsValue::Undefined),
        }
    }

    /// The own enumerable field `key` of the object behind `r`: what
    /// [`Scope::entries`] gives for it, without reading the others.
    /// `undefined` when it has none, and for an array and a function.
    pub fn own_field(&self, r: &JsRef, key: &str) -> rquickjs::Result<JsValue> {
        let v = self.restore(r)?;
        let Some(o) = v.as_object().filter(|o| !o.is_array() && !o.is_function()) else {
            return Ok(JsValue::Undefined);
        };
        for k in o.keys::<String>() {
            if k? == key {
                return self.from_value(&o.get(key)?);
            }
        }
        Ok(JsValue::Undefined)
    }

    /// The own enumerable fields of the object behind `r`, in JS order.
    pub fn entries(&self, r: &JsRef) -> rquickjs::Result<Vec<(String, JsValue)>> {
        let v = self.restore(r)?;
        let Some(o) = v.as_object() else {
            return Ok(Vec::new());
        };
        let props = o.props::<String, Value>();
        let mut out = Vec::with_capacity(props.size_hint().0);
        for kv in props {
            let (k, v) = kv?;
            out.push((k, self.from_value(&v)?));
        }
        Ok(out)
    }

    /// A copy of `v` that shares no array or plain object with it, as a
    /// sequence copies what it is given: arrays and objects made by a
    /// literal (or `Object.create(null)`) are copied all the way down.
    /// Anything else (a host object, a function, an instance of a class,
    /// a proxy) is the value itself.
    pub fn copied(&self, v: &JsValue) -> rquickjs::Result<JsValue> {
        self.copied_at(v, &mut Vec::new())
    }

    /// `within` holds the addresses of the arrays and objects being copied
    /// round `v`: one of them met again is a cycle, and from there the copy
    /// shares it rather than copying it again.
    fn copied_at(&self, v: &JsValue, within: &mut Vec<usize>) -> rquickjs::Result<JsValue> {
        // Rust-side entries have no cycles, but a copy this deep would sooner
        // run out of stack than end.
        if within.len() > 64 {
            return Ok(v.clone());
        }
        let each = |items: &[JsValue], within: &mut Vec<usize>| {
            items
                .iter()
                .map(|i| self.copied_at(i, within))
                .collect::<rquickjs::Result<Vec<_>>>()
        };
        Ok(match v {
            JsValue::Array(items) => JsValue::Array(each(items, within)?),
            JsValue::Typed(kind, fields) => JsValue::Typed(*kind, each(fields, within)?),
            JsValue::Handle(r) => {
                if let Some(items) = r.pending_items() {
                    return Ok(JsValue::Array(each(&items, within)?));
                }
                let value = self.restore(r)?;
                if value.is_proxy() {
                    return Ok(v.clone());
                }
                let Some(address) = object_address(&value) else {
                    return Ok(v.clone());
                };
                if within.contains(&address) {
                    return Ok(v.clone());
                }
                if value.is_array() {
                    let items = self.array_items(r)?;
                    within.push(address);
                    let out = each(&items, within);
                    within.pop();
                    return Ok(JsValue::Array(out?));
                }
                let Some(o) = value
                    .as_object()
                    .filter(|_| value.type_of() == Type::Object)
                else {
                    return Ok(v.clone());
                };
                let object_proto: Object<'js> = self
                    .ctx
                    .globals()
                    .get::<_, Object<'js>>("Object")?
                    .get("prototype")?;
                match o.get_prototype() {
                    Some(p) if p != object_proto => return Ok(v.clone()),
                    _ => {}
                }
                within.push(address);
                let fields = self.copied_fields(o, within);
                within.pop();
                JsValue::Handle(JsRef::object(fields?))
            }
            other => other.clone(),
        })
    }

    fn copied_fields(
        &self,
        o: &Object<'js>,
        within: &mut Vec<usize>,
    ) -> rquickjs::Result<Vec<(String, JsValue)>> {
        let mut fields = Vec::new();
        for kv in o.props::<String, Value>() {
            let (k, f) = kv?;
            // A field is read as it would cross on its own: an object in it
            // is a handle, which the copy then follows with `within`.
            let f = self.from_value(&f)?;
            fields.push((k, self.copied_at(&f, within)?));
        }
        Ok(fields)
    }

    /// `Number(value)`: an object is asked its `valueOf`, so a Date is its
    /// time and an object with no number in it is NaN.
    pub fn number(&self, v: &JsValue) -> f64 {
        self.to_value(v)
            .and_then(|v| v.get::<rquickjs::convert::Coerced<f64>>())
            .map_or(f64::NAN, |c| c.0)
    }

    /// `String(value)` for a Date, None for any other value.
    pub fn date_text(&self, r: &JsRef) -> Option<String> {
        if !r.is_date() {
            return None;
        }
        self.text_of(r)
    }

    /// The address a `URL` holds, None for any other value: an object with
    /// an `href` is not one.
    pub fn url_text(&self, r: &JsRef) -> Option<String> {
        if !self.is_a(r, "URL") {
            return None;
        }
        self.text_of(r)
    }

    /// `String(value)` for what a script holds.
    fn text_of(&self, r: &JsRef) -> Option<String> {
        let v = self.restore(r).ok()?;
        v.get::<rquickjs::convert::Coerced<String>>()
            .ok()
            .map(|c| c.0)
    }

    /// The class Qt keeps a Date, a `URL` or a RegExp as, by which it names
    /// one it refuses; None for any other value.
    pub fn qt_class(&self, r: &JsRef) -> Option<&'static str> {
        if r.is_date() {
            return Some("QDateTime");
        }
        [("URL", "QUrl"), ("RegExp", "QRegularExpression")]
            .into_iter()
            .find_map(|(class, qt)| self.is_a(r, class).then_some(qt))
    }

    /// Whether the global `class` made `r`.
    fn is_a(&self, r: &JsRef, class: &str) -> bool {
        let (Ok(v), Ok(class)) = (
            self.restore(r),
            self.ctx.globals().get::<_, Value<'js>>(class),
        ) else {
            return false;
        };
        v.as_object().is_some_and(|o| o.is_instance_of(&class))
    }

    /// `String(value)` for a value from JS, as `console.log` prints it.
    pub fn display(&self, v: &JsValue) -> String {
        let Ok(value) = self.to_value(v) else {
            return String::new();
        };
        value
            .get::<rquickjs::convert::Coerced<String>>()
            .map(|c| c.0)
            .unwrap_or_default()
    }

    /// The wrapper for `obj`, created on first use: the cached
    /// Engine-owned one, or for an object given to scripts
    /// ([`JsHost::give_to_script`]) the one a script still holds.
    pub fn wrapper(&self, obj: u64) -> rquickjs::Result<Object<'js>> {
        if self.state.owned.borrow().contains_key(&obj) {
            return self.owned_wrapper(obj);
        }
        let cached = self
            .state
            .wrappers
            .borrow()
            .get(&obj)
            .map(|k| k.held.clone());
        if let Some(p) = cached {
            return p.restore(&self.ctx);
        }
        // Not kept here: the object that has it keeps it, for as long.
        if let Ok(host) = self.state.host()
            && let Some(own) = host.stands_for(self, obj)
            && let Some(own) = self.restore(&own)?.into_object()
        {
            return Ok(own);
        }
        // Its collection is told too: only once the Engine dropped it
        // ([`JsHost::drop_wrapper`]) and no script held it any more.
        let obj_handle = self.instantiate(obj, Some(self.state.released.clone()), None)?;
        let kept = Kept {
            raw: obj_handle.as_raw(),
            held: Persistent::save(&self.ctx, obj_handle.clone()),
        };
        self.state.wrappers.borrow_mut().insert(obj, kept);
        Ok(obj_handle)
    }

    /// What [`to_value`](Self::to_value) makes of `v`, as a raw value that
    /// holds its own reference. A text or an object that has its wrapper
    /// is made without a `Value`, which would take the context and give
    /// it back.
    fn to_raw(&self, v: &JsValue) -> rquickjs::Result<rquickjs::qjs::JSValue> {
        use rquickjs::qjs;
        let ctx = self.ctx.as_raw().as_ptr();
        match v {
            JsValue::String(s) => {
                // SAFETY: a live context, and the bytes of a `str`.
                unsafe {
                    let raw = qjs::JS_NewStringLen(ctx, s.as_ptr().cast(), s.len() as _);
                    if qjs::JS_IsException(raw) {
                        return Err(rquickjs::Error::Exception);
                    }
                    Ok(raw)
                }
            }
            JsValue::Object(id) if !self.state.owned.borrow().contains_key(id) => {
                let raw = self.state.wrappers.borrow().get(id).map(|k| k.raw);
                match raw {
                    // SAFETY: the map holds a reference to it.
                    Some(raw) => Ok(unsafe { qjs::JS_DupValue(ctx, raw) }),
                    None => Ok(owned_raw(self.wrapper(*id)?.into_value())),
                }
            }
            _ => Ok(owned_raw(self.to_value(v)?)),
        }
    }

    /// A wrapper owned by JS: it is not cached, and when the collector frees
    /// it [`HostObjects::released`] runs (between runs). For objects created
    /// by script, such as `Component.createObject`.
    pub fn new_owned(&self, obj: u64) -> rquickjs::Result<Object<'js>> {
        let q = self.state.released.clone();
        self.instantiate(obj, Some(q), None)
    }

    /// A second wrapper of `obj`, for a script that names it by the type
    /// `ty` ([`HostObjects::named_type`]) where the object's own wrapper
    /// goes by another: `Rows`, declared over a `ListView`, attaches what
    /// `ListView` does and has keys of its own. It reads and writes `obj`
    /// as the first does, is another object to the script, and crosses back
    /// as a [`JsValue::Handle`], so what keeps it keeps the name it has
    /// ([`Scope::wrapped`] says which object it is).
    pub fn named_wrapper(&self, obj: u64, ty: u32) -> rquickjs::Result<JsRef> {
        let wrapper = self.instantiate(obj, None, Some(ty))?;
        Ok(self.keep(wrapper.into_value()))
    }

    /// The object `r` is a wrapper of ([`Scope::named_wrapper`]).
    pub fn wrapped(&self, r: &JsRef) -> Option<u64> {
        let held = self.live_value(r.key()?)?;
        // SAFETY: the class is this runtime's, and `held` is live.
        unsafe { wrapper_id(self.state.wrapper_class, held.as_raw()) }
    }

    /// The object `v` is, by its own wrapper, by one made for the name of
    /// a type, or as a script's object that stands for one
    /// ([`Scope::stood_for`]).
    pub fn object_of(&self, v: &JsValue) -> Option<u64> {
        match v {
            JsValue::Object(o) => Some(*o),
            JsValue::Handle(r) => self.wrapped(r).or_else(|| self.stood_for(r)),
            _ => None,
        }
    }

    /// The object the script's own object `r` stands for
    /// ([`HostObjects::object_stood_for`]).
    pub fn stood_for(&self, r: &JsRef) -> Option<u64> {
        self.state.host().ok()?.object_stood_for(self, r)
    }

    /// Whether a list of objects takes `v`: an object, one of the script's
    /// that stands for one, or `null`. The name of a type, which may hold
    /// the object it attaches, is none of them.
    pub fn is_entry(&self, v: &JsValue) -> bool {
        match v {
            JsValue::Object(_) | JsValue::Null => true,
            JsValue::Handle(r) => self.stood_for(r).is_some(),
            _ => false,
        }
    }

    fn owned_wrapper(&self, obj: u64) -> rquickjs::Result<Object<'js>> {
        let (get, set) = self.owned_face()?;
        // A string: an id need not fit the integers a number is exact for.
        let key = obj.to_string();
        let held: Value<'js> = get.call((key.as_str(),))?;
        if let Some(o) = held.into_object() {
            return Ok(o);
        }
        let o = self.new_owned(obj)?;
        if let Some(n) = self.state.owned.borrow_mut().get_mut(&obj) {
            *n += 1;
        }
        set.call::<_, ()>((key, o.clone()))?;
        Ok(o)
    }

    fn owned_face(&self) -> rquickjs::Result<(Function<'js>, Function<'js>)> {
        let cached = self
            .state
            .owned_face
            .borrow()
            .as_ref()
            .map(|f| (f.get.clone(), f.set.clone()));
        if let Some((get, set)) = cached {
            return Ok((get.restore(&self.ctx)?, set.restore(&self.ctx)?));
        }
        let face: Object<'js> = self.ctx.eval(OWNED_FACE)?;
        let get: Function<'js> = face.get("get")?;
        let set: Function<'js> = face.get("set")?;
        *self.state.owned_face.borrow_mut() = Some(OwnedFace {
            get: Persistent::save(&self.ctx, get.clone()),
            set: Persistent::save(&self.ctx, set.clone()),
        });
        Ok((get, set))
    }

    fn instantiate(
        &self,
        obj: u64,
        release_queue: Option<Rc<RefCell<Vec<u64>>>>,
        named: Option<u32>,
    ) -> rquickjs::Result<Object<'js>> {
        let host = self.state.host()?;
        let Some(ty) = host.type_of(obj).map_err(|e| e.into_js(&self.ctx))? else {
            return Err(Exception::throw_message(
                &self.ctx,
                "object no longer exists",
            ));
        };
        self.instantiate_as(obj, ty, release_queue, named)
    }

    /// The method `method` of `obj`, the same function each time
    /// ([`HostState::methods`]).
    fn method_of(
        &self,
        obj: u64,
        method: u32,
        copied: u32,
        name: &str,
    ) -> rquickjs::Result<Function<'js>> {
        let kept = {
            let methods = self.state.methods.borrow();
            let of = methods.get(&obj).into_iter().flatten();
            let mut found = of.filter(|(m, _)| *m == method);
            found.next().map(|(_, f)| f.clone())
        };
        if let Some(f) = kept {
            return f.restore(&self.ctx);
        }
        let f = make_method(&self.ctx, obj, method, copied, name)?;
        let kept = Persistent::save(&self.ctx, f.clone());
        let mut methods = self.state.methods.borrow_mut();
        methods.entry(obj).or_default().push((method, kept));
        Ok(f)
    }

    /// `obj` with the entries of the type `ty` in place of those of its
    /// own, for code to read bare names on. It is no value for a script to
    /// have: `===` would tell it from the wrapper `obj` is everywhere else,
    /// which is what a function called on it has as its `this`.
    pub fn wrap_as(&self, obj: u64, ty: HostTypeId) -> rquickjs::Result<JsValue> {
        let o = self.instantiate_as(obj, ty, None, None)?;
        Ok(JsValue::Handle(self.keep(o.into_value())))
    }

    fn instantiate_as(
        &self,
        obj: u64,
        ty: HostTypeId,
        release_queue: Option<Rc<RefCell<Vec<u64>>>>,
        named: Option<u32>,
    ) -> rquickjs::Result<Object<'js>> {
        let proto = self
            .state
            .types
            .borrow()
            .get(ty.0 as usize)
            .cloned()
            .flatten();
        let Some(proto) = proto else {
            return Err(Exception::throw_message(
                &self.ctx,
                "unregistered host type",
            ));
        };
        let proto = proto.restore(&self.ctx)?;
        let listing = self
            .state
            .listings
            .borrow()
            .get(ty.0 as usize)
            .cloned()
            .flatten();
        // A list of its own for the few made for a name, so that every
        // other wrapper is no larger for them.
        let listing = match named {
            Some(_) => Some(Rc::new(Listing {
                named,
                ..listing.as_deref().cloned().unwrap_or_default()
            })),
            None => listing,
        };
        let w = HostWrapper {
            id: obj,
            release_queue,
            listing,
        };
        let raw = self.ctx.as_raw().as_ptr();
        // SAFETY: the context is entered and the class is its runtime's.
        let Some(o) = (unsafe { new_wrapper(raw, self.state.wrapper_class, proto.as_raw(), w) })
        else {
            return Err(rquickjs::Error::Exception);
        };
        // SAFETY: a new object, owned by the Value from here.
        let v = unsafe { Value::from_raw(self.ctx.clone(), o) };
        v.into_object()
            .ok_or_else(|| Exception::throw_type(&self.ctx, "not an object"))
    }

    pub fn to_value(&self, v: &JsValue) -> rquickjs::Result<Value<'js>> {
        let ctx = &self.ctx;
        Ok(match v {
            JsValue::Undefined => Value::new_undefined(ctx.clone()),
            JsValue::Null => Value::new_null(ctx.clone()),
            JsValue::Bool(b) => Value::new_bool(ctx.clone(), *b),
            // `new_number` makes -0 the int 0, which has no sign.
            JsValue::Number(n) if *n == 0.0 && n.is_sign_negative() => {
                Value::new_float(ctx.clone(), *n)
            }
            JsValue::Number(n) => Value::new_number(ctx.clone(), *n),
            // SAFETY: a number of no context's, which holds no reference.
            JsValue::Double(n) => unsafe { Value::from_raw(ctx.clone(), raw_double(*n)) },
            JsValue::String(s) => rquickjs::String::from_str(ctx.clone(), s)?.into_value(),
            JsValue::Array(items) => {
                let arr = Array::new(ctx.clone())?;
                for (i, item) in items.iter().enumerate() {
                    arr.set(i, self.to_value(item)?)?;
                }
                arr.into_value()
            }
            JsValue::Object(id) => self.wrapper(*id)?.into_value(),
            JsValue::Handle(r) => self.restore(r)?,
            JsValue::LiveList { obj, prop } => self.live_list(*obj, *prop)?,
            JsValue::Map(fields) => {
                let o = Object::new(ctx.clone())?;
                for (k, v) in fields {
                    o.set(k.as_str(), self.to_value(v)?)?;
                }
                o.into_value()
            }
            JsValue::Color([r, g, b, a]) | JsValue::InvalidColor([r, g, b, a]) => {
                let (make, _) = self.color_face()?;
                let valid = matches!(v, JsValue::Color(_));
                make.call((
                    i32::from(*r),
                    i32::from(*g),
                    i32::from(*b),
                    i32::from(*a),
                    valid,
                ))?
            }
            JsValue::Typed(kind, fields) => {
                if let Some(o) = self.recent_object(kind.index(), fields)? {
                    return Ok(o.into_value());
                }
                let make = self
                    .state
                    .kinds
                    .borrow()
                    .get(kind.index())
                    .map(|k| k.make.clone())
                    .ok_or_else(|| Exception::throw_type(ctx, "unknown kind of value"))?;
                let args = fields
                    .iter()
                    .map(|f| self.to_value(f))
                    .collect::<rquickjs::Result<Vec<_>>>()?;
                let made: Value<'js> = make.restore(ctx)?.call((Rest(args),))?;
                if let Some(o) = made.as_object() {
                    self.keep_typed(kind.index(), o, fields)?;
                }
                made
            }
        })
    }

    /// The fields of `o`, whose prototype is at `proto_at`, when it is a
    /// value of a defined kind.
    fn read_typed(
        &self,
        o: &Object<'js>,
        proto_at: usize,
        depth: u32,
    ) -> rquickjs::Result<Option<JsValue>> {
        let known = {
            let kinds = self.state.kinds.borrow();
            kinds
                .iter()
                .rposition(|k| k.proto_at == proto_at)
                .map(|i| (i, kinds[i].fields.clone()))
        };
        let Some((index, names)) = known else {
            return Ok(None);
        };
        if let Some(fields) = self.recent_fields(index, o)? {
            return Ok(Some(JsValue::Typed(ValueKind(index as u32), fields)));
        }
        let mut fields = Vec::with_capacity(names.len());
        for name in names.iter() {
            let v: Value<'js> = o.get(name.as_str())?;
            // Script can build an object on the prototype by hand; without
            // the fields it is just an object.
            if v.is_undefined() {
                return Ok(None);
            }
            fields.push(self.read_value_at(&v, depth + 1)?);
        }
        self.keep_typed(index, o, &fields)?;
        Ok(Some(JsValue::Typed(ValueKind(index as u32), fields)))
    }

    /// The object of a value of kind `kind` with `fields` that crossed
    /// lately ([`KindFace::recent`]).
    fn recent_object(
        &self,
        kind: usize,
        fields: &[JsValue],
    ) -> rquickjs::Result<Option<Object<'js>>> {
        let kinds = self.state.kinds.borrow();
        let Some(face) = kinds.get(kind) else {
            return Ok(None);
        };
        let mut recent = face.recent.borrow_mut();
        // A number by its bits: `-0` is not `0` to a kind that keeps it.
        // How it is held makes no other value of it.
        let same = |a: &JsValue, b: &JsValue| match (a.as_number(), b.as_number()) {
            (Some(x), Some(y)) => x.to_bits() == y.to_bits(),
            _ => a == b,
        };
        let Some(at) = recent.iter().position(|(_, f)| {
            f.len() == fields.len() && f.iter().zip(fields).all(|(a, b)| same(a, b))
        }) else {
            return Ok(None);
        };
        recent[..=at].rotate_right(1);
        recent[0].0.clone().restore(&self.ctx).map(Some)
    }

    /// The fields of `o`, a value of kind `kind`, when it crossed lately.
    fn recent_fields(
        &self,
        kind: usize,
        o: &Object<'js>,
    ) -> rquickjs::Result<Option<Vec<JsValue>>> {
        let kinds = self.state.kinds.borrow();
        let Some(face) = kinds.get(kind) else {
            return Ok(None);
        };
        let mut recent = face.recent.borrow_mut();
        let mut found = None;
        for (i, (kept, _)) in recent.iter().enumerate() {
            if kept.clone().restore(&self.ctx)? == *o {
                found = Some(i);
                break;
            }
        }
        let Some(at) = found else {
            return Ok(None);
        };
        recent[..=at].rotate_right(1);
        Ok(Some(recent[0].1.clone()))
    }

    /// Keeps `o` as a value of kind `kind` that crossed lately, if it is
    /// frozen.
    fn keep_typed(&self, kind: usize, o: &Object<'js>, fields: &[JsValue]) -> rquickjs::Result<()> {
        let is_frozen = {
            let kinds = self.state.kinds.borrow();
            let Some(face) = kinds.get(kind) else {
                return Ok(());
            };
            face.is_frozen.clone()
        };
        let frozen: bool = is_frozen.restore(&self.ctx)?.call((o.clone(),))?;
        if !frozen {
            return Ok(());
        }
        let kinds = self.state.kinds.borrow();
        let Some(face) = kinds.get(kind) else {
            return Ok(());
        };
        let mut recent = face.recent.borrow_mut();
        if recent.len() == RECENT_VALUES {
            recent.pop();
        }
        recent.insert(0, (Persistent::save(&self.ctx, o.clone()), fields.to_vec()));
        Ok(())
    }

    fn color_face(&self) -> rquickjs::Result<(Function<'js>, Object<'js>)> {
        let cached = self
            .state
            .color
            .borrow()
            .as_ref()
            .map(|f| (f.make.clone(), f.proto.clone()));
        if let Some((make, proto)) = cached {
            return Ok((make.restore(&self.ctx)?, proto.restore(&self.ctx)?));
        }
        let face: Object<'js> = self.ctx.eval(crate::color::FACE)?;
        let make: Function<'js> = face.get("make")?;
        let proto: Object<'js> = face.get("proto")?;
        *self.state.color.borrow_mut() = Some(ColorFace {
            make: Persistent::save(&self.ctx, make.clone()),
            proto: Persistent::save(&self.ctx, proto.clone()),
            proto_at: object_address(proto.as_value()).expect("an object"),
        });
        Ok((make, proto))
    }

    /// `o`, whose prototype is at `proto_at`, when it is a colour object.
    fn read_color(&self, o: &Object<'js>, proto_at: usize) -> rquickjs::Result<Option<JsValue>> {
        if self.state.color.borrow().as_ref().map(|f| f.proto_at) != Some(proto_at) {
            return Ok(None);
        }
        let mut out = [0u16; 4];
        for (slot, key) in out.iter_mut().zip(["r", "g", "b", "a"]) {
            // Script can build an object on the colour prototype by hand;
            // without the channels it is just an object.
            let Some(v) = o.get::<_, Value<'js>>(key)?.as_number() else {
                return Ok(None);
            };
            *slot = color_channel(v);
        }
        let valid = o.get::<_, Value<'js>>("valid")?.as_bool() != Some(false);
        Ok(Some(if valid {
            JsValue::Color(out)
        } else {
            JsValue::InvalidColor(out)
        }))
    }

    /// `o` when its prototype makes it a colour or a value of a defined
    /// kind ([`Scope::snapshot`] reads them its own way). The prototype is
    /// compared by address: an object made by a
    /// literal is told from those without asking JS anything.
    fn read_by_prototype(&self, o: &Object<'js>, depth: u32) -> rquickjs::Result<Option<JsValue>> {
        let Some(proto_at) = o.get_prototype().and_then(|p| object_address(p.as_value())) else {
            return Ok(None);
        };
        if let Some(c) = self.read_color(o, proto_at)? {
            return Ok(Some(c));
        }
        self.read_typed(o, proto_at, depth)
    }

    /// A JS value for Rust. An array is copied, entry by entry.
    pub fn from_value(&self, v: &Value<'js>) -> rquickjs::Result<JsValue> {
        self.read_value_at(v, 0)
    }

    /// [`Scope::from_value`], except that an array is not copied: it
    /// crosses as a [`JsValue::Handle`] whose [`JsRef::is_array`] is true,
    /// so Rust holds the script's own array.
    pub fn from_value_kept(&self, v: &Value<'js>) -> rquickjs::Result<JsValue> {
        if !v.is_proxy() && v.is_array() {
            return Ok(JsValue::Handle(self.keep(v.clone())));
        }
        self.read_value_at(v, 0)
    }

    /// What a script gave the embedder: an argument, a value assigned, a
    /// function's result.
    fn script_value(&self, v: &Value<'js>) -> rquickjs::Result<JsValue> {
        if self.state.arrays_by_reference.get() {
            self.from_value_kept(v)
        } else {
            self.from_value(v)
        }
    }

    /// What a script gave in an argument a method takes by copy
    /// ([`MethodDef::copied`]), as Qt turns a script's value into a
    /// variant: an ordinary object is a [`JsValue::Map`] of its own
    /// enumerable fields and an array a [`JsValue::Array`], each read the
    /// same way, all the way down; a Date is a new Date of the same time,
    /// and a function is `undefined`. Anything else, and what is nested
    /// deeper than a cycle would go, crosses as any argument does.
    pub fn copy_of(&self, v: &Value<'js>) -> rquickjs::Result<JsValue> {
        self.copy_at(v, 0)
    }

    fn copy_at(&self, v: &Value<'js>, depth: u32) -> rquickjs::Result<JsValue> {
        use rquickjs::qjs;
        if !v.is_object() || depth > COPY_DEPTH {
            return self.script_value(v);
        }
        let raw = v.as_raw();
        let ctx = self.ctx.as_raw().as_ptr();
        // The class says what the object is in one look; asking rquickjs
        // for its type asks the engine half a dozen things.
        // SAFETY: `raw` is the live object `v` holds; the class only reads
        // its header.
        match unsafe { qjs::JS_GetClassID(raw) } {
            JS_CLASS_OBJECT => {}
            JS_CLASS_ARRAY => {
                let arr = v.as_array().expect("an array");
                let mut out = Vec::with_capacity(arr.len());
                for item in arr.iter::<Value>() {
                    out.push(self.copy_at(&item?, depth + 1)?);
                }
                return Ok(JsValue::Array(out));
            }
            _ if v.is_proxy() => return self.script_value(v),
            // SAFETY: as above.
            _ if unsafe { qjs::JS_IsFunction(ctx, raw) } => return Ok(JsValue::Undefined),
            // SAFETY: as above.
            _ if unsafe { qjs::JS_IsDate(raw) } => {
                let time = v
                    .get::<rquickjs::convert::Coerced<f64>>()
                    .map_or(f64::NAN, |c| c.0);
                // SAFETY: the context is entered; the new Date is owned by
                // the Value made of it.
                let copy = unsafe { Value::from_raw(self.ctx.clone(), qjs::JS_NewDate(ctx, time)) };
                return Ok(JsValue::Handle(self.keep(copy)));
            }
            _ => return self.script_value(v),
        }
        // A literal's prototype is `Object.prototype`, which no colour or
        // defined kind has: only another prototype needs looking up.
        // SAFETY: the context is entered and `raw` is an ordinary object;
        // both prototypes are freed once compared.
        let plain = unsafe {
            let proto = qjs::JS_GetPrototype(ctx, raw);
            let object = qjs::JS_GetClassProto(ctx, JS_CLASS_OBJECT);
            let same = qjs::JS_VALUE_GET_TAG(proto) == qjs::JS_TAG_OBJECT
                && qjs::JS_VALUE_GET_PTR(proto) == qjs::JS_VALUE_GET_PTR(object);
            qjs::JS_FreeValue(ctx, proto);
            qjs::JS_FreeValue(ctx, object);
            same
        };
        if !plain
            && let Some(read) = self.read_by_prototype(v.as_object().expect("object"), depth)?
        {
            return Ok(read);
        }
        // Its own enumerable string keys, read straight off the engine:
        // each key is made a string once, and each field is one read (a
        // getter runs once), in the order a script sees them.
        let flags = (qjs::JS_GPN_STRING_MASK | qjs::JS_GPN_ENUM_ONLY) as std::ffi::c_int;
        let mut names = OwnNames {
            ctx,
            tab: std::ptr::null_mut(),
            len: 0,
        };
        // SAFETY: the context is entered and `raw` is live; `names` frees
        // what is filled in.
        if unsafe { qjs::JS_GetOwnPropertyNames(ctx, &mut names.tab, &mut names.len, raw, flags) }
            < 0
        {
            return Err(rquickjs::Error::Exception);
        }
        let mut fields = Vec::with_capacity(names.len as usize);
        for i in 0..names.len as usize {
            // SAFETY: `i` is within the table the engine filled in.
            let atom = unsafe { (*names.tab.add(i)).atom };
            let mut n = 0;
            // SAFETY: as above; the C string is freed once copied.
            let key = unsafe {
                let p = qjs::JS_AtomToCStringLen(ctx, &mut n, atom);
                if p.is_null() {
                    return Err(rquickjs::Error::Exception);
                }
                let bytes = std::slice::from_raw_parts(p.cast(), n as usize);
                // A lone surrogate in a key is the one thing that is not
                // UTF-8; the check alone costs less than the lossy read.
                let key = match std::str::from_utf8(bytes) {
                    Ok(key) => key.to_owned(),
                    Err(_) => String::from_utf8_lossy(bytes).into_owned(),
                };
                qjs::JS_FreeCString(ctx, p);
                key
            };
            // SAFETY: as above; the field's value is owned by `f`.
            let f = unsafe {
                let got = qjs::JS_GetProperty(ctx, raw, atom);
                if qjs::JS_IsException(got) {
                    return Err(rquickjs::Error::Exception);
                }
                Value::from_raw(self.ctx.clone(), got)
            };
            fields.push((key, self.copy_at(&f, depth + 1)?));
        }
        Ok(JsValue::Map(fields))
    }

    fn read_value_at(&self, v: &Value<'js>, depth: u32) -> rquickjs::Result<JsValue> {
        // Cyclic arrays would otherwise recurse until the native stack limit.
        if depth > 32 {
            return Err(Exception::throw_type(&self.ctx, "value nested too deeply"));
        }
        // Told by the tag alone, before `type_of` asks an object what it is.
        if let Some(n) = v.as_float() {
            return Ok(JsValue::double(n));
        }
        if let Some(n) = v.as_int() {
            return Ok(JsValue::Number(f64::from(n)));
        }
        if let Some(b) = v.as_bool() {
            return Ok(JsValue::Bool(b));
        }
        // A proxy of an array says it is an array, and reading it entry by
        // entry would run its traps: it crosses as the object it is.
        if v.is_proxy() {
            return Ok(JsValue::Handle(self.keep(v.clone())));
        }
        Ok(match v.type_of() {
            Type::Uninitialized | Type::Undefined => JsValue::Undefined,
            Type::Null => JsValue::Null,
            Type::Bool => JsValue::Bool(v.as_bool().unwrap_or(false)),
            Type::Int => JsValue::Number(v.as_number().unwrap_or(f64::NAN)),
            Type::Float => JsValue::double(v.as_number().unwrap_or(f64::NAN)),
            Type::String => JsValue::String(v.as_string().expect("string").to_string()?),
            Type::Array => {
                let arr = v.as_array().expect("array");
                let mut out = Vec::with_capacity(arr.len());
                for item in arr.iter::<Value>() {
                    out.push(self.read_value_at(&item?, depth + 1)?);
                }
                JsValue::Array(out)
            }
            Type::Object => {
                let o = v.as_object().expect("object");
                // SAFETY: the class is this runtime's.
                let class = self.state.wrapper_class;
                match unsafe { wrapper_id(class, o.as_raw()) } {
                    // SAFETY: as above.
                    Some(_) if unsafe { wrapper_named(class, o.as_raw()) }.is_some() => {
                        JsValue::Handle(self.keep(v.clone()))
                    }
                    Some(id) => JsValue::Object(id),
                    None => match self.live_list_of(v) {
                        // One that Rust holds is that one, not another list
                        // object of the same property.
                        Some(list) => self.known(v).map_or(list, JsValue::Handle),
                        None => match self.read_by_prototype(o, depth)? {
                            Some(read) => read,
                            None => JsValue::Handle(self.keep(v.clone())),
                        },
                    },
                }
            }
            // Identity matters for these (a handler is disconnected by the
            // same function), so they cross by reference.
            Type::Function
            | Type::Constructor
            | Type::Promise
            | Type::Exception
            | Type::Proxy
            | Type::Symbol => JsValue::Handle(self.keep(v.clone())),
            other => {
                return Err(Exception::throw_type(
                    &self.ctx,
                    &format!("{other:?} cannot cross into the engine"),
                ));
            }
        })
    }
}

/// How deep [`Scope::copy_of`] copies: past it, a cycle is the script's
/// own object again.
const COPY_DEPTH: u32 = 32;

/// The own keys `JS_GetOwnPropertyNames` gave, freed with it.
struct OwnNames {
    ctx: *mut rquickjs::qjs::JSContext,
    tab: *mut rquickjs::qjs::JSPropertyEnum,
    len: u32,
}

impl Drop for OwnNames {
    fn drop(&mut self) {
        if !self.tab.is_null() {
            // SAFETY: the table and its atoms came from this context.
            unsafe { rquickjs::qjs::JS_FreePropertyEnum(self.ctx, self.tab, self.len) };
        }
    }
}

/// QuickJS's class of an ordinary object (`JS_CLASS_OBJECT`, which its
/// header keeps first).
pub(crate) const JS_CLASS_OBJECT: rquickjs::qjs::JSClassID = 1;

/// QuickJS's class of an array, next after [`JS_CLASS_OBJECT`].
pub(crate) const JS_CLASS_ARRAY: rquickjs::qjs::JSClassID = 2;

/// The array behind `v`, an array's reference, and its length. A proxy
/// standing for one (a host's kind of array: see [`JsRef::array_of_kind`])
/// is read through its traps, as a script reads it: QuickJS does not say a
/// proxy is an array here.
fn array_like<'js>(v: &Value<'js>) -> rquickjs::Result<Option<(Object<'js>, usize)>> {
    if let Some(arr) = v.as_array() {
        let len = arr.len();
        return Ok(Some((arr.clone().into_object(), len)));
    }
    match v.as_object() {
        Some(o) if v.is_proxy() => {
            let len: Value = o.get("length")?;
            Ok(len.as_number().map(|len| (o.clone(), len as usize)))
        }
        _ => Ok(None),
    }
}

/// The address of the object behind `v`, which is what tells one JS object
/// from another on the Rust side.
/// A colour's channel, 0 to 1 in its object, as the 16 bits it crosses as.
fn color_channel(v: f64) -> u16 {
    (v * 65535.0).round().clamp(0.0, 65535.0) as u16
}

fn object_address(v: &Value<'_>) -> Option<usize> {
    if !v.is_object() {
        return None;
    }
    // SAFETY: the value is tagged as an object, so its payload is the
    // pointer to it; the pointer is only compared, never followed.
    Some(unsafe { rquickjs::qjs::JS_VALUE_GET_PTR(v.as_raw()) } as usize)
}

/// A loaded module and the functions it exports.
#[derive(Debug, Clone)]
pub struct ModuleHandle {
    pub name: String,
    /// Exports in namespace order (QuickJS sorts them by name).
    pub exports: Vec<(String, FnId)>,
}

impl ModuleHandle {
    pub fn function(&self, name: &str) -> Option<FnId> {
        self.exports
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, f)| *f)
    }

    pub fn function_at(&self, index: usize) -> Option<FnId> {
        self.exports.get(index).map(|(_, f)| *f)
    }
}

/// What a [`JsHost::pump_jobs`] did.
#[derive(Debug, Default)]
#[must_use = "a promise job's fault is reported only by the host that reads it"]
pub struct Pumped {
    /// Jobs run, those that failed included.
    pub ran: usize,
    /// The faults of the jobs that failed, in the order they ran.
    pub faults: Vec<JsFault>,
}

/// A snapshot of QuickJS allocator statistics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryStats {
    pub malloc_size: usize,
    pub malloc_count: usize,
    pub memory_used_size: usize,
    pub object_count: usize,
    pub js_func_count: usize,
}

/// The JS host: one Runtime and Context. `!Send` by construction (rquickjs
/// without `parallel`).
pub struct JsHost {
    // Field order is drop order. The state owns Persistents, which must be
    // released while the runtime is still alive (QuickJS asserts that no
    // objects leak at runtime teardown), so it goes first; `Drop` also clears
    // it explicitly.
    state: Rc<HostState>,
    /// The context pointer, for re-entrant runs (see [`JsHost::enter`]).
    /// Valid as long as `ctx` is.
    raw: NonNull<rquickjs::qjs::JSContext>,
    ctx: Context,
    rt: Runtime,
    interrupt: Rc<InterruptState>,
    cfg: JsConfig,
    /// The heap's limit now: the config's, until
    /// [`JsHost::set_memory_limit`] puts another, which a dispatch's
    /// share is then taken from.
    memory_limit: Cell<Option<usize>>,
    last_collect: Cell<usize>,
    /// Full collections run, by [`JsHost::collect_now`] and
    /// [`JsHost::collect_if_idle`].
    collections: Cell<u64>,
    heap: HeapCount,
    pressure: RefCell<Pressure>,
    /// The most the heap held in the run, for an unworded `InternalError`.
    peak: MallocPeak,
    /// The objects and their counts, and what they were after the last
    /// collection ([`JsHost::may_hold_garbage`]).
    objects: ObjectDigest,
    collected: Cell<u64>,
    /// [`JsHost::collections`] when a run last ran out of heap, `None`
    /// before one did ([`JsHost::collected_since_ran_out`]).
    ran_out_at: Cell<Option<u64>>,
    /// What each owner holds, and its quota ([`JsHost::add_heap_owner`]).
    malloc_owners: MallocOwners,
    /// The owners added, the first being [`HeapOwner`] 1.
    owners: RefCell<Vec<OwnerEntry>>,
    /// Loaded bytecode is read in place (QuickJS `ROM_DATA`): module code
    /// points into these buffers, so they must outlive the runtime. Declared
    /// last, so they are freed last.
    bytecode: RefCell<Vec<std::sync::Arc<[u8]>>>,
}

impl std::fmt::Debug for JsHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JsHost")
            .field("cfg", &self.cfg)
            .finish_non_exhaustive()
    }
}

impl Drop for JsHost {
    fn drop(&mut self) {
        // SAFETY: the opaque is the `Weak` JsHost::new put there, or null.
        unsafe {
            let p = rquickjs::qjs::JS_GetContextOpaque(self.raw.as_ptr());
            rquickjs::qjs::JS_SetContextOpaque(self.raw.as_ptr(), std::ptr::null_mut());
            if !p.is_null() {
                drop(Weak::from_raw(p.cast::<HostState>().cast_const()));
            }
        }
        self.state.fns.borrow_mut().clear();
        self.state.types.borrow_mut().clear();
        self.state.listings.borrow_mut().clear();
        self.state.wrappers.borrow_mut().clear();
        self.state.methods.borrow_mut().clear();
        self.state.handles.borrow_mut().clear();
        self.state.by_object.borrow_mut().clear();
        self.state.color.borrow_mut().take();
        self.state.owned_face.borrow_mut().take();
        self.state.namespaces.borrow_mut().clear();
        self.state.kinds.borrow_mut().clear();
        self.state.globals.borrow_mut().clear();
    }
}

struct EnterGuard<'a>(&'a Cell<bool>);
impl Drop for EnterGuard<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

/// How much slower a build without optimisations runs scripts (the
/// interpreter's C too). The soft budget is what an optimised build
/// should keep to; a debug build that warned at it would warn about
/// nothing a user gets.
const UNOPTIMISED: u32 = if cfg!(debug_assertions) { 8 } else { 1 };

/// A run that grows the heap by this much is named among what grew it
/// (`JsHost::heap_pressure`); naming one costs a look at the stack.
const HEAVY_RUN: usize = 512 * 1024;

/// The runs a host names when its heap is full.
const GROWERS: usize = 8;

#[derive(Debug, Default)]
struct Pressure {
    /// Warned past three quarters, and not below five eighths since.
    warned: bool,
    /// What grew the heap most since it was last collected, by name.
    growers: Vec<(String, usize)>,
}

impl Pressure {
    fn grew(&mut self, name: &str, by: usize) {
        if let Some(g) = self.growers.iter_mut().find(|g| g.0 == name) {
            g.1 = g.1.saturating_add(by);
        } else if self.growers.len() < GROWERS {
            self.growers.push((name.to_owned(), by));
        } else if let Some(least) = self.growers.iter_mut().min_by_key(|g| g.1)
            && least.1 < by
        {
            *least = (name.to_owned(), by);
        }
    }

    /// The three that grew the heap most, as `Main.qml:7 (12.0 MiB), ...`.
    fn most(&self) -> String {
        let mut g: Vec<_> = self.growers.iter().collect();
        g.sort_by_key(|a| std::cmp::Reverse(a.1));
        g.iter()
            .take(3)
            .map(|(n, b)| format!("{n} ({:.1} MiB)", *b as f64 / (1024.0 * 1024.0)))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Who what the heap holds is charged to ([`JsHost::add_heap_owner`]): a
/// plugin, say, or the host itself, [`HeapOwner::HOST`], which is everything
/// no owner was set for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeapOwner(u8);

impl HeapOwner {
    pub const HOST: HeapOwner = HeapOwner(0);
}

/// The most owners a host can have, the host's own aside: one byte of
/// QuickJS's block header names them.
const MOST_OWNERS: usize = u8::MAX as usize;

#[derive(Debug)]
struct OwnerEntry {
    name: String,
    /// The quota given it, `None` for the default share
    /// (`JsConfig::owner_heap_share`).
    quota: Option<usize>,
    /// Warned past three quarters of its quota, and not below five
    /// eighths since.
    warned: bool,
}

/// What a heap owner holds and may hold, for [`HeapPressure::owners`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerUse {
    pub owner: HeapOwner,
    pub name: String,
    /// In the units QuickJS checks its limit in (blocks it holds).
    pub held: usize,
    /// `None` when it is held to the heap's limit only.
    pub quota: Option<usize>,
    /// A collection left it past three quarters of its quota, and it has
    /// not been below five eighths of it since.
    pub warned: bool,
}

/// [`JsHost::heap_pressure`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeapPressure {
    /// What the heap holds from the system allocator now.
    pub bytes: usize,
    pub limit: Option<usize>,
    /// What it held right after the collector last ran.
    pub after_last_collection: usize,
    /// Past three quarters of the limit after collecting, warned of.
    pub warned: bool,
    /// The runs that grew the heap by more than half a MiB at a time since
    /// it was last collected, most first, with how much in all: a QML file
    /// and line where one is known, else the run's label.
    pub growers: Vec<(String, usize)>,
    /// The heap owners added, nearest their quota first.
    pub owners: Vec<OwnerUse>,
}

impl JsHost {
    pub fn new(cfg: JsConfig) -> Result<Self, JsFault> {
        let heap = HeapCount::default();
        let rt = Runtime::new_with_alloc(Counted::new(heap.clone()))?;
        if let Some(limit) = cfg.memory_limit {
            rt.set_memory_limit(limit);
        }
        rt.set_gc_threshold(cfg.gc_threshold);

        let interrupt = Rc::new(InterruptState::default());
        {
            let st = interrupt.clone();
            // QuickJS calls this about every 10k opcodes (roughly 266 us), so
            // one clock read per call costs well under 0.5 %.
            rt.set_interrupt_handler(Some(Box::new(move || {
                if !st.asked.replace(false) {
                    st.polls.set(st.polls.get().wrapping_add(1));
                }
                let overdue = st.overdue();
                if overdue {
                    st.fired.set(true);
                }
                overdue
            })));
        }
        rt.set_host_promise_rejection_tracker(Some(Box::new(|_ctx, _promise, reason, handled| {
            if !handled {
                let text = reason
                    .get::<rquickjs::convert::Coerced<String>>()
                    .map(|c| c.0)
                    .unwrap_or_default();
                tracing::warn!(reason = %text, "unhandled promise rejection");
            }
        })));

        let ctx = Context::full(&rt)?;
        let raw = ctx.with(|c| c.as_raw());
        let stack = crate::stack::for_js(cfg.max_stack);
        // SAFETY: the runtime is alive and only this thread uses it. The
        // size is set directly because rquickjs's setter turns anything over
        // 16 MiB (a main thread's stack, say) into no limit at all.
        unsafe {
            let rt = rquickjs::qjs::JS_GetRuntime(raw.as_ptr());
            rquickjs::qjs::JS_UpdateStackTop(rt);
            rquickjs::qjs::JS_SetMaxStackSize(rt, stack as _);
        }
        // SAFETY: the runtime is alive.
        let wrapper_class = unsafe {
            register_wrapper_class(
                rquickjs::qjs::JS_GetRuntime(raw.as_ptr()),
                &answer::EXOTIC,
                answer::own_flags,
                answer::as_this,
            )
        }
        .ok_or(rquickjs::Error::Allocation)?;
        // SAFETY: as above.
        let list_class = unsafe { live_list::register(rquickjs::qjs::JS_GetRuntime(raw.as_ptr())) }
            .ok_or(rquickjs::Error::Allocation)?;
        // SAFETY: as above.
        let (signal_class, handler_class) =
            unsafe { signal_fn::register(rquickjs::qjs::JS_GetRuntime(raw.as_ptr())) }
                .ok_or(rquickjs::Error::Allocation)?;
        // SAFETY: as above.
        let namespace_class =
            unsafe { namespace::register(rquickjs::qjs::JS_GetRuntime(raw.as_ptr())) }
                .ok_or(rquickjs::Error::Allocation)?;
        // One of the atoms QuickJS is made with, so it is never freed.
        // SAFETY: the context is alive.
        let length_atom = unsafe { rquickjs::qjs::JS_NewAtom(raw.as_ptr(), c"length".as_ptr()) };
        let state = Rc::new(HostState {
            fns: RefCell::default(),
            types: RefCell::default(),
            listings: RefCell::default(),
            wrappers: RefCell::default(),
            methods: RefCell::default(),
            host: RefCell::default(),
            released: Rc::default(),
            owned: RefCell::default(),
            owned_face: RefCell::default(),
            mapper: RefCell::default(),
            text: RefCell::default(),
            entered: Cell::new(false),
            let_go: Cell::new(false),
            stopped: Cell::new(false),
            handles: RefCell::default(),
            by_object: RefCell::default(),
            arrays_by_reference: Cell::new(false),
            next_handle: Cell::new(1),
            handle_release: Arc::default(),
            release_spare: RefCell::default(),
            color: RefCell::default(),
            kinds: RefCell::default(),
            panicked: RefCell::default(),
            globals: RefCell::default(),
            wrapper_class,
            list_class,
            list_proto: RefCell::default(),
            length_atom,
            signal_class,
            handler_class,
            connect_installed: Cell::new(false),
            namespace_class,
            namespaces: RefCell::default(),
        });
        // SAFETY: the context is alive; the raw accessors read it back as a
        // `Weak` (raw_state), and `Drop` takes it out before the context goes.
        unsafe {
            rquickjs::qjs::JS_SetContextOpaque(
                raw.as_ptr(),
                Weak::into_raw(Rc::downgrade(&state)).cast_mut().cast(),
            );
        }
        Ok(Self {
            state,
            raw,
            ctx,
            rt,
            interrupt,
            memory_limit: Cell::new(cfg.memory_limit),
            cfg,
            last_collect: Cell::new(0),
            collections: Cell::new(0),
            heap,
            pressure: RefCell::default(),
            // SAFETY: the runtime lives as long as the host.
            peak: unsafe { MallocPeak::of(rquickjs::qjs::JS_GetRuntime(raw.as_ptr())) },
            // SAFETY: as `peak`.
            objects: unsafe { ObjectDigest::of(rquickjs::qjs::JS_GetRuntime(raw.as_ptr())) },
            collected: Cell::new(0),
            ran_out_at: Cell::new(None),
            // SAFETY: as `peak`.
            malloc_owners: unsafe { MallocOwners::of(rquickjs::qjs::JS_GetRuntime(raw.as_ptr())) },
            owners: RefCell::default(),
            bytecode: RefCell::default(),
        })
    }

    pub fn config(&self) -> &JsConfig {
        &self.cfg
    }

    /// Installs the Engine side of the host-object seam.
    pub fn set_host_objects(&self, host: Rc<dyn HostObjects>) {
        self.state
            .arrays_by_reference
            .set(host.arrays_by_reference());
        *self.state.host.borrow_mut() = Some(host);
    }

    /// Installs the hook that maps JS positions to QML positions in
    /// [`JsFault::JsException`].
    pub fn set_source_mapper(&self, mapper: Option<SourceMapper>) {
        *self.state.mapper.borrow_mut() = mapper.map(Rc::new);
    }

    /// Installs the hook that reads a line of a module's source, so an
    /// exception says what the script was doing where it threw: a method
    /// called through null is not a property read through it.
    pub fn set_source_text(&self, text: Option<SourceText>) {
        *self.state.text.borrow_mut() = text.map(Rc::new);
    }

    /// Runs `f` with the interrupt armed for `slice.hard`, and maps every
    /// failure onto a [`JsFault`]. Exceeding `slice.soft` is logged with
    /// `label`.
    ///
    /// Called from inside a run (a host callback that pulls a lazy binding
    /// whose code is JS, or a new object's `Component.onCompleted`), it
    /// re-enters the context that is already locked with a slice of its
    /// own, and the time it took is given back to the runs around it; the
    /// dispatch as a whole is held to a few slices (ARCHITECTURE.md
    /// section 6.1). A failure inside the nested run is classified and its
    /// exception drained, so the outer JS continues, unless it was
    /// interrupted: then the dispatch is too.
    pub fn enter<R>(
        &self,
        label: &str,
        slice: Slice,
        f: impl for<'js> FnOnce(&Scope<'js>) -> rquickjs::Result<R>,
    ) -> Result<R, JsFault> {
        self.enter_naming(label, String::new, slice, f)
    }

    /// [`Host::enter`], with `what` naming the code that ran (a QML file
    /// and line) in the warning over `slice.soft`. `what` is only called
    /// then, so a dispatch within its budget pays nothing for the name.
    pub fn enter_naming<R>(
        &self,
        label: &str,
        what: impl FnOnce() -> String,
        slice: Slice,
        f: impl for<'js> FnOnce(&Scope<'js>) -> rquickjs::Result<R>,
    ) -> Result<R, JsFault> {
        if self.state.entered.get() {
            return self.enter_nested(label, what, slice, f);
        }
        self.state.entered.set(true);
        let guard = EnterGuard(&self.state.entered);
        // After the drain: what it frees was not the run's.
        self.state.drain_handles();
        self.peak.mark();
        let heap_before = self.heap_bytes();
        self.interrupt.fired.set(false);
        self.peak.clear_over_share();
        self.malloc_owners.take_refused();
        self.hold_to_share();
        self.interrupt.stopped_in.take();
        self.state.stopped.set(false);
        let start = self.interrupt.now(Timing::Enter);
        self.interrupt.arm(start, Some(slice));

        let outcome = catch_unwind(AssertUnwindSafe(|| {
            self.ctx.with(|ctx| {
                let scope = Scope {
                    ctx: ctx.clone(),
                    state: self.state.clone(),
                };
                let r = f(&scope);
                if let Some(panic) = self.state.panicked.borrow_mut().take() {
                    std::panic::resume_unwind(panic);
                }
                match r {
                    Ok(v) => Ok(v),
                    Err(e) => {
                        let after = self.interrupt.now(Timing::Leave) - start;
                        Err(self.classify(&scope, e, label, after))
                    }
                }
            })
        }));

        let elapsed = self.interrupt.now(Timing::Leave) - start;
        let native = self.interrupt.native.get();
        self.interrupt.arm(start, None);
        self.peak.set_cap(None);
        self.peak.clear_over_share();
        self.state.stopped.set(false);
        drop(guard);

        let soft = slice.soft * UNOPTIMISED;
        let over = elapsed.saturating_sub(native) > soft;
        let stopped = matches!(outcome, Ok(Err(JsFault::JsInterrupted { .. })));
        let ran_out = matches!(outcome, Ok(Err(JsFault::JsOutOfMemory { .. })));
        let grew = self.heap_bytes().saturating_sub(heap_before);
        let heavy = grew >= HEAVY_RUN;
        let what = if over || stopped || ran_out || heavy {
            what()
        } else {
            String::new()
        };
        if heavy || ran_out {
            let name = if what.is_empty() { label } else { &what };
            self.pressure.borrow_mut().grew(name, grew);
        }
        let outcome = match outcome {
            Ok(Err(JsFault::JsInterrupted { label, after, .. })) => {
                let mut said = if what.is_empty() {
                    String::new()
                } else {
                    format!(" at {what}")
                };
                if let Some(inner) = self.interrupt.stopped_in.take() {
                    said.push_str(&format!(", in {inner}"));
                }
                if !native.is_zero() {
                    said.push_str(&format!(", {native:?} of it native work given back"));
                }
                Ok(Err(JsFault::JsInterrupted {
                    label,
                    after,
                    what: said,
                }))
            }
            Ok(Err(JsFault::JsOutOfMemory { label, .. })) => {
                let mut said = if what.is_empty() {
                    String::new()
                } else {
                    format!(" at {what}")
                };
                if let Some(quota) = self.tell_quota_refused() {
                    said.push_str(&format!(" ({quota})"));
                }
                let most = self.pressure.borrow().most();
                if !most.is_empty() {
                    said.push_str(&format!(
                        "; grew it most since it was last collected: {most}"
                    ));
                }
                Ok(Err(JsFault::JsOutOfMemory { label, what: said }))
            }
            other => other,
        };
        if over {
            if what.is_empty() {
                tracing::warn!(
                    label,
                    ?elapsed,
                    ?soft,
                    "JS dispatch exceeded its soft budget"
                );
            } else {
                tracing::warn!(
                    label,
                    what,
                    ?elapsed,
                    ?soft,
                    "JS dispatch exceeded its soft budget"
                );
            }
        }
        // A run that ran out is not counted as letting go: rows that run
        // out together would each see the other's failed run and collect
        // again. It owes a collection instead, whatever it let go of
        // ([`JsHost::wants_idle_collect`]).
        if !ran_out {
            self.state.let_go.set(true);
        }
        self.flush_released();
        self.mind_heap(ran_out);
        self.tell_queued_jobs();
        match outcome {
            Ok(r) => r,
            Err(payload) => Err(JsFault::Panic {
                label: label.to_owned(),
                message: panic_message(payload.as_ref()),
            }),
        }
    }

    fn enter_nested<R>(
        &self,
        label: &str,
        what: impl FnOnce() -> String,
        slice: Slice,
        f: impl for<'js> FnOnce(&Scope<'js>) -> rquickjs::Result<R>,
    ) -> Result<R, JsFault> {
        // SAFETY: `entered` is only set while this thread holds the runtime
        // lock (inside `Context::with`, or while a promise job runs), and
        // `raw` is the context of this host, alive as long as `self.ctx`.
        // The `Ctx` does not escape `f`, whose lifetime is fresh.
        let ctx = unsafe { Ctx::from_raw(self.raw) };
        // An outer run can last as long as a test function that waits, with
        // the whole event loop nested inside it; values let go of meanwhile
        // would otherwise pile up until it returns and fill the heap. Nothing
        // here holds the handle tables, and what a caller restored from a
        // dropped ref is its own reference, so freeing now is safe.
        self.state.drain_handles();
        let scope = Scope {
            ctx: ctx.clone(),
            state: self.state.clone(),
        };
        let st = &self.interrupt;
        let start = st.now(Timing::Enter);
        let before = st.given.get();
        let capped = st.capped.get();
        if let Some(d) = st.deadline.get() {
            st.outer.borrow_mut().push(d);
        }
        st.deadline.set(Some(start + slice.hard));
        st.settle();
        let within = Within::enter(&st.nested);
        // A nested run judges an unworded `InternalError` against its own peak: the
        // outer one may have filled the heap long before and been
        // collected since.
        let outer_peak = self.peak.mark();
        // And its own refusals: one the outer run met before says nothing
        // of an error thrown in here.
        let outer_refused = self.peak.over_share();
        self.peak.clear_over_share();
        let r = f(&scope);
        drop(within);
        let left = st.now(Timing::Leave);
        let took = left - start;
        st.deadline.set(st.outer.borrow_mut().pop());
        st.give_back(took, before, false);
        if st.in_native.get() > 0 {
            st.give_back_cap(took, capped, left);
        }
        let fault = r.map_err(|e| self.classify(&scope, e, label, took));
        // After the throw is described, which can run its `toString`: the
        // poll asked for is the dispatch script's, not that call's.
        self.poll_soon_if_held();
        self.peak.resume(outer_peak);
        self.peak.resume_over_share(outer_refused);
        let fault = match fault {
            Ok(v) => return Ok(v),
            Err(fault) => fault,
        };
        if matches!(fault, JsFault::JsInterrupted { .. }) {
            self.state.stopped.set(true);
            let mut inner = st.stopped_in.borrow_mut();
            if inner.is_none() {
                let what = what();
                *inner = Some(if what.is_empty() {
                    format!("`{label}`")
                } else {
                    format!("`{label}` at {what}")
                });
            }
        }
        Err(fault)
    }

    fn note_ran_out(&self, fault: &JsFault) {
        if matches!(fault, JsFault::JsOutOfMemory { .. }) {
            self.ran_out_at.set(Some(self.collections.get()));
        }
    }

    fn classify<'js>(
        &self,
        scope: &Scope<'js>,
        err: rquickjs::Error,
        label: &str,
        elapsed: Duration,
    ) -> JsFault {
        let fault = self.classify_only(scope, err, label, elapsed);
        self.note_ran_out(&fault);
        fault
    }

    fn classify_only<'js>(
        &self,
        scope: &Scope<'js>,
        err: rquickjs::Error,
        label: &str,
        elapsed: Duration,
    ) -> JsFault {
        if self.peak.over_share() && !self.interrupt.fired.get() && refused_room(&scope.ctx, &err) {
            return JsFault::JsOutOfMemory {
                label: label.to_owned(),
                what: String::new(),
            };
        }
        let mapper = self.state.mapper.borrow().clone();
        let text = self.state.text.borrow().clone();
        let fired = self.interrupt.fired.get();
        let fault = classify_error(
            &scope.ctx,
            Some(scope),
            err,
            label,
            fired,
            elapsed,
            Sources {
                mapper: mapper.as_deref(),
                text: text.as_deref(),
                peak: Some(&self.peak),
            },
        );
        // Describing a throw can run script (a thrown object's `toString`),
        // and the interrupt can land there: the run was stopped, whatever
        // it threw, and the stop left pending is cleared with it.
        if !fired && self.interrupt.fired.get() {
            let _ = scope.ctx.catch();
            return JsFault::JsInterrupted {
                label: label.to_owned(),
                after: elapsed,
                what: String::new(),
            };
        }
        fault
    }

    /// Calls a function held through a [`JsRef`] under the default slice.
    pub fn call_ref(
        &self,
        f: &JsRef,
        this: &JsValue,
        args: &[JsValue],
    ) -> Result<JsValue, JsFault> {
        self.enter("call_ref", self.cfg.slice, |scope| {
            scope.call_ref(f, this, args)
        })
    }

    /// Evaluates a classic script (the Engine's global prelude).
    pub fn eval_script(&self, name: &str, source: &str) -> Result<JsValue, JsFault> {
        let ahead = crate::ahead::script(name, source);
        self.enter(&format!("eval {name}"), self.cfg.load_slice, |scope| {
            let v: Value = match &ahead {
                Some(script) => script.eval(&scope.ctx)?,
                None => scope.ctx.eval(source)?,
            };
            scope.from_value(&v)
        })
    }

    /// Defines a kind of value that crosses as [`JsValue::Typed`].
    ///
    /// `source` is a JS expression that gives `{ make, proto, fields }`:
    /// `fields` names what a value of the kind holds, `make(...fields)`
    /// gives the object JS sees for those, and `proto` is the prototype of
    /// every such object, by which one coming back is known. The kind
    /// decides everything else: what the object prints as, its methods, and
    /// whether equal values are one object (and so `===`).
    pub fn define_value_kind(&self, source: &str) -> Result<ValueKind, JsFault> {
        self.enter("define_value_kind", self.cfg.load_slice, |scope| {
            let face: Object = scope.ctx.eval(source)?;
            let make: Function = face.get("make")?;
            let proto: Object = face.get("proto")?;
            let fields: Vec<String> = face.get("fields")?;
            let fields: Rc<[String]> = fields.into();
            let object: Object = scope.ctx.globals().get("Object")?;
            let is_frozen: Function = object.get("isFrozen")?;
            let index = scope.state.kinds.borrow().len() as u32;
            let proto_at = object_address(proto.as_value()).expect("an object");
            scope.state.kinds.borrow_mut().push(KindFace {
                make: Persistent::save(&scope.ctx, make),
                proto: Persistent::save(&scope.ctx, proto),
                proto_at,
                fields,
                is_frozen: Persistent::save(&scope.ctx, is_frozen),
                recent: RefCell::default(),
            });
            Ok(ValueKind(index))
        })
    }

    /// Installs `f` as a global function `name`. Arguments and the result
    /// cross as [`JsValue`]s; an error becomes a thrown JS `Error`.
    pub fn set_global_function(&self, name: &str, f: HostFn) -> Result<(), JsFault> {
        self.enter("set_global_function", self.cfg.load_slice, |scope| {
            let func = make_global(scope, f.clone(), name)?;
            scope.ctx.globals().set(name, func)
        })
    }

    /// Gives scripts the function `name`, which says whether a value is an
    /// object of the host's, whatever members it has. One of a type scripts
    /// see as plain data ([`TypeDef::plain`]) is none. It is asked here, as
    /// a host function would have a script's own objects copied to it.
    pub fn set_object_test(&self, name: &str) -> Result<(), JsFault> {
        self.enter("set_object_test", self.cfg.load_slice, |scope| {
            let class = scope.state.wrapper_class;
            let f = Function::new(scope.ctx.clone(), move |v: Value<'_>| {
                // SAFETY: the class is the runtime's.
                unsafe { answer::is_object(class, v.as_raw()) }
            })?;
            scope.ctx.globals().set(name, f)
        })
    }

    /// Gives scripts the function `name`, which makes an object compare as
    /// the one its first property holds: `===`, `switch`, `indexOf` and the
    /// keys of a `Map` take the two for one value, though each prints as
    /// itself. It says whether the object has such a property, and changes
    /// nothing where it has none.
    pub fn set_compared_as_first(&self, name: &str) -> Result<(), JsFault> {
        self.enter("set_compared_as_first", self.cfg.load_slice, |scope| {
            let f = Function::new(scope.ctx.clone(), move |v: Value<'_>| {
                // SAFETY: the value is alive for the call, and the function
                // takes one that is no object.
                unsafe { JS_SetComparedAsFirst(v.as_raw()) }
            })?;
            scope.ctx.globals().set(name, f)
        })
    }

    /// Gives scripts the function `name`, which says which property of a
    /// host object a name is to the script that runs, by the host's number
    /// for it, and nothing of any other value. It is asked here, as a host
    /// function is told the object alone: not whether a view of it was
    /// named, nor who asks ([`TypeDef::shadowed`]).
    pub fn set_property_test(&self, name: &str) -> Result<(), JsFault> {
        self.enter("set_property_test", self.cfg.load_slice, |scope| {
            let f = property_test(&scope.ctx, scope.state.wrapper_class)?;
            scope.ctx.globals().set(name, f)
        })
    }

    /// Calls an exported function under the default slice.
    pub fn call(&self, f: FnId, args: &[JsValue]) -> Result<JsValue, JsFault> {
        let label = self
            .state
            .fns
            .borrow()
            .get(f)
            .map(|e| e.name.clone())
            .ok_or_else(|| JsFault::Internal("stale function handle".into()))?;
        self.enter(&label, self.cfg.slice, |scope| scope.call(f, args))
    }

    /// Compiles and evaluates a module from source.
    pub fn load_module(&self, name: &str, source: &str) -> Result<ModuleHandle, JsFault> {
        self.enter(
            &format!("load_module {name}"),
            self.cfg.load_slice,
            |scope| {
                let m = Module::declare(scope.ctx.clone(), name, source)?;
                register_module(scope, m, name)
            },
        )
    }

    /// Evaluates a module from precompiled bytecode (section 3.2: roughly an
    /// order of magnitude faster than compiling).
    pub fn load_module_bytecode(&self, bytecode: &Bytecode) -> Result<ModuleHandle, JsFault> {
        // Keep the buffer alive for the life of the host; see `bytecode`.
        self.bytecode.borrow_mut().push(bytecode.shared());
        let bytes = bytecode.as_bytes();
        self.enter("load_module_bytecode", self.cfg.load_slice, |scope| {
            // SAFETY: `Bytecode` can only be produced by `Bytecode::compile`
            // or the unsafe `from_trusted`, so the bytes are well-formed
            // output of this QuickJS version, and the buffer outlives the
            // runtime (retained above).
            let m = unsafe { Module::load(scope.ctx.clone(), bytes)? };
            let name: String = m.name()?;
            register_module(scope, m, &name)
        })
    }

    /// Drops our handles to a module's functions. QuickJS cannot unload the
    /// module record itself, so repeated hot reloads must use fresh module
    /// names (ARCHITECTURE.md section 12.1).
    pub fn unload_module(&self, module: &ModuleHandle) {
        let mut fns = self.state.fns.borrow_mut();
        for (_, f) in &module.exports {
            fns.remove(*f);
        }
    }

    /// Registers a host type: one prototype with accessor properties whose
    /// getters and setters call [`HostObjects`].
    pub fn register_type(&self, def: &TypeDef) -> Result<HostTypeId, JsFault> {
        let base = def.base.map(|b| {
            let at = b.0 as usize;
            let proto = self.state.types.borrow().get(at).cloned().flatten();
            let listing = self.state.listings.borrow().get(at).cloned().flatten();
            proto.zip(listing)
        });
        let mut listing = Listing {
            closed: !def.plain,
            engine_owned: def.engine_owned,
            ..Listing::default()
        };
        let proto = self.enter("register_type", self.cfg.load_slice, |scope| {
            let weak = Rc::downgrade(&scope.state);
            let ctx = &scope.ctx;
            // A base's entries are its type's too. They are listed first,
            // as Qt lists what a base has before what a type adds; the
            // accessors are the base's, not made again.
            let base = match base {
                None => None,
                Some(None) => {
                    return Err(rquickjs::Exception::throw_message(ctx, "stale type handle"));
                }
                Some(Some((p, l))) => Some((p.restore(ctx)?, l)),
            };
            let outside_share = def.engine_owned.then(|| self.peak.outside_share());
            let proto = Object::new(scope.ctx.clone())?;
            if !scope.state.connect_installed.get() {
                signal_fn::install_connect(ctx, scope.state.handler_class)?;
                scope.state.connect_installed.set(true);
            }
            let mut own_props: Vec<Option<&PropDef>> = def.props.iter().map(Some).collect();
            let mut own_signals: Vec<Option<&SignalDef>> = def.signals.iter().map(Some).collect();
            let mut own_methods: Vec<Option<&MethodDef>> = def.methods.iter().map(Some).collect();
            fn take<'a, T>(
                list: &mut [Option<&'a T>],
                name: &str,
                of: impl Fn(&T) -> &str,
            ) -> Option<&'a T> {
                list.iter_mut()
                    .find(|e| e.is_some_and(|e| of(e) == name))?
                    .take()
            }
            // As `own` does for a property. A signal or method of a
            // property's name takes its place on the prototype, as a QML
            // method named `state` hides Item's, and in the slots.
            let raw = ctx.as_raw().as_ptr();
            let member = |name: &str, hidden: bool, listing: &mut Listing| {
                // SAFETY: a live context; the prototype's entry keeps the
                // atom.
                let atom = unsafe {
                    let atom =
                        rquickjs::qjs::JS_NewAtomLen(raw, name.as_ptr().cast(), name.len() as _);
                    rquickjs::qjs::JS_FreeAtom(raw, atom);
                    atom
                };
                listing.slots.insert(atom, Slot::Member { hidden });
            };
            // The base's slots are for the entries copied from it: the
            // same atoms, kept by this prototype too.
            let own = |p: &PropDef, listing: &mut Listing| -> rquickjs::Result<()> {
                let atom = install_prop(&proto, p)?;
                let slot = Slot::Prop {
                    prop: p.id,
                    writable: p.writable,
                    part: p.part,
                };
                listing.slots.insert(atom, slot);
                Ok(())
            };
            if let Some((from, names)) = &base {
                listing.slots = names.slots.clone();
                for name in &names.props {
                    match take(&mut own_props, name, |p| p.name.as_str()) {
                        Some(p) => own(p, &mut listing)?,
                        None => copy_entry(ctx, from, &proto, name)?,
                    }
                    listing.props.push(name.clone());
                }
            }
            for p in own_props.into_iter().flatten() {
                own(p, &mut listing)?;
                listing.props.push(p.name.clone());
            }
            if let Some((from, names)) = &base {
                for name in &names.members {
                    // A property of the type hides the base's.
                    if def.props.iter().any(|p| p.name == *name) {
                        continue;
                    }
                    if let Some(sig) = take(&mut own_signals, name, |s| s.name.as_str()) {
                        signal_fn::install(&proto, sig)?;
                        member(name, false, &mut listing);
                    } else if let Some(m) = take(&mut own_methods, name, |m| m.name.as_str()) {
                        install_method(&proto, weak.clone(), m)?;
                        member(name, m.hidden, &mut listing);
                    } else {
                        copy_entry(ctx, from, &proto, name)?;
                    }
                    listing.members.push(name.clone());
                }
            }
            for sig in own_signals.into_iter().flatten() {
                signal_fn::install(&proto, sig)?;
                member(&sig.name, false, &mut listing);
                listing.members.push(sig.name.clone());
            }
            for m in own_methods.into_iter().flatten() {
                install_method(&proto, weak.clone(), m)?;
                member(&m.name, m.hidden, &mut listing);
                listing.members.push(m.name.clone());
            }
            for name in &def.shadowed {
                if !listing.names(name) {
                    continue;
                }
                // SAFETY: a live context; the prototype has an entry by the
                // name, which keeps the atom.
                unsafe {
                    let atom =
                        rquickjs::qjs::JS_NewAtomLen(raw, name.as_ptr().cast(), name.len() as _);
                    listing.shadowed.push((atom, name.as_str().into()));
                    rquickjs::qjs::JS_FreeAtom(raw, atom);
                }
            }
            if !def.plain && !def.name.is_empty() {
                install_to_string(ctx, &proto, def.name.clone())?;
            }
            if !def.plain {
                // Every object has a `toString` of its own, though its
                // type is named later or declares another. Its atom is one
                // QuickJS is made with.
                member(TO_STRING, true, &mut listing);
                // A member declared by the name is what a script calls.
                if !listing.names(TO_JSON) {
                    install_to_json(ctx, &proto)?;
                }
            }
            listing.put_in_order(raw);
            let proto = Persistent::save(ctx, proto);
            if let Some(outside) = outside_share {
                outside.keep();
            }
            Ok(proto)
        })?;
        let listing = Some(Rc::new(listing));
        let mut listings = self.state.listings.borrow_mut();
        let mut types = self.state.types.borrow_mut();
        let slot = match types.iter().position(Option::is_none) {
            Some(free) => {
                types[free] = Some(proto);
                listings[free] = listing;
                free
            }
            None => {
                types.push(Some(proto));
                listings.resize(types.len() - 1, None);
                listings.push(listing);
                types.len() - 1
            }
        };
        Ok(HostTypeId(
            u32::try_from(slot).expect("type count fits u32"),
        ))
    }

    /// Gives the type `id`, registered with no name, the name an object of
    /// it prints with.
    pub fn name_type(&self, id: HostTypeId, name: &str) -> Result<(), JsFault> {
        let proto = self
            .state
            .types
            .borrow()
            .get(id.0 as usize)
            .cloned()
            .flatten();
        let Some(proto) = proto else {
            return Ok(());
        };
        let engine_owned = self
            .state
            .listings
            .borrow()
            .get(id.0 as usize)
            .and_then(|l| l.as_ref())
            .is_some_and(|l| l.engine_owned);
        let name = name.to_owned();
        self.enter("name_type", self.cfg.load_slice, |scope| {
            let proto = proto.restore(&scope.ctx)?;
            let outside_share = engine_owned.then(|| self.peak.outside_share());
            install_to_string(&scope.ctx, &proto, name)?;
            if let Some(outside) = outside_share {
                outside.keep();
            }
            Ok(())
        })
    }

    /// Lets go of the prototype of `id`, for a type no object will have
    /// again (one a hot reload replaced). Wrappers made with it keep it;
    /// the id may be given to a type registered later.
    pub fn unregister_type(&self, id: HostTypeId) {
        if let Some(slot) = self.state.types.borrow_mut().get_mut(id.0 as usize) {
            *slot = None;
            self.state.let_go.set(true);
        }
        if let Some(slot) = self.state.listings.borrow_mut().get_mut(id.0 as usize) {
            *slot = None;
        }
    }

    /// Forgets the cached wrapper of `obj`. JS that still holds it keeps a
    /// dangling wrapper whose accessors fail with "object no longer exists";
    /// the next `wrapper(obj)` makes a fresh one. Call it when the Engine
    /// destroys the object. [`HostObjects::released`] says when the last
    /// script let go of it.
    pub fn drop_wrapper(&self, obj: u64) -> bool {
        self.state.owned.borrow_mut().remove(&obj);
        let dropped = self.state.wrappers.borrow_mut().remove(&obj).is_some();
        let methods = self.state.methods.borrow_mut().remove(&obj).is_some();
        if dropped || methods {
            self.state.let_go.set(true);
        }
        dropped
    }

    /// Gives `obj` to the scripts: from now on its wrapper lives only as
    /// long as a script holds it, the object is still one object to them
    /// while one does, and [`HostObjects::released_many`] says when none
    /// does any more. False, and nothing changes, when `obj` has crossed
    /// already: the wrapper it got then is the Engine's and never goes.
    pub fn give_to_script(&self, obj: u64) -> bool {
        if self.state.wrappers.borrow().contains_key(&obj) {
            return false;
        }
        self.state.owned.borrow_mut().entry(obj).or_insert(0);
        true
    }

    /// Whether a wrapper of the script-owned `obj` is alive: a script
    /// holds it, or the collector has not looked since the last one let
    /// go.
    pub fn script_holds(&self, obj: u64) -> bool {
        self.state.owned.borrow().get(&obj).is_some_and(|n| *n > 0)
    }

    /// Whether a script may hold `obj`: it has a wrapper, cached or
    /// script-owned.
    pub fn has_wrapper(&self, obj: u64) -> bool {
        self.state.wrappers.borrow().contains_key(&obj)
            || self.state.owned.borrow().contains_key(&obj)
    }

    pub fn wrapper_count(&self) -> usize {
        self.state.wrappers.borrow().len()
    }

    /// How many times a script on this thread has called a property's
    /// accessor function rather than had its wrapper answer
    /// (host/answer.rs): a read through the prototype itself, or through
    /// an object made over a wrapper.
    pub fn accessor_calls() -> u64 {
        ACCESSOR_CALLS.get()
    }

    /// Delivers finaliser notifications for JS-owned wrappers. Already called
    /// at the end of every run; exposed for the idle lane.
    pub fn flush_released(&self) {
        if !self.state.entered.get() {
            self.state.drain_handles();
        }
        let ids = std::mem::take(&mut *self.state.released.borrow_mut());
        if ids.is_empty() {
            return;
        }
        // A wrapper of a script-owned object may have been made again
        // before the death of the one before it was reported.
        let gone: Vec<u64> = {
            let mut owned = self.state.owned.borrow_mut();
            ids.into_iter()
                .filter(|id| match owned.get_mut(id) {
                    Some(n) => {
                        *n = n.saturating_sub(1);
                        *n == 0
                    }
                    None => true,
                })
                .collect()
        };
        let host = self.state.host.borrow().clone();
        if let Some(host) = host
            && !gone.is_empty()
        {
            host.released_many(&gone);
        }
    }

    /// Runs promise jobs until the queue is empty or `until` passes, each
    /// held to the configured slice ([`JsConfig::slice`]); see
    /// [`JsHost::pump_jobs_for`].
    pub fn pump_jobs(&self, until: Instant) -> Pumped {
        self.pump(Some(until), self.cfg.slice)
    }

    /// Runs promise jobs for about one `slice.hard`, on the host's own
    /// clock ([`JsHost::set_clock`]). Each job (a `then` callback, the rest
    /// of an `async` function after an `await`) is a dispatch of its own,
    /// held to `slice` as [`JsHost::enter`] holds one: jobs queued together
    /// do not share one deadline, so a job is never interrupted for the
    /// time the ones before it took. Once the pump's time has passed no
    /// further job starts; what is left stays queued, and the host is told
    /// ([`HostObjects::jobs_queued`]) to pump again on its next turn, so
    /// the jobs never hold the thread for long and nothing polls for them.
    ///
    /// A job that fails (interrupted, out of memory, a throw no promise
    /// caught) does not stop the others; its fault is handed back,
    /// labelled `promise job`, for the host to report as it would a
    /// dispatch's. An interrupted job still settles the promise it was to
    /// settle, that of its `async` function or the one its `then` gave:
    /// it rejects with a fresh `InternalError: interrupted`, so what awaits
    /// it goes on (see `vendor/QUICKJS.md`). A native function that
    /// panicked in a job stops the pump, and the panic comes back as
    /// [`JsFault::Panic`], as it does from [`JsHost::enter`]: kept, it
    /// would surface in whatever dispatch came next. The promise that job
    /// was to settle rejects too, with `InternalError: panicked`.
    pub fn pump_jobs_for(&self, slice: Slice) -> Pumped {
        self.pump(None, slice)
    }

    /// `until` of `None` is one `slice.hard` from now.
    fn pump(&self, until: Option<Instant>, slice: Slice) -> Pumped {
        if self.state.entered.replace(true) {
            return Pumped::default();
        }
        let guard = EnterGuard(&self.state.entered);
        self.interrupt.fired.set(false);
        self.state.stopped.set(false);
        let now = self.interrupt.now(Timing::Enter);
        let until = until.unwrap_or(now + slice.hard);
        let mut pumped = Pumped::default();
        self.peak.mark();
        let heap_before = self.heap_bytes();
        let mut ran_out = false;
        let mut most = 0;
        while self.interrupt.now(Timing::Poll) < until {
            // Each job judges an unworded `InternalError` by its own peak, as a nested
            // run does; the pump's is the most of them.
            most = most.max(self.peak.mark());
            // Each job is a dispatch of its own, held to its share as
            // `enter` holds one, so one job that keeps allocating is
            // stopped there. A loop that awaits between allocations is a
            // job per turn, each well under its share: a share does not
            // stop it filling the heap over many, and `script_holders`
            // is what says who holds it then.
            self.peak.clear_over_share();
            self.malloc_owners.take_refused();
            self.hold_to_share();
            self.interrupt.fired.set(false);
            // A nested run interrupted in the job before ended that job,
            // not this one, which has a slice of its own.
            self.state.stopped.set(false);
            self.interrupt.stopped_in.take();
            let job_start = self.interrupt.now(Timing::Enter);
            self.interrupt.arm(job_start, Some(slice));
            match self.rt.execute_pending_job() {
                Ok(true) => pumped.ran += 1,
                Ok(false) => break,
                Err(_) if self.state.panicked.borrow().is_some() => {
                    pumped.ran += 1;
                    break;
                }
                Err(e) => {
                    pumped.ran += 1;
                    let after = self.interrupt.now(Timing::Leave) - job_start;
                    let mapper = self.state.mapper.borrow().clone();
                    let text = self.state.text.borrow().clone();
                    let refused = self.peak.over_share();
                    let quota = self.tell_quota_refused();
                    let fault = e.0.with(|ctx| {
                        if refused
                            && !self.interrupt.fired.get()
                            && refused_room(&ctx, &rquickjs::Error::Exception)
                        {
                            return JsFault::JsOutOfMemory {
                                label: "promise job".to_owned(),
                                what: quota.map(|q| format!(" ({q})")).unwrap_or_default(),
                            };
                        }
                        classify_error(
                            &ctx,
                            None,
                            rquickjs::Error::Exception,
                            "promise job",
                            self.interrupt.fired.get(),
                            after,
                            Sources {
                                mapper: mapper.as_deref(),
                                text: text.as_deref(),
                                peak: Some(&self.peak),
                            },
                        )
                    });
                    self.note_ran_out(&fault);
                    ran_out |= matches!(fault, JsFault::JsOutOfMemory { .. });
                    pumped.faults.push(fault);
                }
            }
        }
        self.peak.resume(most);
        // The heap is minded after jobs as after a run: what they grew is
        // named, and the pressure policy applies with no run after them.
        let grew = self.heap_bytes().saturating_sub(heap_before);
        if grew >= HEAVY_RUN || ran_out {
            self.pressure.borrow_mut().grew("promise job", grew);
        }
        self.interrupt.arm(now, None);
        self.peak.set_cap(None);
        self.peak.clear_over_share();
        self.state.stopped.set(false);
        drop(guard);
        if let Some(panic) = self.state.panicked.borrow_mut().take() {
            pumped.faults.push(JsFault::Panic {
                label: "promise job".to_owned(),
                message: panic_message(panic.as_ref()),
            });
        }
        // As after a run: jobs that ran with room may have dropped cycles,
        // which free nothing a size or peak can see.
        if pumped.ran > 0 && !ran_out {
            self.state.let_go.set(true);
        }
        self.flush_released();
        self.mind_heap(ran_out);
        self.tell_queued_jobs();
        pumped
    }

    /// Tells the host ([`HostObjects::jobs_queued`]) when jobs are queued
    /// and no run is under way to leave them to.
    fn tell_queued_jobs(&self) {
        if !self.has_pending_jobs() {
            return;
        }
        let host = self.state.host.borrow().clone();
        if let Some(host) = host {
            host.jobs_queued();
        }
    }

    /// Runs native work a script asked for (compiling a component, making
    /// objects): its time is not the script's, and is given back to every
    /// run of the dispatch. JavaScript it runs itself (a new object's
    /// bindings and `Component.onCompleted`) is a nested run, with a slice
    /// of its own, and is not held to the dispatch's limit on its
    /// JavaScript as a whole either: it is the making's, and the dispatch's
    /// ceiling on its time with native work holds it.
    /// What it gives back is the time it used: what it lost off the
    /// processor is excused from every limit at the next poll, and a limit
    /// is not moved twice for it. Outside a dispatch it only runs `f`.
    pub fn native<R>(&self, f: impl FnOnce() -> R) -> R {
        if !self.state.entered.get() {
            return f();
        }
        let st = &self.interrupt;
        let start = st.now(Timing::NativeBegin);
        let thread = st.thread_now();
        let before = st.given.get();
        let capped = st.capped.get();
        let r = {
            let _in = Within::enter(&st.in_native);
            f()
        };
        let ended = st.now(Timing::NativeEnd);
        let mut took = ended - start;
        if let (Some(thread), Some(thread_now)) = (thread, st.thread_now()) {
            took = took.min(thread_now - thread);
        }
        st.give_back(took, before, true);
        st.give_back_cap(took, capped, ended);
        self.poll_soon_if_held();
        r
    }

    /// Control comes back to the dispatch's script with `cap` or `ceiling`
    /// held for a nested run: its next jump or call polls, and the
    /// interrupt stops it there if the limit has not been given back since.
    fn poll_soon_if_held(&self) {
        let st = &self.interrupt;
        if st.held.get().is_some() && st.outermost() {
            st.asked.set(true);
            // SAFETY: `raw` is this host's context, alive as long as
            // `self.ctx`; the call only sets a counter on it.
            unsafe { JS_PollInterruptSoon(self.raw.as_ptr()) };
        }
    }

    /// Sets the clock the limits on a run read; `None` is the system's
    /// clocks. It is also read for the thread's time ([`Timing::Thread`]).
    pub fn set_clock(&self, clock: Option<JsClock>) {
        *self.interrupt.clock.borrow_mut() = clock;
    }

    /// Whether a run nested in the current dispatch was interrupted, which
    /// ends the dispatch: what that run did not give is not its own failure.
    pub fn interrupted(&self) -> bool {
        self.state.stopped.get()
    }

    pub fn has_pending_jobs(&self) -> bool {
        !self.state.entered.get() && self.rt.is_job_pending()
    }

    /// Runs the cycle collector if the heap grew enough since the last
    /// collection. Meant for the Idle lane; returns whether it ran.
    pub fn collect_if_idle(&self) -> bool {
        if !self.wants_idle_collect() {
            return false;
        }
        self.collect();
        true
    }

    /// Whether [`JsHost::collect_if_idle`] would collect now: outside a
    /// run, the heap grew by the configured growth since the collector
    /// last ran, or a run ran out of heap since. Walks nothing, so a host
    /// may ask it each time it is about to rest, and wake later to collect
    /// only when it is true. Runs that run out together are collected for
    /// once, when the host rests, whatever they let go of.
    pub fn wants_idle_collect(&self) -> bool {
        !self.state.entered.get()
            && (self.heap_bytes()
                >= self
                    .last_collect
                    .get()
                    .saturating_add(self.cfg.idle_collect_min_growth)
                || self.ran_out_at.get() == Some(self.collections.get()))
    }

    /// Whether a run ran out of heap and a collection came after the last
    /// one that did. False before any ran out. A fault that the heap ran
    /// out needs no other collection when this is true, and nothing was let
    /// go of since ([`JsHost::may_hold_garbage`]).
    pub fn collected_since_ran_out(&self) -> bool {
        self.ran_out_at
            .get()
            .is_some_and(|at| self.collections.get() > at)
    }

    /// Whether collecting is likely to free anything: the heap grew by the
    /// configured growth since the collector last ran, or a script value
    /// was let go of since and some object's count changed. A run that
    /// drops the last reference to a cycle frees nothing, so neither the
    /// heap nor its peak tells; a count usually does. So when a run (one
    /// that ran out too) or the host may have let go of something, this
    /// compares a digest of every object and its count with the one the
    /// last collection left. A binding that only reads leaves every count
    /// as it found it. A false answer is a guess, not a proof: a script
    /// that rewires references can leave every count as it was and a cycle
    /// unreachable (`heap.rs`'s `ObjectDigest`). So it only decides
    /// collections whose skipping costs nothing but time: the one right
    /// after a run that ran out, ahead of the one owed for it
    /// ([`JsHost::wants_idle_collect`], `ljos_engine`'s
    /// `Engine::collect_for_full_heap`). Walks the object list when
    /// something may have let go since it last did, not what the objects
    /// hold.
    pub fn may_hold_garbage(&self) -> bool {
        if self.heap_bytes()
            >= self
                .last_collect
                .get()
                .saturating_add(self.cfg.idle_collect_min_growth)
        {
            return true;
        }
        if !self.state.let_go.get() {
            return false;
        }
        if self.objects.get() != self.collected.get() {
            return true;
        }
        self.state.let_go.set(false);
        false
    }

    /// What the runtime holds from the system allocator: blocks QuickJS
    /// carves small allocations from, and large ones whole. Unlike
    /// [`JsHost::memory_stats`] this walks nothing and may be asked inside
    /// a run.
    pub fn heap_bytes(&self) -> usize {
        self.heap.bytes()
    }

    /// The script work done so far: one per 10k jumps and calls the
    /// interpreter ran. The same scripts do the same work on every run,
    /// whatever the machine or its load, so a difference of two readings
    /// measures what ran between them without a clock.
    pub fn work(&self) -> u64 {
        self.interrupt.polls.get()
    }

    /// The most the runtime may hold, if it is capped.
    pub fn memory_limit(&self) -> Option<usize> {
        self.memory_limit.get()
    }

    /// Puts a new limit on the heap, `None` for none, as
    /// [`JsConfig::memory_limit`] puts the first. What the heap holds
    /// already stays. Not available inside a run.
    pub fn set_memory_limit(&self, limit: Option<usize>) -> bool {
        if self.state.entered.get() {
            return false;
        }
        // QuickJS takes 0 for no limit.
        self.rt.set_memory_limit(limit.unwrap_or(0));
        self.memory_limit.set(limit);
        for i in 0..self.owners.borrow().len() {
            self.apply_quota(HeapOwner(i as u8 + 1));
        }
        true
    }

    /// The most the heap may hold before the dispatch beginning now is
    /// stopped: what it holds plus its share of the room left, all in the
    /// limit's units. Called straight after [`MallocPeak::mark`], when the
    /// most held since the mark is what is held now, read without a walk.
    /// An engine's registration of its own type raises it by what that
    /// kept ([`MallocPeak::outside_share`]).
    fn heap_cap(&self) -> Option<usize> {
        let limit = self.memory_limit.get().filter(|l| *l > 0)?;
        let share = self.cfg.dispatch_heap_share?.clamp(0.0, 1.0);
        let held = self.peak.get();
        let room = limit.saturating_sub(held);
        Some(held + (room as f64 * f64::from(share)) as usize)
    }

    /// Holds what begins now, a dispatch or a promise job, to its share of
    /// the heap, with a collection ahead of a refusal.
    fn hold_to_share(&self) {
        let cap = self.heap_cap();
        self.peak.set_cap(cap);
        if let (Some(cap), Some(limit)) = (cap, self.memory_limit.get()) {
            self.peak.collect_before(cap, limit);
        }
    }

    /// Unconditional collection (memory pressure). Not available inside a run.
    pub fn collect_now(&self) -> bool {
        if self.state.entered.get() {
            return false;
        }
        self.collect();
        true
    }

    /// Every collection, whoever asked for it, warns once while the heap
    /// stays past three quarters of its limit after collecting, naming the
    /// runs that grew it most, and again once it went below five eighths
    /// and came back: only a collection tells live from garbage.
    fn collect(&self) {
        // What grew the heap is cleared with it.
        let most = self.pressure.borrow().most();
        self.state.let_go.set(false);
        let before = self.peak.held();
        self.rt.run_gc();
        self.peak.collected(before);
        self.collected.set(self.objects.get());
        self.last_collect.set(self.heap_bytes());
        self.collections.set(self.collections.get() + 1);
        self.flush_released();
        let mut p = self.pressure.borrow_mut();
        p.growers.clear();
        drop(p);
        self.mind_owners();
        let mut p = self.pressure.borrow_mut();
        let Some(limit) = self.memory_limit.get().filter(|l| *l > 0) else {
            return;
        };
        let size = self.heap_bytes();
        if size >= limit / 4 * 3 {
            if !p.warned {
                p.warned = true;
                let nearest = self
                    .heap_owners()
                    .first()
                    .map(|o| match o.quota {
                        Some(q) => format!("{} ({} of {})", o.name, mib(o.held), mib(q)),
                        None => format!("{} ({})", o.name, mib(o.held)),
                    })
                    .unwrap_or_default();
                if nearest.is_empty() {
                    tracing::warn!(
                        heap = size,
                        limit,
                        grew_most = most,
                        "the JS heap is past three quarters of its limit after collecting"
                    );
                } else {
                    tracing::warn!(
                        heap = size,
                        limit,
                        grew_most = most,
                        nearest_quota = nearest,
                        "the JS heap is past three quarters of its limit after collecting"
                    );
                }
            }
        } else if size < limit / 8 * 5 {
            p.warned = false;
        }
    }

    /// After a collection, as for the heap: warns once of each owner past
    /// three quarters of its quota, and again once it went below five
    /// eighths and came back. Only a collection tells what it keeps.
    fn mind_owners(&self) {
        let n = self.owners.borrow().len();
        for i in 0..n {
            let owner = HeapOwner(i as u8 + 1);
            let Some(quota) = self.heap_quota_of(owner) else {
                continue;
            };
            let held = self.heap_held_by(owner);
            let mut owners = self.owners.borrow_mut();
            let o = &mut owners[i];
            if held >= quota / 4 * 3 {
                if !o.warned {
                    o.warned = true;
                    tracing::warn!(
                        owner = o.name,
                        held,
                        quota,
                        "a JS heap owner is past three quarters of its quota after collecting"
                    );
                }
            } else if held < quota / 8 * 5 {
                o.warned = false;
            }
        }
    }

    /// After a run: collects when the heap is past three quarters of its
    /// limit and grew a quarter of the room left since it was last
    /// collected, or at once when the run found no room and collecting
    /// looks like it frees something ([`JsHost::may_hold_garbage`]), so the
    /// next run has what garbage held: runs that run out of a heap full of
    /// what lives do not each collect it again. Skipping it only puts the
    /// collection off: one is owed until it runs
    /// ([`JsHost::wants_idle_collect`]). QuickJS collects only when an
    /// object is made past its threshold, and a run of strings and arrays
    /// goes past the limit without one. The collection warns
    /// ([`JsHost::collect`]); a run that does not collect only notes that
    /// the heap went below five eighths, so the next time it is past three
    /// quarters is warned of again.
    fn mind_heap(&self, ran_out: bool) {
        let Some(limit) = self.memory_limit.get().filter(|l| *l > 0) else {
            return;
        };
        let high = limit / 4 * 3;
        let last = self.last_collect.get();
        let step = (limit.saturating_sub(last) / 4).max(self.cfg.idle_collect_min_growth);
        let size = self.heap_bytes();
        let due = (ran_out && self.may_hold_garbage())
            || (size >= high && size >= last.saturating_add(step));
        if due {
            self.collect();
        } else if size < limit / 8 * 5 {
            self.pressure.borrow_mut().warned = false;
        }
    }

    /// How full the heap is and what grew it, for a host's inspector.
    /// Walks nothing, so it may be asked at any time.
    pub fn heap_pressure(&self) -> HeapPressure {
        let p = self.pressure.borrow();
        let mut growers = p.growers.clone();
        growers.sort_by_key(|a| std::cmp::Reverse(a.1));
        HeapPressure {
            bytes: self.heap_bytes(),
            limit: self.memory_limit.get().filter(|l| *l > 0),
            after_last_collection: self.last_collect.get(),
            warned: p.warned,
            growers,
            owners: self.heap_owners(),
        }
    }

    /// Adds who what is made can be charged to, named `name` in what the
    /// host tells of the heap, and held to `quota` in the units of the
    /// heap's limit; `None` gives it `JsConfig::owner_heap_share` of the
    /// limit, now and whenever the limit changes. A run that is set to it
    /// ([`JsHost::set_heap_owner`]) and would take it past its quota is
    /// refused room as at the limit, and fails as running out
    /// ([`JsFault::JsOutOfMemory`]), naming it: that run alone, as the
    /// others charge someone else. `None` once there are 255.
    pub fn add_heap_owner(&self, name: &str, quota: Option<usize>) -> Option<HeapOwner> {
        let mut owners = self.owners.borrow_mut();
        if owners.len() >= MOST_OWNERS {
            return None;
        }
        owners.push(OwnerEntry {
            name: name.to_owned(),
            quota,
            warned: false,
        });
        let owner = HeapOwner(owners.len() as u8);
        drop(owners);
        self.apply_quota(owner);
        Some(owner)
    }

    /// Gives `owner` another quota, as [`JsHost::add_heap_owner`] takes
    /// it. What it holds already stays.
    pub fn set_heap_owner_quota(&self, owner: HeapOwner, quota: Option<usize>) {
        let Some(i) = usize::from(owner.0).checked_sub(1) else {
            return;
        };
        if let Some(o) = self.owners.borrow_mut().get_mut(i) {
            o.quota = quota;
        }
        self.apply_quota(owner);
    }

    /// Charges what is made from now on to `owner`, held to its quota,
    /// until another is set; gives the one before, for the caller to set
    /// back. It may be set inside a run, and what a promise job makes is
    /// charged to the owner set when it was queued, so the rest of an
    /// `async` function stays its owner's. What is freed is credited back
    /// to whoever it was charged to, whoever frees it.
    pub fn set_heap_owner(&self, owner: HeapOwner) -> HeapOwner {
        debug_assert!(usize::from(owner.0) <= self.owners.borrow().len());
        HeapOwner(self.malloc_owners.set(owner.0))
    }

    /// What `owner` holds now, in the units of the heap's limit. Walks
    /// nothing.
    pub fn heap_held_by(&self, owner: HeapOwner) -> usize {
        self.malloc_owners.held(owner.0)
    }

    /// The most `owner` may hold now, `None` for no quota.
    pub fn heap_quota_of(&self, owner: HeapOwner) -> Option<usize> {
        if owner == HeapOwner::HOST {
            return None;
        }
        let given = self.owners.borrow().get(usize::from(owner.0) - 1)?.quota;
        given.or_else(|| {
            let limit = self.memory_limit.get().filter(|l| *l > 0)?;
            let share = self.cfg.owner_heap_share?.clamp(0.0, 1.0);
            Some((limit as f64 * f64::from(share)) as usize)
        })
    }

    /// The owners added, with what each holds, nearest its quota first.
    pub fn heap_owners(&self) -> Vec<OwnerUse> {
        let entries: Vec<(String, bool)> = self
            .owners
            .borrow()
            .iter()
            .map(|o| (o.name.clone(), o.warned))
            .collect();
        let mut uses: Vec<OwnerUse> = entries
            .into_iter()
            .enumerate()
            .map(|(i, (name, warned))| {
                let owner = HeapOwner(i as u8 + 1);
                OwnerUse {
                    owner,
                    name,
                    held: self.heap_held_by(owner),
                    quota: self.heap_quota_of(owner),
                    warned,
                }
            })
            .collect();
        uses.sort_by(|a, b| fullness(b).total_cmp(&fullness(a)));
        uses
    }

    fn apply_quota(&self, owner: HeapOwner) {
        self.malloc_owners
            .set_quota(owner.0, self.heap_quota_of(owner));
    }

    /// What a run refused room for an owner's quota says of it.
    fn tell_quota_refused(&self) -> Option<String> {
        let owner = HeapOwner(self.malloc_owners.take_refused()?);
        let name = self
            .owners
            .borrow()
            .get(usize::from(owner.0).checked_sub(1)?)?
            .name
            .clone();
        let quota = self.heap_quota_of(owner).unwrap_or(0);
        Some(format!("{name} is at its quota of {}", mib(quota)))
    }

    /// How many full collections ran, for a tool that watches memory.
    pub fn collections(&self) -> u64 {
        self.collections.get()
    }

    /// Whether JS is running: a native function called from a script, or
    /// what that calls.
    pub fn in_run(&self) -> bool {
        self.state.entered.get()
    }

    /// `None` inside a run: rquickjs panics if asked for usage while its lock
    /// is held (03 section 2.2).
    pub fn memory_stats(&self) -> Option<MemoryStats> {
        if self.state.entered.get() {
            return None;
        }
        let u = self.rt.memory_usage();
        Some(MemoryStats {
            malloc_size: usize::try_from(u.malloc_size).unwrap_or(0),
            malloc_count: usize::try_from(u.malloc_count).unwrap_or(0),
            memory_used_size: usize::try_from(u.memory_used_size).unwrap_or(0),
            object_count: usize::try_from(u.obj_count).unwrap_or(0),
            js_func_count: usize::try_from(u.js_func_count).unwrap_or(0),
        })
    }
}

fn register_module<'js>(
    scope: &Scope<'js>,
    m: Module<'js, rquickjs::module::Declared>,
    name: &str,
) -> rquickjs::Result<ModuleHandle> {
    let (m, promise) = m.eval()?;
    // Without top-level await the evaluation promise is already settled once
    // the job queue is empty.
    promise.finish::<()>()?;
    let ns = m.namespace()?;
    let mut exports = Vec::new();
    {
        let mut fns = scope.state.fns.borrow_mut();
        for kv in ns.props::<String, Value>() {
            let (key, value) = kv?;
            if let Some(func) = value.into_function() {
                let id = fns.insert(FnEntry {
                    func: Persistent::save(&scope.ctx, func),
                    name: format!("{name}::{key}").into(),
                });
                exports.push((key, id));
            }
        }
    }
    Ok(ModuleHandle {
        name: name.to_owned(),
        exports,
    })
}

/// Accessors are built from closures, not `Function` values: rquickjs only
/// implements `AsProperty` for `IntoJsFunc` types.
/// Gives `proto` the accessors of `p`, and the atom of its name, which
/// the prototype keeps.
fn install_prop(proto: &Object<'_>, p: &PropDef) -> rquickjs::Result<rquickjs::qjs::JSAtom> {
    use rquickjs::qjs;
    let ctx = proto.ctx().as_raw().as_ptr();
    // The id rides in the function's data, not its `magic`: QuickJS keeps
    // `magic` in 16 bits, and ids such as the parent's are far above that.
    // A number holds no reference, so its raw value outlives the Value.
    let mut id = Value::new_number(proto.ctx().clone(), f64::from(p.id)).as_raw();
    // SAFETY: the context is alive and entered; `JS_NewCFunctionData`
    // copies the data, `JS_DefinePropertyGetSet` takes both functions, and
    // the atom is freed after it.
    unsafe {
        let getter = qjs::JS_NewCFunctionData(ctx, Some(raw_get), 0, 0, 1, &raw mut id);
        if qjs::JS_IsException(getter) {
            return Err(rquickjs::Error::Exception);
        }
        let setter = if p.writable {
            qjs::JS_NewCFunctionData(ctx, Some(raw_set), 1, 0, 1, &raw mut id)
        } else {
            qjs::JS_UNDEFINED
        };
        if qjs::JS_IsException(setter) {
            qjs::JS_FreeValue(ctx, getter);
            return Err(rquickjs::Error::Exception);
        }
        let atom = qjs::JS_NewAtomLen(ctx, p.name.as_ptr().cast(), p.name.len() as _);
        if atom == qjs::JS_ATOM_NULL {
            qjs::JS_FreeValue(ctx, getter);
            qjs::JS_FreeValue(ctx, setter);
            return Err(rquickjs::Error::Exception);
        }
        // Not enumerable: the object lists the name as its own
        // (host/answer.rs), and `for…in` goes on to the prototype.
        let flags = qjs::JS_PROP_CONFIGURABLE as std::ffi::c_int;
        let r = qjs::JS_DefinePropertyGetSet(ctx, proto.as_raw(), atom, getter, setter, flags);
        qjs::JS_FreeAtom(ctx, atom);
        if r < 0 {
            return Err(rquickjs::Error::Exception);
        }
        Ok(atom)
    }
}

thread_local! {
    static ACCESSOR_CALLS: Cell<u64> = const { Cell::new(0) };
}

/// A property read: QuickJS calls it with the property's id as its data.
/// Plain C functions, not rquickjs closures: a read is the most frequent
/// thing a script does with an object, and the closure's argument
/// conversion, class check and panic guard cost more than the read.
unsafe extern "C" fn raw_get(
    ctx: *mut rquickjs::qjs::JSContext,
    this: rquickjs::qjs::JSValue,
    _argc: std::ffi::c_int,
    _argv: *mut rquickjs::qjs::JSValue,
    _magic: std::ffi::c_int,
    data: *mut rquickjs::qjs::JSValue,
) -> rquickjs::qjs::JSValue {
    ACCESSOR_CALLS.set(ACCESSOR_CALLS.get() + 1);
    // SAFETY: QuickJS calls it on a live context with the data it was made
    // with.
    unsafe { prop_get(ctx, this, None, prop_id(data)) }
}

/// Reads the property `prop` of the wrapper `this` ([`raw_get`], and
/// host/answer.rs), whose id is `known` when the caller has it.
///
/// # Safety
/// A live context; `known` is the id of `this`.
#[inline]
unsafe fn prop_get(
    ctx: *mut rquickjs::qjs::JSContext,
    this: rquickjs::qjs::JSValue,
    known: Option<u64>,
    prop: u32,
) -> rquickjs::qjs::JSValue {
    // SAFETY: as the caller's.
    unsafe {
        // A text goes to QuickJS straight from the host's, with no copy
        // of it on the way, and with no second read of it the long way.
        let mut text = rquickjs::qjs::JS_UNDEFINED;
        let mut made = |s: &str| {
            text = rquickjs::qjs::JS_NewStringLen(ctx, s.as_ptr().cast(), s.len() as _);
        };
        match raw_plain(ctx, this, known, |_, host, id| {
            host.get_plain(id, prop, &mut made)
        }) {
            Some(PlainValue::Number(n)) => return raw_number(n),
            Some(PlainValue::Double(n)) => return raw_double(n),
            Some(PlainValue::Bool(b)) => return raw_bool(b),
            // An exception when there was no room for it.
            Some(PlainValue::Text) => return text,
            None => {}
        }
        raw_accessor(ctx, this, |scope, host, id| {
            let out = host.get(scope, id, prop).map_err(|e| e.into_js(&scope.ctx));
            raw_out(scope, &scope.back(out)?)
        })
    }
}

unsafe extern "C" fn raw_set(
    ctx: *mut rquickjs::qjs::JSContext,
    this: rquickjs::qjs::JSValue,
    argc: std::ffi::c_int,
    argv: *mut rquickjs::qjs::JSValue,
    _magic: std::ffi::c_int,
    data: *mut rquickjs::qjs::JSValue,
) -> rquickjs::qjs::JSValue {
    use rquickjs::qjs;
    ACCESSOR_CALLS.set(ACCESSOR_CALLS.get() + 1);
    // SAFETY: QuickJS calls it on a live context with `argc` arguments and
    // the data it was made with.
    unsafe {
        let value = if argc > 0 { *argv } else { qjs::JS_UNDEFINED };
        prop_set(ctx, this, None, prop_id(data), value)
    }
}

/// Writes `value`, borrowed, to the property `prop` of the wrapper `this`
/// ([`raw_set`], and host/answer.rs): undefined, or an exception. `known`
/// is as [`prop_get`]'s.
///
/// # Safety
/// A live context; `known` is the id of `this`.
#[inline]
unsafe fn prop_set(
    ctx: *mut rquickjs::qjs::JSContext,
    this: rquickjs::qjs::JSValue,
    known: Option<u64>,
    prop: u32,
    value: rquickjs::qjs::JSValue,
) -> rquickjs::qjs::JSValue {
    use rquickjs::qjs;
    // SAFETY: as the caller's.
    unsafe {
        let plain = match raw_in(value) {
            Some(JsValue::Number(n)) => Some(PlainValue::Number(n)),
            Some(JsValue::Double(n)) => Some(PlainValue::Double(n)),
            Some(JsValue::Bool(b)) => Some(PlainValue::Bool(b)),
            _ => None,
        };
        // What the write set off may have been stopped: the scope says so.
        let done = plain.and_then(|v| {
            raw_plain(ctx, this, known, |state, host, id| {
                Some(host.set_plain(id, prop, v)?.map(|()| state.stopped.get()))
            })
        });
        match done {
            Some(Ok(false)) => return qjs::JS_UNDEFINED,
            Some(Ok(true)) => {
                return raw_accessor(ctx, this, |scope, _, _| {
                    scope.back(Ok(()))?;
                    Ok(qjs::JS_UNDEFINED)
                });
            }
            Some(Err(e)) => {
                let mut e = Some(e);
                return raw_accessor(ctx, this, |scope, _, _| {
                    let e = e.take().expect("called once");
                    scope.back(Err(e.into_js(&scope.ctx)))
                });
            }
            _ => {}
        }
        raw_accessor(ctx, this, |scope, host, id| {
            let v = match raw_in(value) {
                Some(v) => v,
                None => {
                    let value = Value::from_raw(scope.ctx.clone(), qjs::JS_DupValue(ctx, value));
                    scope.script_value(&value)?
                }
            };
            scope.back(
                host.set(scope, id, prop, v)
                    .map_err(|e| e.into_js(&scope.ctx)),
            )?;
            Ok(qjs::JS_UNDEFINED)
        })
    }
}

/// Runs `f` for the wrapper `this` is, whose id is `known` when the
/// caller has it, and its host, without the scope [`raw_accessor`] makes:
/// `None` when there is none, or when `f` panicked, which the long way
/// then meets again and reports.
unsafe fn raw_plain<T>(
    raw: *mut rquickjs::qjs::JSContext,
    this: rquickjs::qjs::JSValue,
    known: Option<u64>,
    f: impl FnOnce(&HostState, &dyn HostObjects, u64) -> Option<T>,
) -> Option<T> {
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: QuickJS calls with a live context.
        let state = unsafe { raw_state(raw) }?;
        let id = match known {
            Some(id) => id,
            // SAFETY: the class is the runtime's.
            None => unsafe { wrapper_id(state.wrapper_class, this) }?,
        };
        let host = state.host.borrow();
        f(&state, &**host.as_ref()?, id)
    }))
    .ok()
    .flatten()
}

/// How many calls deep the script that reads a name is looked for: the
/// engine's own functions, native ones and `eval` stand between.
const ASKED_THROUGH: i32 = 64;

/// The property `name` is, on the wrapper `this` of the object `id`, to
/// the script that is running, where that is not what the type has by the
/// name ([`HostObjects::seen`]). An error is pending when there is no room
/// for the name of a script: which property it is is then not known.
///
/// # Safety
/// A live context and `this` a wrapper.
pub(crate) unsafe fn prop_seen(
    raw: *mut rquickjs::qjs::JSContext,
    this: rquickjs::qjs::JSValue,
    id: u64,
    name: &str,
) -> Result<Option<Slot>, ()> {
    use rquickjs::qjs;
    // SAFETY: as the caller's.
    let seen = unsafe {
        raw_plain(raw, this, Some(id), |_, host, id| {
            for level in 0..ASKED_THROUGH {
                // None for a native function, and past the last call.
                let at = qjs::JS_GetScriptOrModuleName(raw, level);
                if at == qjs::JS_ATOM_NULL {
                    continue;
                }
                let module = atom_text(raw, at);
                qjs::JS_FreeAtom(raw, at);
                let Some(module) = module else {
                    return Some(Err(()));
                };
                match host.seen(id, name, &module) {
                    Seen::Elsewhere => {}
                    Seen::AsEveryone => return None,
                    Seen::Property { id: prop, writable } => {
                        return Some(Ok(Slot::Prop {
                            prop,
                            writable,
                            part: false,
                        }));
                    }
                }
            }
            None
        })
    };
    seen.transpose()
}

/// The text of `atom`. None when the heap has no room for it, with
/// QuickJS's exception left pending.
///
/// # Safety
/// A live context and an atom of its runtime.
unsafe fn atom_text(
    raw: *mut rquickjs::qjs::JSContext,
    atom: rquickjs::qjs::JSAtom,
) -> Option<String> {
    use rquickjs::qjs;
    // SAFETY: as the caller's; the text is copied before it is freed.
    unsafe {
        let mut len = std::mem::MaybeUninit::uninit();
        let text = qjs::JS_AtomToCStringLen(raw, len.as_mut_ptr(), atom);
        if text.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(text.cast::<u8>(), len.assume_init() as usize);
        let out = String::from_utf8_lossy(bytes).into_owned();
        qjs::JS_FreeCString(raw, text);
        Some(out)
    }
}

fn raw_number(n: f64) -> rquickjs::qjs::JSValue {
    use rquickjs::qjs;
    // As `Value::new_number` makes it, but for -0, which an int cannot be.
    if crate::value::is_int(n) {
        qjs::JS_MKVAL(qjs::JS_TAG_INT, n as i32)
    } else {
        qjs::JS_NewFloat64(n)
    }
}

/// The double `n`, also when an int could hold it: `JS_NewFloat64` makes an
/// int of that one ([`JsValue::Double`]).
fn raw_double(n: f64) -> rquickjs::qjs::JSValue {
    rquickjs::qjs::__JS_NewFloat64(n)
}

fn raw_bool(b: bool) -> rquickjs::qjs::JSValue {
    if b {
        rquickjs::qjs::JS_TRUE
    } else {
        rquickjs::qjs::JS_FALSE
    }
}

/// A value with no reference, made by its tag rather than through a
/// Value, which would hold the context and be freed.
fn raw_out(scope: &Scope<'_>, v: &JsValue) -> rquickjs::Result<rquickjs::qjs::JSValue> {
    use rquickjs::qjs;
    Ok(match *v {
        JsValue::Undefined => qjs::JS_UNDEFINED,
        JsValue::Null => qjs::JS_NULL,
        JsValue::Bool(b) => raw_bool(b),
        JsValue::Number(n) => raw_number(n),
        JsValue::Double(n) => raw_double(n),
        _ => scope.to_raw(v)?,
    })
}

/// What [`raw_out`] makes, the other way: a number or a bool, by its tag.
fn raw_in(v: rquickjs::qjs::JSValue) -> Option<JsValue> {
    use rquickjs::qjs;
    // SAFETY: reading a tag and the number or bool it says is there.
    unsafe {
        match qjs::JS_VALUE_GET_NORM_TAG(v) {
            qjs::JS_TAG_INT => Some(JsValue::Number(f64::from(qjs::JS_VALUE_GET_INT(v)))),
            qjs::JS_TAG_FLOAT64 => Some(JsValue::double(qjs::JS_VALUE_GET_FLOAT64(v))),
            qjs::JS_TAG_BOOL => Some(JsValue::Bool(qjs::JS_VALUE_GET_BOOL(v))),
            _ => None,
        }
    }
}

/// An Engine-owned wrapper ([`HostState::wrappers`]), and its raw value,
/// which the `Persistent` keeps alive.
struct Kept {
    held: Persistent<Object<'static>>,
    raw: rquickjs::qjs::JSValue,
}

/// `v`'s raw value, with the reference `v` held.
fn owned_raw(v: Value<'_>) -> rquickjs::qjs::JSValue {
    let raw = v.as_raw();
    // SAFETY: the reference dropped with `v` is the one taken here.
    unsafe { rquickjs::qjs::JS_DupValue(v.ctx().as_raw().as_ptr(), raw) }
}

/// The property id an accessor was made with ([`install_prop`]).
///
/// # Safety
/// `data` is the accessor's own data, one number.
unsafe fn prop_id(data: *mut rquickjs::qjs::JSValue) -> u32 {
    use rquickjs::qjs;
    // Read by its tag, as a Value would hold a reference to the context.
    unsafe {
        let v = *data;
        if qjs::JS_VALUE_GET_NORM_TAG(v) == qjs::JS_TAG_INT {
            qjs::JS_VALUE_GET_INT(v) as u32
        } else {
            qjs::JS_VALUE_GET_FLOAT64(v) as u32
        }
    }
}

/// The id of the object `this` wraps, or a TypeError.
fn this_id(ctx: &Ctx<'_>, this: &Value<'_>) -> rquickjs::Result<u64> {
    let raw = ctx.as_raw().as_ptr();
    // SAFETY: the context is live; the class is its runtime's.
    unsafe { raw_state(raw).and_then(|st| wrapper_id(st.wrapper_class, this.as_raw())) }
        .ok_or_else(|| Exception::throw_type(ctx, "not an object of this type"))
}

/// The host a raw accessor runs for, from the context's opaque (set by
/// [`JsHost::new`]).
unsafe fn raw_state(ctx: *mut rquickjs::qjs::JSContext) -> Option<Rc<HostState>> {
    // SAFETY: the opaque is the `Weak` JsHost::new put there, or null; it
    // is borrowed, not taken.
    unsafe {
        let p = rquickjs::qjs::JS_GetContextOpaque(ctx).cast::<HostState>();
        if p.is_null() {
            return None;
        }
        std::mem::ManuallyDrop::new(Weak::from_raw(p.cast_const())).upgrade()
    }
}

/// Tells the host that a direct method of the object `this` wraps threw
/// ([`HostObjects::threw_out`]). It allocates nothing in the script's heap.
///
/// # Safety
/// `ctx` is live and entered, and `this` a live value of it.
unsafe fn tell_threw_out(ctx: *mut rquickjs::qjs::JSContext, this: rquickjs::qjs::JSValue) {
    // SAFETY: as the caller's.
    unsafe {
        let Some(state) = raw_state(ctx) else { return };
        if let Some(id) = wrapper_id(state.wrapper_class, this)
            && let Ok(host) = state.host()
        {
            host.threw_out(id);
        }
    }
}

/// Runs `f` for the wrapper `this` is ([`raw_entry`]).
unsafe fn raw_accessor<'js>(
    raw: *mut rquickjs::qjs::JSContext,
    this: rquickjs::qjs::JSValue,
    f: impl FnOnce(&Scope<'js>, &dyn HostObjects, u64) -> rquickjs::Result<rquickjs::qjs::JSValue>,
) -> rquickjs::qjs::JSValue {
    // SAFETY: as the caller's.
    unsafe {
        raw_entry(raw, |scope| {
            let Some(id) = wrapper_id(scope.state.wrapper_class, this) else {
                return Err(Exception::throw_type(
                    &scope.ctx,
                    "not an object of this type",
                ));
            };
            let host = scope.state.host()?;
            f(scope, &*host, id)
        })
    }
}

/// Runs `f` in the host the context is for, and gives QuickJS what it
/// returned or threw. A panic cannot unwind through QuickJS: it is kept
/// for the dispatch to resume, and the script is stopped.
unsafe fn raw_entry<'js>(
    raw: *mut rquickjs::qjs::JSContext,
    f: impl FnOnce(&Scope<'js>) -> rquickjs::Result<rquickjs::qjs::JSValue>,
) -> rquickjs::qjs::JSValue {
    use rquickjs::qjs;
    // SAFETY: QuickJS calls with a live context.
    let run = || unsafe {
        let ctx = Ctx::from_raw(NonNull::new_unchecked(raw));
        let Some(state) = raw_state(raw) else {
            return Err(Exception::throw_message(&ctx, "JS host was dropped"));
        };
        let scope = Scope { ctx, state };
        f(&scope)
    };
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(v)) => v,
        Ok(Err(rquickjs::Error::Exception)) => qjs::JS_EXCEPTION,
        Ok(Err(e)) => {
            // SAFETY: as above.
            let ctx = unsafe { Ctx::from_raw(NonNull::new_unchecked(raw)) };
            // As rquickjs throws a conversion's error.
            let _ = Exception::throw_type(&ctx, &e.to_string());
            qjs::JS_EXCEPTION
        }
        Err(panic) => {
            // SAFETY: as above.
            let ctx = unsafe { Ctx::from_raw(NonNull::new_unchecked(raw)) };
            if let Some(state) = unsafe { raw_state(raw) } {
                state.panicked.borrow_mut().get_or_insert(panic);
            }
            if let Ok(e) = Exception::from_message(ctx.clone(), "panicked") {
                // SAFETY: the error object is alive; the flag only marks it.
                unsafe { qjs::JS_SetUncatchableError(raw, e.as_value().as_raw()) };
                let _ = ctx.throw(e.into_value());
            }
            qjs::JS_EXCEPTION
        }
    }
}

fn make_global<'js>(scope: &Scope<'js>, f: HostFn, name: &str) -> rquickjs::Result<Function<'js>> {
    let magic = {
        let mut globals = scope.state.globals.borrow_mut();
        globals.push(f);
        globals.len() - 1
    };
    // QuickJS keeps `magic` in 16 bits.
    let Ok(magic) = i16::try_from(magic).map(std::ffi::c_int::from) else {
        return Err(Exception::throw_range(
            &scope.ctx,
            "too many global functions",
        ));
    };
    // SAFETY: the context is alive and entered; the new function is owned
    // by the Value made of it.
    let func = unsafe {
        let raw = scope.ctx.as_raw().as_ptr();
        let v = rquickjs::qjs::JS_NewCFunctionData(
            raw,
            Some(raw_global),
            0,
            magic,
            0,
            std::ptr::null_mut(),
        );
        if rquickjs::qjs::JS_IsException(v) {
            return Err(rquickjs::Error::Exception);
        }
        Value::from_raw(scope.ctx.clone(), v)
    };
    func.into_function()
        .ok_or_else(|| Exception::throw_type(&scope.ctx, "not a function"))?
        .with_name(name)
}

/// A global host function: plain C, as the property accessors are
/// ([`raw_get`]).
unsafe extern "C" fn raw_global(
    ctx: *mut rquickjs::qjs::JSContext,
    _this: rquickjs::qjs::JSValue,
    argc: std::ffi::c_int,
    argv: *mut rquickjs::qjs::JSValue,
    magic: std::ffi::c_int,
    _data: *mut rquickjs::qjs::JSValue,
) -> rquickjs::qjs::JSValue {
    use rquickjs::qjs;
    // SAFETY: QuickJS calls it on a live context with `argc` arguments,
    // borrowed, so each is duplicated for the Value that frees it.
    unsafe {
        raw_entry(ctx, |scope| {
            let f = scope.state.globals.borrow().get(magic as usize).cloned();
            let Some(f) = f else {
                return Err(Exception::throw_message(&scope.ctx, "JS host was dropped"));
            };
            let args = (0..argc.max(0) as usize)
                .map(|i| {
                    let a = Value::from_raw(scope.ctx.clone(), qjs::JS_DupValue(ctx, *argv.add(i)));
                    scope.from_value(&a)
                })
                .collect::<rquickjs::Result<Vec<_>>>()?;
            let out = f(scope, &args).map_err(|e| e.into_js(&scope.ctx));
            raw_out(scope, &scope.back(out)?)
        })
    }
}

/// A method reads as a function bound to its object, as QML methods are:
/// `Qt.callLater(obj.method)` and `sig.connect(obj.method)` keep the
/// object. The bound function is made on first read and kept on the
/// wrapper, so reads compare equal (`disconnect(obj.method)` works). A view
/// of the object ([`HostWrapper::is_view`]) gives what the wrapper has, and
/// a name no wrapper can keep is kept by the host for both
/// ([`HostState::methods`]).
fn install_method<'js>(
    proto: &Object<'js>,
    state: Weak<HostState>,
    def: &MethodDef,
) -> rquickjs::Result<()> {
    let (method, copied, hidden) = (def.id, def.copied, def.hidden);
    let key = def.name.clone();
    let getter =
        move |ctx: Ctx<'js>, This(this): This<Value<'js>>| -> rquickjs::Result<Value<'js>> {
            let id = this_id(&ctx, &this)?;
            let (scope, host) = callback_scope(&ctx, &state)?;
            let view = is_view(scope.state.wrapper_class, &this);
            let own = if view {
                scope.wrapper(id)?.into_value()
            } else {
                this.clone()
            };
            if is_shadowed(&ctx, scope.state.wrapper_class, &own, &key)? {
                let kept = scope.method_of(id, method, copied, &key)?;
                return Ok(kept.into_value());
            }
            if view {
                return own.get::<Object<'js>>()?.get(key.as_str());
            }
            // What the getter gives is the object's from now on, unless the
            // host says it may give another later.
            let (f, keep) = match host.method_face(&scope, id, method) {
                MethodFace::Direct(f) => (f, true),
                MethodFace::Call { keep } => (make_method(&ctx, id, method, copied, &key)?, keep),
            };
            if keep {
                keep_method(&ctx, &this, &key, &f, hidden)?;
            }
            Ok(f.into_value())
        };
    proto.prop(def.name.as_str(), Accessor::new_get(getter).configurable())
}

/// Keeps the method `f` on the wrapper `this` for its next read, as the
/// property its type's slot says it is (`Slot::own_flags`). An object the
/// script made inextensible keeps none and is asked each time. A name that
/// is a property to another file ([`TypeDef::shadowed`]) is not for here:
/// what a wrapper keeps is found before its type is asked.
fn keep_method<'js>(
    ctx: &Ctx<'js>,
    this: &Value<'js>,
    name: &str,
    f: &Function<'js>,
    hidden: bool,
) -> rquickjs::Result<()> {
    use rquickjs::qjs;
    let raw = ctx.as_raw().as_ptr();
    let flags = Slot::Member { hidden }.own_flags().unwrap_or_default();
    // SAFETY: the context is alive and entered; the define takes the
    // reference made for it, and the atom is freed after it.
    let kept = unsafe {
        let atom = qjs::JS_NewAtomLen(raw, name.as_ptr().cast(), name.len() as _);
        if atom == qjs::JS_ATOM_NULL {
            return Err(rquickjs::Error::Exception);
        }
        let kept = qjs::JS_DefinePropertyValue(
            raw,
            this.as_raw(),
            atom,
            qjs::JS_DupValue(raw, f.as_raw()),
            flags | qjs::JS_PROP_NO_EXOTIC as std::ffi::c_int,
        );
        qjs::JS_FreeAtom(raw, atom);
        kept
    };
    if kept < 0 {
        return Err(rquickjs::Error::Exception);
    }
    Ok(())
}

/// Whether `v` is a wrapper of `class` that is a view of its object.
fn is_view(class: rquickjs::qjs::JSClassID, v: &Value<'_>) -> bool {
    // SAFETY: the value is live; the opaque of the class is a live
    // `HostWrapper`, or null.
    unsafe {
        rquickjs::qjs::JS_GetOpaque(v.as_raw(), class)
            .cast::<HostWrapper>()
            .as_ref()
            .is_some_and(HostWrapper::is_view)
    }
}

/// Whether `name` is not one member of the wrapper `v` to every script
/// ([`TypeDef::shadowed`]).
fn is_shadowed(
    ctx: &Ctx<'_>,
    class: rquickjs::qjs::JSClassID,
    v: &Value<'_>,
    name: &str,
) -> rquickjs::Result<bool> {
    use rquickjs::qjs;
    let raw = ctx.as_raw().as_ptr();
    // SAFETY: the context is alive and entered, and the class its
    // runtime's; the atom is freed after its use.
    unsafe {
        let atom = qjs::JS_NewAtomLen(raw, name.as_ptr().cast(), name.len() as _);
        if atom == qjs::JS_ATOM_NULL {
            return Err(rquickjs::Error::Exception);
        }
        let shadowed = answer::is_shadowed(class, v.as_raw(), atom);
        qjs::JS_FreeAtom(raw, atom);
        Ok(shadowed)
    }
}

/// The function of [`JsHost::set_property_test`].
fn property_test<'js>(
    ctx: &Ctx<'js>,
    class: rquickjs::qjs::JSClassID,
) -> rquickjs::Result<Function<'js>> {
    use rquickjs::qjs;
    Function::new(
        ctx.clone(),
        move |ctx: Ctx<'js>, v: Value<'js>, name: Value<'js>| -> rquickjs::Result<Option<u32>> {
            if !name.is_string() {
                return Ok(None);
            }
            let raw = ctx.as_raw().as_ptr();
            // SAFETY: the context is alive and entered, and the class its
            // runtime's; the atom is freed after its use.
            unsafe {
                let atom = qjs::JS_ValueToAtom(raw, name.as_raw());
                if atom == qjs::JS_ATOM_NULL {
                    return Err(rquickjs::Error::Exception);
                }
                let prop = answer::property(raw, class, v.as_raw(), atom);
                qjs::JS_FreeAtom(raw, atom);
                prop.map_err(|()| rquickjs::Error::Exception)
            }
        },
    )
}

/// A method bound to the object `id`: plain C, as a global host function
/// is ([`raw_global`]), with the object, the method and the arguments it
/// takes by copy ([`MethodDef::copied`]) in its data.
fn make_method<'js>(
    ctx: &Ctx<'js>,
    id: u64,
    method: u32,
    copied: u32,
    name: &str,
) -> rquickjs::Result<Function<'js>> {
    use rquickjs::qjs;
    // Numbers hold no reference; the id goes in two halves, as a double
    // keeps only 53 bits.
    let mut data = [
        Value::new_int(ctx.clone(), id as u32 as i32).as_raw(),
        Value::new_int(ctx.clone(), (id >> 32) as u32 as i32).as_raw(),
        Value::new_int(ctx.clone(), method as i32).as_raw(),
        Value::new_int(ctx.clone(), copied as i32).as_raw(),
    ];
    // SAFETY: the context is alive and entered; `JS_NewCFunctionData`
    // copies the data, and the new function is owned by the Value.
    let func = unsafe {
        let raw = ctx.as_raw().as_ptr();
        let v = qjs::JS_NewCFunctionData(raw, Some(raw_method), 0, 0, 4, data.as_mut_ptr());
        if qjs::JS_IsException(v) {
            return Err(rquickjs::Error::Exception);
        }
        Value::from_raw(ctx.clone(), v)
    };
    func.into_function()
        .ok_or_else(|| Exception::throw_type(ctx, "not a function"))?
        .with_name(name)
}

/// A call of a method [`make_method`] made.
unsafe extern "C" fn raw_method(
    ctx: *mut rquickjs::qjs::JSContext,
    _this: rquickjs::qjs::JSValue,
    argc: std::ffi::c_int,
    argv: *mut rquickjs::qjs::JSValue,
    _magic: std::ffi::c_int,
    data: *mut rquickjs::qjs::JSValue,
) -> rquickjs::qjs::JSValue {
    use rquickjs::qjs;
    // SAFETY: QuickJS calls it on a live context with `argc` arguments,
    // borrowed, so each is duplicated for the Value that frees it, and
    // with the four numbers `make_method` gave it.
    unsafe {
        let low = u64::from(qjs::JS_VALUE_GET_INT(*data) as u32);
        let high = u64::from(qjs::JS_VALUE_GET_INT(*data.add(1)) as u32);
        let method = qjs::JS_VALUE_GET_INT(*data.add(2)) as u32;
        let copied = qjs::JS_VALUE_GET_INT(*data.add(3)) as u32;
        raw_entry(ctx, |scope| {
            let host = scope.state.host()?;
            let args = (0..argc.max(0) as usize)
                .map(|i| {
                    let a = Value::from_raw(scope.ctx.clone(), qjs::JS_DupValue(ctx, *argv.add(i)));
                    if i < 32 && copied >> i & 1 == 1 {
                        scope.copy_of(&a)
                    } else {
                        scope.script_value(&a)
                    }
                })
                .collect::<rquickjs::Result<Vec<_>>>()?;
            let out = host
                .call(scope, high << 32 | low, method, args)
                .map_err(|e| e.into_js(&scope.ctx));
            raw_out(scope, &scope.back(out)?)
        })
    }
}

fn callback_scope<'js>(
    ctx: &Ctx<'js>,
    state: &Weak<HostState>,
) -> rquickjs::Result<(Scope<'js>, Rc<dyn HostObjects>)> {
    let Some(state) = state.upgrade() else {
        return Err(Exception::throw_message(ctx, "JS host was dropped"));
    };
    let host = state.host()?;
    Ok((
        Scope {
            ctx: ctx.clone(),
            state,
        },
        host,
    ))
}

/// What an exception is described from beside itself.
#[derive(Clone, Copy, Default)]
pub(crate) struct Sources<'a> {
    pub(crate) mapper: Option<&'a SourceMapper>,
    pub(crate) text: Option<&'a SourceText>,
    /// The run's heap, for how full it was at its fullest.
    pub(crate) peak: Option<&'a MallocPeak>,
}

/// Whether `err`, from a run that was refused room past its share
/// ([`HeapCount`]), is how QuickJS fails for want of room: a call that gave
/// nothing back, its "out of memory" error with or without the words, or
/// the one made in advance that it throws where even that error does not
/// fit ([`is_oom_error`]). Anything else, a thrown `null` among it, is the
/// script's own error, thrown after it caught the refusal, and is told as
/// such. The pending exception is taken only when it is the heap's.
///
/// An `InternalError` a script makes saying "out of memory" or nothing, in
/// a dispatch that caught a refusal earlier, is still told as the heap
/// running out: nothing tells it from QuickJS's, and the refusal is the
/// likelier cause.
/// How near its quota an owner is, for ordering; one without is never near.
fn fullness(o: &OwnerUse) -> f64 {
    o.quota
        .filter(|q| *q > 0)
        .map_or(0.0, |q| o.held as f64 / q as f64)
}

fn mib(bytes: usize) -> String {
    format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
}

fn refused_room(ctx: &Ctx<'_>, err: &rquickjs::Error) -> bool {
    match err {
        rquickjs::Error::Allocation => {
            let _ = ctx.catch();
            true
        }
        rquickjs::Error::Unknown if !ctx.has_exception() => true,
        // An unknown error with an exception pending is that exception, as
        // `classify_error` tells it: judged by what was thrown.
        rquickjs::Error::Exception | rquickjs::Error::Unknown => {
            let thrown = ctx.catch();
            let ran_out = is_quickjs_out_of_memory(&thrown);
            if !ran_out {
                // Left for `classify_error` to describe.
                let _ = ctx.throw(thrown);
            }
            ran_out
        }
        _ => false,
    }
}

/// QuickJS's own error for want of room (`JS_ThrowOutOfMemory`): an
/// `InternalError` saying "out of memory", or saying nothing where the
/// error fit and its words did not (`JS_MakeError2` gives it back all the
/// same). The limit, with room left past a share, does not tell that one,
/// so `describe_exception`'s rule for a full heap cannot. A `TypeError`
/// saying either is a script's.
fn is_quickjs_out_of_memory(v: &rquickjs::Value<'_>) -> bool {
    // Told by identity first: reading its properties could run an accessor
    // a script put on its prototype, on a heap with no room.
    if is_oom_error(v) {
        return true;
    }
    v.as_object().is_some_and(|o| {
        let says = |key: &str, want: &str| {
            o.get::<_, Option<String>>(key)
                .ok()
                .flatten()
                .is_some_and(|s| s == want)
        };
        says("name", "InternalError") && (says("message", "out of memory") || says("message", ""))
    })
}

/// Turns an rquickjs error into a [`JsFault`], draining the pending exception.
/// With a `scope`, an exception keeps the value thrown.
pub(crate) fn classify_error<'js>(
    ctx: &Ctx<'js>,
    scope: Option<&Scope<'js>>,
    err: rquickjs::Error,
    label: &str,
    interrupted: bool,
    elapsed: Duration,
    sources: Sources<'_>,
) -> JsFault {
    match err {
        _ if interrupted => {
            // Clear the pending exception so the context is clean.
            let _ = ctx.catch();
            JsFault::JsInterrupted {
                label: label.to_owned(),
                after: elapsed,
                what: String::new(),
            }
        }
        rquickjs::Error::Allocation => JsFault::JsOutOfMemory {
            label: label.to_owned(),
            what: String::new(),
        },
        rquickjs::Error::Exception => thrown_fault(ctx, scope, label, sources),
        // rquickjs words a call into QuickJS that gave nothing back, and
        // threw nothing it would show, as unknown (a string turned into
        // text, an atom, a big integer). Where that call ran out of heap,
        // QuickJS left its "out of memory" pending, or the one made in
        // advance where a new one would not fit (never a `null`, which is
        // always a script's own): the heap is told as having run out, so the
        // boundary above waits for room and tries again instead of taking
        // it for a bug. The pending exception is cleared either way, or the
        // next run would find it.
        // A pending exception that is not running out of memory is the
        // script's own, and is told as one rather than as a bug. Only the
        // run's own code can leave one here on purpose, which is how the
        // test of it does.
        rquickjs::Error::Unknown if ctx.has_exception() => thrown_fault(ctx, scope, label, sources),
        rquickjs::Error::Unknown => {
            if heap_nearly_full(ctx, sources.peak.map_or(0, MallocPeak::get)) {
                JsFault::JsOutOfMemory {
                    label: label.to_owned(),
                    what: String::new(),
                }
            } else {
                JsFault::Internal(rquickjs::Error::Unknown.to_string())
            }
        }
        other => JsFault::Internal(other.to_string()),
    }
}

/// The pending exception as a fault, drained. With a `scope`, an
/// exception keeps the value thrown.
fn thrown_fault<'js>(
    ctx: &Ctx<'js>,
    scope: Option<&Scope<'js>>,
    label: &str,
    sources: Sources<'_>,
) -> JsFault {
    let thrown = ctx.catch();
    let mut fault = describe_exception(&thrown, label, sources);
    if let (JsFault::JsException { thrown: kept, .. }, Some(scope)) = (&mut fault, scope) {
        *kept = scope.from_value(&thrown).ok();
        // Reading it can only fail by throwing (an array nested too deep):
        // the context is left clean, and the value goes.
        if kept.is_none() {
            let _ = ctx.catch();
        }
    }
    fault
}

/// A value a script threw, as a fault labelled `label`: what a runtime of
/// its own (a worker's) reports, worded as [`JsHost`] words its own. Heap
/// exhaustion is told by identity, before any property of the value is
/// read, and an error is named by its kind (`TypeError: ...`). There is no
/// source mapper: the file and line are the script's own.
pub fn describe_thrown(thrown: &Value<'_>, label: &str) -> JsFault {
    describe_exception(thrown, label, Sources::default())
}

fn describe_exception(
    thrown: &Value<'_>,
    label: &str,
    Sources { mapper, text, peak }: Sources<'_>,
) -> JsFault {
    // Told by identity, before a property is read: an accessor on its
    // prototype (`fileName`) would run a script on the heap that has no room.
    if is_oom_error(thrown) {
        return JsFault::JsOutOfMemory {
            label: label.to_owned(),
            what: String::new(),
        };
    }
    let as_text = |v: &Value<'_>| {
        v.get::<rquickjs::convert::Coerced<String>>()
            .map(|c| c.0)
            .ok()
    };
    let (message, stack, mut file, mut line) = match thrown
        .as_object()
        .and_then(|o| Exception::from_object(o.clone()))
    {
        Some(e) => {
            let o = e.as_object();
            let stack = e.stack().unwrap_or_default();
            let file = o.get::<_, Option<String>>("fileName").ok().flatten();
            let line = o.get::<_, Option<u32>>("lineNumber").ok().flatten();
            let (sf, sl) = first_frame(&stack);
            // An error is reported with the name of its kind, as QML
            // reports one: `Error: boom`, `TypeError: ...`.
            let message = e.message().unwrap_or_default();
            // QuickJS words a read through nothing as QML does, but for
            // the capital: one spelling for whoever matches the log. It
            // words a method called through nothing the same; QML says it
            // could not call the method, which the source tells.
            let message = match message.strip_prefix("cannot read property ") {
                Some(rest) => {
                    let called = text.zip(top_place(&stack)).is_some_and(|(t, (f, l, c))| {
                        let prop = rest.strip_prefix('\'').and_then(|r| r.rsplit_once("' of "));
                        prop.zip(t(f, l))
                            .is_some_and(|((prop, _), line)| calls(&line, c, prop))
                    });
                    if called {
                        format!("Cannot call method {rest}")
                    } else {
                        format!("Cannot read property {rest}")
                    }
                }
                None => message,
            };
            // Writing through nothing, Qt's engine says nothing is not an
            // object, as it says of deleting through it.
            let message = match message
                .strip_prefix("cannot set property '")
                .and_then(|r| r.rsplit_once("' of "))
            {
                Some((_, what @ ("undefined" | "null"))) => {
                    format!("Value is {what} and could not be converted to an object")
                }
                _ => message,
            };
            let name = o.get::<_, Option<String>>("name").ok().flatten();
            // QuickJS throws "out of memory" as an InternalError, with no
            // words when even those found no room: on a full heap, that is
            // the heap running out.
            if name.as_deref() == Some("InternalError")
                && message.is_empty()
                && heap_nearly_full(thrown.ctx(), peak.map_or(0, MallocPeak::get))
            {
                return JsFault::JsOutOfMemory {
                    label: label.to_owned(),
                    what: String::new(),
                };
            }
            let message = match name {
                // Heap exhaustion is told apart by its bare message below.
                Some(name) if !name.is_empty() && name != "InternalError" => {
                    format!("{name}: {message}")
                }
                _ => message,
            };
            (message, stack, file.or(sf), line.or(sl))
        }
        // A thrown `null` is the script's own. Where upstream QuickJS throws
        // `null` for want of room to make its error, Ljós's throws the
        // context's "out of memory" error, made in advance (quickjs.c
        // `JS_ThrowError2`), which keeps its identity however a script
        // catches and throws it again.
        None => (
            as_text(thrown).unwrap_or_else(|| "<non-error value thrown>".into()),
            String::new(),
            None,
            None,
        ),
    };
    // QuickJS reports heap exhaustion as an InternalError with this message.
    if message == "out of memory" {
        return JsFault::JsOutOfMemory {
            label: label.to_owned(),
            what: String::new(),
        };
    }
    if let Some(m) = mapper {
        // The exception is the embedder's where its code was running: the
        // place it was thrown at when the mapper knows that place, else the
        // nearest caller it knows. What a host function or a script of the
        // embedder's own throws is then reported where it was asked for.
        let thrown_at = match (file.as_deref(), line) {
            (Some(f), Some(l)) => m(f, l),
            _ => None,
        };
        if let Some((mf, ml)) = thrown_at.or_else(|| frames(&stack).find_map(|(f, l)| m(f, l))) {
            file = Some(mf);
            line = Some(ml);
        }
    }
    JsFault::JsException {
        message,
        stack,
        file,
        line,
        thrown: None,
    }
}

/// Whether the heap is within a sixteenth of its limit: too full for
/// QuickJS to have made an error object, at `peak`, the most the run held
/// before unwinding it let go. False with no limit. Walks the heap, which
/// only an unworded `InternalError` or an unknown error asks for.
///
/// The peak is the run's, not the throw's: a script that fills the heap
/// within a sixteenth of its limit, lets it go and then throws an
/// unworded `InternalError` itself in the same run reads as out of
/// memory. Telling them apart would take the size at the throw, which
/// QuickJS does not keep.
fn heap_nearly_full(ctx: &Ctx<'_>, peak: usize) -> bool {
    // SAFETY: the context is live while `ctx` is, and so its runtime.
    let usage = unsafe {
        let rt = rquickjs::qjs::JS_GetRuntime(ctx.as_raw().as_ptr());
        let mut usage = std::mem::MaybeUninit::<rquickjs::qjs::JSMemoryUsage>::zeroed();
        rquickjs::qjs::JS_ComputeMemoryUsage(rt, usage.as_mut_ptr());
        usage.assume_init()
    };
    let limit = u64::try_from(usage.malloc_limit).unwrap_or(0);
    // The locals of the functions the exception left are freed by now:
    // the heap is judged as it was at its fullest, in the units its limit
    // is checked in.
    let size = u64::try_from(usage.malloc_size.max(peak as _)).unwrap_or(0);
    // No limit is 0.
    limit > 0 && size.saturating_add(limit / 16) >= limit
}

/// Parses `at fn (file:line:col)` or `at file:line:col` from the first frame.
fn first_frame(stack: &str) -> (Option<String>, Option<u32>) {
    match stack
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("at "))
        .and_then(frame_place)
    {
        Some((f, l)) => (Some(f.to_owned()), Some(l)),
        None => (None, None),
    }
}

/// The file and line of every frame of a stack that has them, the one that
/// threw first. A native function's frame has neither.
fn frames(stack: &str) -> impl Iterator<Item = (&str, u32)> {
    stack
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("at "))
        .filter_map(frame_place)
}

/// Each frame's function and the line it is at: `("f", "m.js:5:45")`,
/// `("apply", "native")`; an anonymous function's name is empty.
fn named_frames(stack: &str) -> impl Iterator<Item = (&str, &str)> {
    stack
        .lines()
        .map(str::trim)
        .filter_map(|l| l.strip_prefix("at "))
        .map(|f| match f.rfind(" (") {
            Some(open) if f.ends_with(')') => (&f[..open], &f[open + 2..f.len() - 1]),
            _ => ("", f),
        })
}

/// The member called at column `col` (1-based) of `line`: `prop` and the
/// names it is read through, `["root", "a"]` of `root.a.prop(`. QuickJS
/// puts the column at the member's name; past a space, at the bracket or
/// at what follows it. None unless the callee is such a chain of names,
/// whole; a name called by itself has no path.
pub(crate) fn called_member(line: &str, col: u32) -> Option<(Vec<String>, String)> {
    let s: Vec<char> = line.chars().collect();
    let i = col.checked_sub(1)? as usize;
    let ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let back_ws = |mut i: usize| {
        while i > 0 && s[i - 1].is_whitespace() {
            i -= 1;
        }
        i
    };
    let mut ends = Vec::new();
    // At the name, which a bracket follows.
    let mut end = i;
    while s.get(end).copied().is_some_and(ident) {
        end += 1;
    }
    let mut open = end;
    while s.get(open).is_some_and(|c| c.is_whitespace()) {
        open += 1;
    }
    if end > i && s.get(open) == Some(&'(') {
        ends.push(end);
    }
    // At the bracket, or at what follows it.
    if s.get(i) == Some(&'(') {
        ends.push(back_ws(i));
    } else if i < s.len() {
        let open = back_ws(i);
        if open > 0 && s[open - 1] == '(' {
            ends.push(back_ws(open - 1));
        }
    }
    // Where the column could be either, a member called is the likelier.
    let found: Vec<_> = ends
        .into_iter()
        .filter_map(|end| chain_before(&s, end))
        .collect();
    let i = found
        .iter()
        .position(|(path, _)| !path.is_empty())
        .unwrap_or(0);
    found.into_iter().nth(i)
}

/// The chain of names `a.b.prop` that ends at `end` of `s`, whole.
fn chain_before(s: &[char], end: usize) -> Option<(Vec<String>, String)> {
    let ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let back_ws = |mut i: usize| {
        while i > 0 && s[i - 1].is_whitespace() {
            i -= 1;
        }
        i
    };
    // The name read backwards from just before `end`: its start.
    let name_start = |end: usize| {
        let mut i = end;
        while i > 0 && ident(s[i - 1]) {
            i -= 1;
        }
        (i < end && !s[i].is_ascii_digit()).then_some(i)
    };
    let start = name_start(end)?;
    let prop: String = s[start..end].iter().collect();
    let mut path = Vec::new();
    let mut at = start;
    loop {
        let dot = back_ws(at);
        if dot == 0 || s[dot - 1] != '.' {
            break;
        }
        let end = back_ws(dot - 1);
        let start = name_start(end)?;
        path.push(s[start..end].iter().collect::<String>());
        at = start;
    }
    // The chain is whole: nothing it is read off, `?.`, or a call before it.
    // With no path it is a name called by itself.
    let before = back_ws(at);
    if before > 0 && matches!(s[before - 1], '.' | ')' | ']' | '?') {
        return None;
    }
    path.reverse();
    Some((path, prop))
}

/// Whether `name` may have been given another value between the start of
/// the function `export` and column `col` of `line`: a write, a `++`, or a
/// declaration of the name, in any block. None when the start is not
/// found. Over-cautious by design: what it cannot tell apart keeps the
/// engine's own words.
fn rebound_before(
    text: &dyn Fn(u32) -> Option<String>,
    export: &str,
    line: u32,
    col: u32,
    name: &str,
) -> Option<bool> {
    let head = format!("function {export}(");
    let mut at = line;
    loop {
        let mut l: Vec<char> = text(at)?.chars().collect();
        if at == line {
            l.truncate(col.saturating_sub(1) as usize);
        }
        let start = find_chars(&l, &head);
        // The parameter list declares the name; what follows it is looked at.
        let from = start.map_or(0, |i| {
            let open = i + head.chars().count();
            l[open..]
                .iter()
                .position(|c| *c == ')')
                .map_or(l.len(), |p| open + p + 1)
        });
        if rebinds(&l[from..], name) {
            return Some(true);
        }
        if start.is_some() {
            return Some(false);
        }
        at = at.checked_sub(1).filter(|a| *a > 0 && line - a < 10_000)?;
    }
}

/// The path `local` was declared to hold, `["root", "a"]` of `var local =
/// root.a`, when the function `export` declares it so once before column
/// `col` of `line` and gives it no other value up to there. Over-cautious
/// like [`rebound_before`]: a declaration it cannot read is none.
fn local_alias(
    text: &dyn Fn(u32) -> Option<String>,
    export: &str,
    line: u32,
    col: u32,
    local: &str,
) -> Option<Vec<String>> {
    let head = format!("function {export}(");
    // The function's text from its parameter list's end up to the call.
    let mut body: Vec<char> = Vec::new();
    let mut at = line;
    loop {
        let mut l: Vec<char> = text(at)?.chars().collect();
        if at == line {
            l.truncate(col.saturating_sub(1) as usize);
        }
        if let Some(i) = find_chars(&l, &head) {
            let open = i + head.chars().count();
            let from = l[open..]
                .iter()
                .position(|c| *c == ')')
                .map_or(l.len(), |p| open + p + 1);
            l.drain(..from);
            l.push('\n');
            l.append(&mut body);
            body = l;
            break;
        }
        l.push('\n');
        l.append(&mut body);
        body = l;
        at = at.checked_sub(1).filter(|a| *a > 0 && line - a < 10_000)?;
    }
    let ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let skip_ws = |mut i: usize| {
        while body.get(i).is_some_and(|c| c.is_whitespace()) {
            i += 1;
        }
        i
    };
    let word_at = |i: usize| {
        let mut end = i;
        while body.get(end).copied().is_some_and(ident) {
            end += 1;
        }
        (end > i && !body[i].is_ascii_digit())
            .then(|| (body[i..end].iter().collect::<String>(), end))
    };
    let n: Vec<char> = local.chars().collect();
    // `var|let|const local = `, the first declaration of the name.
    let declared = (0..body.len().checked_sub(n.len())? + 1).find_map(|i| {
        if body[i..i + n.len()] != n[..]
            || (i > 0 && (ident(body[i - 1]) || body[i - 1] == '.'))
            || body.get(i + n.len()).copied().is_some_and(ident)
        {
            return None;
        }
        let mut b = i;
        while b > 0 && body[b - 1].is_whitespace() {
            b -= 1;
        }
        let mut w = b;
        while w > 0 && ident(body[w - 1]) {
            w -= 1;
        }
        let keyword: String = body[w..b].iter().collect();
        matches!(keyword.as_str(), "var" | "let" | "const").then_some((w, i + n.len()))
    })?;
    let (decl, mut i) = declared;
    i = skip_ws(i);
    if body.get(i) != Some(&'=') || body.get(i + 1) == Some(&'=') {
        return None;
    }
    let mut chain = Vec::new();
    i = skip_ws(i + 1);
    loop {
        let (name, end) = word_at(i)?;
        chain.push(name);
        let next = skip_ws(end);
        if body.get(next) == Some(&'.') {
            i = skip_ws(next + 1);
            continue;
        }
        // The path is the whole value: nothing is called, read or added on.
        if !matches!(body.get(next), None | Some(';' | ',' | '}'))
            && !body[end..next].contains(&'\n')
        {
            return None;
        }
        i = end;
        break;
    }
    if rebinds(&body[..decl], local) || rebinds(&body[i..], local) {
        return None;
    }
    Some(chain)
}

/// Where `needle` starts in `s`, in characters.
fn find_chars(s: &[char], needle: &str) -> Option<usize> {
    let n: Vec<char> = needle.chars().collect();
    (n.len() <= s.len())
        .then(|| (0..=s.len() - n.len()).find(|i| s[*i..*i + n.len()] == n[..]))
        .flatten()
}

/// `name`, in `s`, written to or declared: after `var`, `let`, `const`,
/// `function`, `catch (` or `for (`, next to `++` or `--`, or before an
/// assignment.
fn rebinds(s: &[char], name: &str) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let back_ws = |mut i: usize| {
        while i > 0 && s[i - 1].is_whitespace() {
            i -= 1;
        }
        i
    };
    // The word that ends at `end`.
    let word_before = |end: usize| {
        let mut i = end;
        while i > 0 && ident(s[i - 1]) {
            i -= 1;
        }
        s[i..end].iter().collect::<String>()
    };
    let n: Vec<char> = name.chars().collect();
    if n.is_empty() || s.len() < n.len() {
        return false;
    }
    (0..=s.len() - n.len()).any(|i| {
        let end = i + n.len();
        if s[i..end] != n[..]
            || (i > 0 && (ident(s[i - 1]) || s[i - 1] == '.'))
            || s.get(end).copied().is_some_and(ident)
        {
            return false;
        }
        let b = back_ws(i);
        if matches!(
            word_before(b).as_str(),
            "var" | "let" | "const" | "function"
        ) {
            return true;
        }
        if b > 0
            && s[b - 1] == '('
            && matches!(word_before(back_ws(b - 1)).as_str(), "catch" | "for")
        {
            return true;
        }
        if b >= 2 && matches!(s[b - 2..b], ['+', '+'] | ['-', '-']) {
            return true;
        }
        let mut a = end;
        while a < s.len() && s[a].is_whitespace() {
            a += 1;
        }
        let rest: String = s[a..s.len().min(a + 4)].iter().collect();
        const OPS: [&str; 16] = [
            "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "**=", "<<=", ">>=", "??=",
            "||=", "&&=",
        ];
        (rest.starts_with('=') && !rest.starts_with("==") && !rest.starts_with("=>"))
            || OPS.iter().any(|op| rest.starts_with(op))
    })
}

/// The file, line and column of the frame that threw.
fn top_place(stack: &str) -> Option<(&str, u32, u32)> {
    let frame = stack
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("at "))?;
    let frame = frame.trim_start_matches("at ");
    let inner = match (frame.rfind('('), frame.ends_with(')')) {
        (Some(open), true) => &frame[open + 1..frame.len() - 1],
        _ => frame,
    };
    let mut parts = inner.rsplitn(3, ':');
    let (col, line, file) = (parts.next()?, parts.next()?, parts.next()?);
    Some((file, line.parse().ok()?, col.parse().ok()?))
}

/// Whether the member chain that starts at column `col` (1-based) of
/// `line` calls what it reads as `prop`: `a.prop(`, `a.b.prop (`,
/// `a["prop"](`, `a[i](`. QuickJS puts a failed read at the start of the
/// chain it reads from. The first access to `prop` decides; a chain that
/// goes on past the line, or text this does not follow, is a read.
pub(crate) fn calls(line: &str, col: u32, prop: &str) -> bool {
    let s: Vec<char> = line.chars().skip(col.saturating_sub(1) as usize).collect();
    let mut i = 0;
    let ws = |i: &mut usize| {
        while s.get(*i).is_some_and(|c| c.is_whitespace()) {
            *i += 1;
        }
    };
    let ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    // The closing bracket of the group that opens at `i`, strings skipped.
    let close = |mut i: usize| -> Option<usize> {
        let mut depth = 0usize;
        let mut quote = None;
        while let Some(&c) = s.get(i) {
            match quote {
                Some(_) if c == '\\' => i += 1,
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None => match c {
                    '\'' | '"' | '`' => quote = Some(c),
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => {
                        depth = depth.checked_sub(1)?;
                        if depth == 0 {
                            return Some(i);
                        }
                    }
                    _ => {}
                },
            }
            i += 1;
        }
        None
    };
    match s.first() {
        Some(&c) if ident(c) => {
            while s.get(i).copied().is_some_and(ident) {
                i += 1;
            }
        }
        Some('(' | '[') => match close(0) {
            Some(end) => i = end + 1,
            None => return false,
        },
        _ => return false,
    }
    loop {
        ws(&mut i);
        let named = match s.get(i) {
            Some('.') => {
                i += 1;
                ws(&mut i);
                let start = i;
                while s.get(i).copied().is_some_and(ident) {
                    i += 1;
                }
                s[start..i].iter().copied().eq(prop.chars())
            }
            Some('[') => {
                let Some(end) = close(i) else {
                    return false;
                };
                let inner: String = s[i + 1..end].iter().collect();
                let inner = inner.trim();
                i = end + 1;
                // A key the text gives must be `prop`; one it computes may be.
                match inner.chars().next() {
                    Some(q @ ('\'' | '"')) => {
                        inner.len() >= 2 && inner.ends_with(q) && inner[1..inner.len() - 1] == *prop
                    }
                    Some(c) if c.is_ascii_digit() => inner == prop,
                    _ => true,
                }
            }
            Some('(') => {
                let Some(end) = close(i) else {
                    return false;
                };
                i = end + 1;
                continue;
            }
            _ => return false,
        };
        if named {
            ws(&mut i);
            return s.get(i) == Some(&'(');
        }
    }
}

fn frame_place(frame: &str) -> Option<(&str, u32)> {
    let frame = frame.trim_start_matches("at ");
    let inner = match (frame.rfind('('), frame.ends_with(')')) {
        (Some(open), true) => &frame[open + 1..frame.len() - 1],
        _ => frame,
    };
    let mut parts = inner.rsplitn(3, ':');
    let (_col, line, file) = (parts.next(), parts.next(), parts.next());
    Some((file?, line?.parse().ok()?))
}

fn panic_message(p: &(dyn Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "<non-string panic>".into())
}

/// The names a type's prototype was given: its properties, then its
/// signals and methods, each a base's first.
#[derive(Clone, Default)]
pub(crate) struct Listing {
    props: Vec<String>,
    members: Vec<String>,
    /// What each name a wrapper answers itself is, by its atom, which the
    /// prototype's entry keeps (host/answer.rs).
    pub(crate) slots: FxHashMap<rquickjs::qjs::JSAtom, Slot>,
    /// The names an object of the type lists, in the order Qt lists them:
    /// its properties, then its signals and methods.
    pub(crate) order: Vec<rquickjs::qjs::JSAtom>,
    /// A write of a name the type has not is thrown an `Error`, as a QML
    /// object holds only the properties its type gives it.
    pub(crate) closed: bool,
    /// `TypeDef::engine_owned`, for the name the type is given later.
    engine_owned: bool,
    /// [`HostWrapper::named`], in the list of a wrapper that has one.
    pub(crate) named: Option<u32>,
    /// [`TypeDef::shadowed`], by the atoms the prototype's entries keep.
    pub(crate) shadowed: Vec<(rquickjs::qjs::JSAtom, Box<str>)>,
}

impl Listing {
    /// Whether the type or one it extends has a member `name`.
    fn names(&self, name: &str) -> bool {
        self.props.iter().chain(&self.members).any(|n| n == name)
    }

    /// The name `atom` is, when that is one of [`Listing::shadowed`].
    pub(crate) fn shadowed_name(&self, atom: rquickjs::qjs::JSAtom) -> Option<&str> {
        let found = self.shadowed.iter().find(|(a, _)| *a == atom);
        found.map(|(_, name)| &**name)
    }

    /// Fills `order` from the names and what their slots say of them. A
    /// name is listed once, where it was first declared.
    fn put_in_order(&mut self, ctx: *mut rquickjs::qjs::JSContext) {
        let mut met = FxHashSet::default();
        for name in self.props.iter().chain(&self.members) {
            // SAFETY: a live context; the prototype's entry keeps the atom.
            let atom = unsafe {
                let atom = rquickjs::qjs::JS_NewAtomLen(ctx, name.as_ptr().cast(), name.len() as _);
                rquickjs::qjs::JS_FreeAtom(ctx, atom);
                atom
            };
            let listed = self.slots.get(&atom).is_some_and(|s| s.is_listed());
            if listed && met.insert(atom) {
                self.order.push(atom);
            }
        }
    }
}

/// What a name of a type is, as its wrappers answer for it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Slot {
    /// A property, by the host's number for it. `part`: [`PropDef::part`].
    Prop {
        prop: u32,
        writable: bool,
        part: bool,
    },
    /// A signal or a method, read through the prototype's accessor.
    /// `hidden`: [`MethodDef::hidden`].
    Member { hidden: bool },
}

impl Slot {
    /// QuickJS's flags of the object's own property the name is, if it is
    /// one. Qt says of a member it refuses to write that it is writable;
    /// here the flag tells what a write does.
    fn own_flags(self) -> Option<std::ffi::c_int> {
        use rquickjs::qjs::{JS_PROP_CONFIGURABLE, JS_PROP_ENUMERABLE, JS_PROP_WRITABLE};
        let flags = match self {
            Self::Prop { part: true, .. } => return None,
            Self::Prop { writable: true, .. } => {
                JS_PROP_CONFIGURABLE | JS_PROP_ENUMERABLE | JS_PROP_WRITABLE
            }
            Self::Prop { .. } | Self::Member { hidden: false } => {
                JS_PROP_CONFIGURABLE | JS_PROP_ENUMERABLE
            }
            Self::Member { hidden: true } => JS_PROP_CONFIGURABLE,
        };
        Some(flags as std::ffi::c_int)
    }

    fn is_listed(self) -> bool {
        matches!(
            self,
            Self::Prop { part: false, .. } | Self::Member { hidden: false }
        )
    }
}

/// The message of the `TypeError` for a write of a member that takes none,
/// which is qml6's.
fn read_only(name: &str) -> String {
    format!("Cannot assign to read-only property \"{name}\"")
}

/// Gives `to` the entry `name` of `from` as it is: the same accessor
/// functions, or the same value. Nothing when `from` has none.
fn copy_entry<'js>(
    ctx: &Ctx<'js>,
    from: &Object<'js>,
    to: &Object<'js>,
    name: &str,
) -> rquickjs::Result<()> {
    use rquickjs::qjs;
    let c = ctx.as_raw().as_ptr();
    // SAFETY: the context is alive for the call and both objects are its.
    // The descriptor's values are owned references: the define takes
    // over those it is given, and the others are freed here.
    unsafe {
        let atom = qjs::JS_NewAtomLen(c, name.as_ptr().cast(), name.len() as _);
        let mut d = std::mem::MaybeUninit::<qjs::JSPropertyDescriptor>::uninit();
        let got = qjs::JS_GetOwnProperty(c, d.as_mut_ptr(), from.as_raw(), atom);
        if got <= 0 {
            qjs::JS_FreeAtom(c, atom);
            return if got < 0 {
                Err(rquickjs::Error::Exception)
            } else {
                Ok(())
            };
        }
        let d = d.assume_init();
        let kept = (qjs::JS_PROP_CONFIGURABLE | qjs::JS_PROP_ENUMERABLE) as i32;
        let done = if d.flags & qjs::JS_PROP_GETSET as i32 != 0 {
            qjs::JS_FreeValue(c, d.value);
            qjs::JS_DefinePropertyGetSet(c, to.as_raw(), atom, d.getter, d.setter, d.flags & kept)
        } else {
            qjs::JS_FreeValue(c, d.getter);
            qjs::JS_FreeValue(c, d.setter);
            let kept = kept | qjs::JS_PROP_WRITABLE as i32;
            qjs::JS_DefinePropertyValue(c, to.as_raw(), atom, d.value, d.flags & kept)
        };
        qjs::JS_FreeAtom(c, atom);
        if done < 0 {
            return Err(rquickjs::Error::Exception);
        }
    }
    Ok(())
}

/// As Qt prints an object: its class, its address, and its objectName when
/// it has one.
fn install_to_string<'js>(
    ctx: &Ctx<'js>,
    proto: &Object<'js>,
    name: String,
) -> rquickjs::Result<()> {
    let to_string = Function::new(
        ctx.clone(),
        move |ctx: Ctx<'_>, This(this): This<Object<'_>>| -> rquickjs::Result<String> {
            let id = this_id(&ctx, this.as_value())?;
            let named = match this.get::<_, Value>("objectName") {
                Ok(v) => v
                    .as_string()
                    .and_then(|s| s.to_string().ok())
                    .filter(|s| !s.is_empty()),
                // A destroyed object has no name to read.
                Err(_) => {
                    let _ = ctx.catch();
                    None
                }
            };
            // SAFETY: the context of the call.
            let own = unsafe { raw_state(ctx.as_raw().as_ptr()) }
                .and_then(|state| state.host().ok()?.class_of(id));
            let name = own.as_ref().unwrap_or(&name);
            Ok(match named {
                Some(n) => format!("{name}({id:#x}, \"{n}\")"),
                None => format!("{name}({id:#x})"),
            })
        },
    )?
    .with_name(TO_STRING)?;
    give(proto, TO_STRING, to_string)
}

/// What the host itself gives a type's prototype, beside the entries of the
/// type's members.
const TO_STRING: &str = "toString";
/// Stands in for what `JSON.stringify` does on Qt with no method, so it is
/// not an object's own.
const TO_JSON: &str = "toJSON";

fn give<'js>(proto: &Object<'js>, name: &str, f: Function<'js>) -> rquickjs::Result<()> {
    proto.prop(name, Property::from(f).writable().configurable())
}

/// Gives `proto` a `toJSON` for `JSON.stringify` of an object of its type.
/// On Qt an object is written with its properties. The prelude's
/// `__ljos_qobjectJSON` writes them when there is one; without it an
/// object whose parent or children lead back to it throws for the circular
/// structure, and one that does not is written as it is.
fn install_to_json<'js>(ctx: &Ctx<'js>, proto: &Object<'js>) -> rquickjs::Result<()> {
    let to_json = Function::new(
        ctx.clone(),
        |ctx: Ctx<'js>, This(this): This<Object<'js>>| -> rquickjs::Result<Value<'js>> {
            if let Ok(write) = ctx.globals().get::<_, Function<'js>>("__ljos_qobjectJSON") {
                return write.call((this,));
            }
            if in_a_cycle(&this) {
                return Err(rquickjs::Exception::throw_type(
                    &ctx,
                    "Cannot convert circular structure to JSON",
                ));
            }
            Ok(this.into_value())
        },
    )?
    .with_name(TO_JSON)?;
    give(proto, TO_JSON, to_json)
}

/// Whether `o` has a parent, whose children hold it, or holds an object
/// whose parent it is. A read that throws (a destroyed object) leads
/// nowhere.
fn in_a_cycle<'js>(o: &Object<'js>) -> bool {
    fn read<'js>(from: &Object<'js>, key: &str) -> Option<Value<'js>> {
        match from.get::<_, Value<'js>>(key) {
            Ok(v) => Some(v),
            Err(_) => {
                let _ = from.ctx().catch();
                None
            }
        }
    }
    if read(o, "parent").is_some_and(|p| p.is_object()) {
        return true;
    }
    let Some(kids) = read(o, "data").and_then(Value::into_object) else {
        return false;
    };
    let n = read(&kids, "length")
        .and_then(|n| n.as_number())
        .unwrap_or(0.0);
    (0..n as u32).any(|i| {
        let kid = match kids.get::<_, Value>(i) {
            Ok(v) => v.into_object(),
            Err(_) => {
                let _ = kids.ctx().catch();
                None
            }
        };
        kid.and_then(|k| read(&k, "parent"))
            .is_some_and(|p| p.as_object() == Some(o))
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{JsHost, called_member, calls, local_alias};
    use crate::{JsConfig, JsFault, Slice};

    const MIB: usize = 1024 * 1024;

    const LONG: Slice = Slice {
        soft: Duration::from_secs(5),
        hard: Duration::from_secs(20),
    };

    /// A reference no longer held is left out of a walk by looking it up,
    /// not by making the error for it: on a full heap there is no room for
    /// one, and a walk that only measures has no limit lifted for it.
    #[test]
    fn a_walk_past_a_stale_reference_makes_nothing() {
        let other = JsHost::new(JsConfig::default()).unwrap();
        // The last of many: a key this host's few are short of.
        let stale = other
            .enter("keep", LONG, |s| {
                let mut last = None;
                for _ in 0..1000 {
                    let v = s.eval::<rquickjs::Value, _>("({})")?;
                    last = Some(s.keep(v));
                }
                Ok(last)
            })
            .unwrap()
            .unwrap();
        let host = JsHost::new(JsConfig::default()).unwrap();
        let (before, most, held) = host
            .enter("walk", LONG, |s| {
                host.peak.mark();
                let before = host.peak.get();
                let held = s.held_by([vec![&stale]], usize::MAX);
                Ok((before, host.peak.get(), held))
            })
            .unwrap();
        assert_eq!(held.bytes, [0], "{held:?}");
        assert_eq!(most, before, "the walk made {} bytes", most - before);
    }

    /// A host of a 64 MiB limit with all but about `room` bytes of it live,
    /// and how much room that left in the limit's units.
    fn filled(room: usize) -> (JsHost, usize) {
        filled_with(room, JsConfig::default().dispatch_heap_share)
    }

    /// [`filled`], with dispatches held to `share` of the room.
    fn filled_with(room: usize, share: Option<f32>) -> (JsHost, usize) {
        let host = JsHost::new(JsConfig {
            memory_limit: Some(64 * MIB),
            dispatch_heap_share: share,
            ..JsConfig::default()
        })
        .unwrap();
        host.enter("keep", LONG, |s| s.eval::<(), _>("globalThis.kept = []"))
            .unwrap();
        let live = 64 * MIB - room;
        loop {
            host.peak.mark();
            let held = host.peak.get();
            if held >= live {
                host.collect_now();
                host.peak.mark();
                let left = (64 * MIB).saturating_sub(host.peak.get());
                return (host, left);
            }
            let arrays = ((live - held) / (2 * 16 * 1024)).clamp(1, 64);
            let keep =
                format!("for (let i = 0; i < {arrays}; i++) kept.push(new Array(1000).fill(i))");
            host.enter("keep", LONG, |s| s.eval::<(), _>(keep.as_str()))
                .unwrap();
        }
    }

    /// Collections in 20 dispatches like `run`, by QuickJS or by the host.
    fn collections_in_20(host: &JsHost, run: &str, runs_out: bool) -> u64 {
        let ran = || host.peak.triggered().runs + host.collections();
        let before = ran();
        for i in 0..20 {
            let out = host.enter("again", LONG, |s| s.eval::<(), _>(run));
            if runs_out {
                assert!(
                    matches!(out, Err(JsFault::JsOutOfMemory { .. })),
                    "dispatch {i}: {out:?}"
                );
            } else if let Err(fault) = out {
                panic!("dispatch {i}: {fault:?}");
            }
        }
        ran() - before
    }

    /// Collecting ahead of a refusal is for garbage. Where it found none,
    /// like dispatches after it do not each collect the whole heap again:
    /// not those that come near their share and succeed, close to the limit
    /// or far from it, and not those that are refused. Counted past the
    /// collections the same dispatches cost with no share: far from the
    /// limit, QuickJS's own threshold climbs from where the heap began, a
    /// collection at each step, and that is not collecting ahead.
    #[test]
    fn collecting_ahead_of_the_share_stops_where_it_frees_nothing() {
        for (room, part) in [(MIB, 0.7), (6 * MIB, 0.7), (56 * MIB, 0.7)] {
            let (host, left) = filled(room);
            // Objects all the way up: QuickJS only collects as it makes one.
            let piece = (left as f64 * part / 64.0) as usize;
            let run = format!(
                "(() => {{ const held = []; \
                 for (let i = 0; i < 64; i++) held.push({{ bytes: new ArrayBuffer({piece}) }}); \
                 }})()"
            );
            let collected = collections_in_20(&host, &run, false);
            let (unheld, _) = filled_with(room, None);
            let own = collections_in_20(&unheld, &run, false);
            assert!(
                collected.saturating_sub(own) <= 5,
                "{room} bytes of room: {collected} in 20, {own} of them QuickJS's own with no share"
            );
        }
        let (host, _) = filled(256 * 1024);
        let run =
            "(() => { const held = []; for (;;) held.push({ bytes: new ArrayBuffer(4096) }); })()";
        let collected = collections_in_20(&host, run, true);
        assert!(collected <= 5, "refused each time: {collected} in 20");
    }

    #[test]
    fn a_call_is_told_from_a_read() {
        let at = |line: &str, prop| calls(line, line.find('n').unwrap() as u32 + 1, prop);
        assert!(at("x = nothing.foo()", "foo"));
        assert!(at("x = nothing  .  foo  ( 1 )", "foo"));
        assert!(at("x = nothing[\"foo\"]()", "foo"));
        assert!(at("x = nothing[k](1)", "foo"));
        assert!(at("x = nothing.a.foo(2)", "foo"));
        assert!(at("x = nothing(1).foo()", "foo"));
        assert!(!at("x = nothing.foo", "foo"));
        assert!(!at("x = nothing.foo.bar()", "foo"));
        assert!(!at("x = nothing[0]", "0"));
        assert!(!at("x = nothing['bar']()", "foo"));
        assert!(!at("x = nothing.foo", "bar"));
    }

    #[test]
    fn the_member_called_is_found_at_its_column() {
        // The column is that of the text `at` begins.
        let at = |line: &str, at: &str| {
            let col = line.find(at).unwrap() as u32 + 1;
            called_member(line, col).map(|(path, prop)| (path.join("."), prop))
        };
        let some = |path: &str, prop: &str| Some((path.to_owned(), prop.to_owned()));
        assert_eq!(
            at("{ $scope.kid.spawn() }", "spawn"),
            some("$scope.kid", "spawn")
        );
        assert_eq!(at("{ root.obj.a.b(1) }", "b("), some("root.obj.a", "b"));
        assert_eq!(at("{ kid . spawn ( 1 ) }", "1"), some("kid", "spawn"));
        assert_eq!(at("{ kid . spawn (x) }", "x"), some("kid", "spawn"));
        assert_eq!(at("{ kid.spawn  (k(1)) }", "k("), some("kid", "spawn"));
        assert_eq!(at("{ a.f(b.g(1)) }", "g"), some("b", "g"));
        assert_eq!(at("{ kid.spawn () }", "("), some("kid", "spawn"));
        assert_eq!(at("{ spawn() }", "spawn"), some("", "spawn"));
        assert_eq!(at("{ h (1) }", "1"), some("", "h"));
        assert_eq!(at("{ a?.b() }", "b"), None);
        assert_eq!(at("{ f().a.b() }", "b"), None);
        assert_eq!(at("{ x[0].a.b() }", "b"), None);
        assert_eq!(at("{ a.b.c }", "c"), None);
    }

    #[test]
    fn a_local_is_seen_through_to_the_path_it_was_given() {
        let at = |src: &str, local: &str| {
            let lines: Vec<&str> = src.lines().collect();
            let line = lines.len() as u32;
            let col = lines[lines.len() - 1].find("CALL").unwrap() as u32 + 1;
            let text = |n: u32| lines.get(n as usize - 1).map(|l| (*l).to_owned());
            local_alias(&text, "f", line, col, local).map(|p| p.join("."))
        };
        assert_eq!(
            at("function f(a) { var k = a.kid; CALL", "k"),
            Some("a.kid".into())
        );
        assert_eq!(
            at("function f() {\n  const o = root . obj\n  CALL", "o"),
            Some("root.obj".into())
        );
        assert_eq!(
            at("function f() { let k = kid, j = 1; CALL", "k"),
            Some("kid".into())
        );
        assert_eq!(at("function f() { var k = g(); CALL", "k"), None);
        assert_eq!(at("function f() { var k == kid; CALL", "k"), None);
        assert_eq!(at("function f() { var k = kid; k = other; CALL", "k"), None);
        assert_eq!(at("function f() { var kk = kid; CALL", "k"), None);
    }
}
