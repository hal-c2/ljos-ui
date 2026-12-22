//! The animation driver: the engine's runs, stepped by the host's frames.
//!
//! A run starts when an animation does, and moves by the time on the clock
//! the host gives [`advance`], not by the number of frames. While a run
//! goes on, [`next_deadline`] is the next frame, one frame interval after
//! the last (a program sets it, [`set_frame_interval`]); when nothing runs
//! it is `None`, so a still program is woken only by its timers.

use alloc::rc::{Rc, Weak};
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::time::Duration;

use ljos_engine::{Engine, LogLevel, ObjectId, PropIndex, Value, WriteKind};
use ljos_runtime::Time;

use super::timeline::{Defaults, FOREVER, Timed};
use super::types::{Animation, is_managed};

/// What a frame interval is until a program sets one: about 30 frames a
/// second, what a small panel over SPI keeps up with.
pub const DEFAULT_FRAME_INTERVAL: Duration = Duration::from_millis(33);

/// Called when a driven run ends by itself.
pub(crate) type Done = Rc<dyn Fn(&Engine)>;

/// The engine's runs (an engine extension).
#[derive(Default)]
pub(crate) struct Driver {
    pub(crate) registered: Cell<bool>,
    runs: RefCell<Vec<Rc<Run>>>,
    interval: Cell<Option<Duration>>,
    reduced: Cell<bool>,
    /// The frame being stepped: a run started inside it begins with it.
    ticking: Cell<Option<Time>>,
    last_frame: Cell<Option<Time>>,
}

struct Run {
    anim: ObjectId,
    timeline: RefCell<Timed>,
    /// Microseconds of the run so far.
    elapsed: Cell<i64>,
    /// When it was last stepped; `None` until its first frame.
    last: Cell<Option<Time>>,
    paused: Cell<bool>,
    /// Stopped, or replaced: no longer stepped, taken out at the next frame.
    gone: Cell<bool>,
    /// Stopped with `alwaysRunToEnd`: runs to the end of its pass.
    finishing: Cell<bool>,
    /// The loops it was given, for a start while it runs out after a
    /// stop cut them: a second stop and start in the same pass must not
    /// count from what the first start gave it.
    cut: Cell<i64>,
    /// Started again from inside its own step (a handler of what it
    /// wrote), where the timeline is out of reach: the time the start
    /// came at, for [`Timed::loops_again`] once the step is done with it.
    again: Cell<Option<i64>>,
    /// `complete()` came from a handler of what its own step wrote: done
    /// when that step returns.
    want_complete: Cell<bool>,
    /// Reached its end in the step just taken.
    at_end: Cell<bool>,
    /// Started by a Behavior: shows `running`, emits nothing.
    driven: bool,
    /// A transition's run, kept under the item it moves: it shows nothing
    /// on any animation, as a desktop view transition's does not.
    silent: bool,
    done: Option<Done>,
    /// `loops: 0`: as the desktop's, it runs without end and without
    /// effect, and takes no frames.
    inert: bool,
}

fn driver(engine: &Engine) -> Rc<Driver> {
    engine.extension::<Driver>()
}

fn micros(d: Duration) -> i64 {
    i64::try_from(d.as_micros()).map_or(FOREVER, |us| us.min(FOREVER))
}

/// Shows a state on the animation object. Like an animated value, it
/// leaves a binding on the property in place (`running: mouse.pressed`).
fn show(engine: &Engine, anim: ObjectId, prop: PropIndex, v: bool) {
    let _ = engine.write_internal(anim, prop, Value::Bool(v), WriteKind::Host);
}

fn emit(engine: &Engine, anim: ObjectId, signal: &str) {
    let _ = engine.emit_by_name(anim, signal, &[]);
}

impl Driver {
    fn find(&self, anim: ObjectId) -> Option<Rc<Run>> {
        self.runs
            .borrow()
            .iter()
            .find(|r| r.anim == anim && !r.gone.get())
            .cloned()
    }

    /// The run at `i`, with the list let go before the caller goes on: a
    /// `while let` over `runs.borrow()` would hold it through the loop's
    /// body, and a handler that starts a run there would find it taken.
    fn run_at(&self, i: usize) -> Option<Rc<Run>> {
        let runs = self.runs.borrow();
        runs.get(i).cloned()
    }

    fn interval(&self) -> Duration {
        self.interval.get().unwrap_or(DEFAULT_FRAME_INTERVAL)
    }
}

impl Run {
    /// Steps the timeline to `t`. A step asked for from inside one of its
    /// own (a handler of what it wrote) waits for the next frame.
    fn step(&self, engine: &Engine, t: i64) {
        if self.inert {
            return;
        }
        let Ok(mut timeline) = self.timeline.try_borrow_mut() else {
            return;
        };
        if let Some(at) = self.again.take() {
            timeline.loops_again(at, self.cut.get());
        }
        let mut end = timeline.advance(engine, t);
        // A start from a handler of what this step wrote: the end it may
        // have reached is no end any more, and the run goes on to `t`.
        while let Some(at) = self.again.take()
            && !self.gone.get()
        {
            end = timeline.loops_again_after(engine, at, self.cut.get(), t);
        }
        if end {
            self.at_end.set(true);
        }
    }

    /// Gives a run that a stop cut the loops it was given again
    /// ([`Timed::loops_again`]), counted from the pass it is in now; from
    /// inside its own step, once that step is done with the timeline.
    fn loops_again(&self) {
        let at = self.elapsed.get();
        match self.timeline.try_borrow_mut() {
            Ok(mut t) => t.loops_again(at, self.cut.get()),
            Err(_) => self.again.set(Some(at)),
        }
    }
}

/// How long a frame is while something runs.
pub fn set_frame_interval(engine: &Engine, interval: Duration) {
    let interval = interval.max(Duration::from_millis(1));
    driver(engine).interval.set(Some(interval));
}

/// What the person asked of motion: when true, runs started from now on
/// take what moves to its end at once and cut fades short, as on the
/// desktop. A run under way keeps the pace it started with.
pub fn set_reduced_motion(engine: &Engine, reduced: bool) {
    driver(engine).reduced.set(reduced);
}

/// Whether [`set_reduced_motion`] asked for less motion.
pub fn reduced_motion(engine: &Engine) -> bool {
    driver(engine).reduced.get()
}

/// How many runs are under way, paused ones too.
pub fn running_count(engine: &Engine) -> usize {
    driver(engine)
        .runs
        .borrow()
        .iter()
        .filter(|r| !r.gone.get())
        .count()
}

pub(super) fn warn(engine: &Engine, anim: ObjectId, message: &str) {
    let name = engine
        .meta_of(anim)
        .map(|m| m.name.clone())
        .unwrap_or_default();
    engine.log(
        LogLevel::Warning,
        "qml",
        alloc::format!("{name}: {message}"),
    );
}

/// `start()`, or `running` set to true.
pub(crate) fn start(engine: &Engine, anim: ObjectId) {
    let d = driver(engine);
    if is_managed(engine, anim) {
        warn(
            engine,
            anim,
            "setRunning() cannot be used on non-root animation nodes.",
        );
        return;
    }
    if let Some(run) = d.find(anim) {
        if !run.finishing.get() {
            return;
        }
        if run.inert {
            // The stop put it at its end, which is the next frame: started
            // again before that, it has no end, however far the clock
            // moved, so it is not caught up.
            run.finishing.set(false);
            run.at_end.set(false);
            show(engine, anim, Animation::RUNNING.index, true);
            return;
        }
        // Started again while running out after a stop: brought to now
        // first, as it may have reached its end between two frames.
        catch_up(engine, &run);
        if run.gone.get() {
            // It ended in the catch-up, and a handler of that end started
            // it again: that run is the start asked for.
            if d.find(anim).is_some() {
                return;
            }
        } else {
            let loops = run.cut.get();
            // Qt 6.11: a run of one loop begins again from `from`, with
            // `started` and no `stopped` for the run it replaces; one of
            // more loops goes on where it is and has all of them again,
            // counted from the one it is in.
            if loops == 1 {
                run.gone.set(true);
            } else {
                run.finishing.set(false);
                run.loops_again();
                show(engine, anim, Animation::RUNNING.index, true);
                return;
            }
        }
    }
    let defaults = engine
        .with::<Animation, _>(anim, |a| a.on)
        .ok()
        .flatten()
        .map(|(obj, prop)| Defaults {
            obj,
            prop,
            to: None,
        });
    let Some(timeline) = Timed::build(engine, anim, defaults.as_ref(), d.reduced.get()) else {
        return;
    };
    begin(engine, &d, anim, timeline, Mode::Own, None);
}

/// Who a run is for: the animation itself, a Behavior, or a transition
/// run under the item it moves.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Own,
    Driven,
    Silent,
}

fn begin(
    engine: &Engine,
    d: &Rc<Driver>,
    anim: ObjectId,
    timeline: Timed,
    mode: Mode,
    done: Option<Done>,
) {
    let inert = timeline.is_inert();
    let loops = timeline.loops();
    let driven = mode != Mode::Own;
    let silent = mode == Mode::Silent;
    let run = Rc::new(Run {
        anim,
        timeline: RefCell::new(timeline),
        elapsed: Cell::new(0),
        // Inside a frame it begins with that frame, else with the next.
        last: Cell::new(d.ticking.get()),
        paused: Cell::new(false),
        gone: Cell::new(false),
        finishing: Cell::new(false),
        cut: Cell::new(loops),
        again: Cell::new(None),
        want_complete: Cell::new(false),
        at_end: Cell::new(false),
        driven,
        silent,
        done,
        inert,
    });
    // Known to the driver before `running` says so: whoever follows
    // `running` must find the two agree.
    d.runs.borrow_mut().push(run.clone());
    engine.batch(|| {
        if !silent {
            show(engine, anim, Animation::RUNNING.index, true);
        }
        if !driven {
            emit(engine, anim, "started");
        }
        // The first moment: `from` values, and whatever takes no time.
        run.step(engine, 0);
    });
    if run.at_end.get() && !run.gone.get() {
        finish(engine, &run);
    }
    if !run.gone.get() {
        engine.request_wake();
    }
}

/// The run reached its end.
fn finish(engine: &Engine, run: &Rc<Run>) {
    let anim = run.anim;
    run.gone.set(true);
    if run.paused.replace(false) {
        show(engine, anim, Animation::PAUSED.index, false);
    }
    if run.driven {
        if !run.silent {
            show(engine, anim, Animation::RUNNING.index, false);
        }
        if let Some(done) = &run.done {
            done(engine);
        }
        return;
    }
    if run.finishing.get() {
        emit(engine, anim, "stopped");
    } else if engine
        .untrack(|| engine.read(anim, Animation::ALWAYS_RUN_TO_END.index))
        .to_boolean()
    {
        // Qt 6.11: one that always runs to its end shows `running` false
        // before `stopped` when it gets there; any other after.
        show(engine, anim, Animation::RUNNING.index, false);
        emit(engine, anim, "stopped");
    } else {
        engine.batch(|| {
            show(engine, anim, Animation::RUNNING.index, false);
            emit(engine, anim, "stopped");
        });
    }
    emit(engine, anim, "finished");
}

/// Brings a run to the present before something is done to it between
/// two frames: a run is stopped or paused where it is now, not where the
/// last frame left it.
fn catch_up(engine: &Engine, run: &Rc<Run>) {
    if run.paused.get() || run.gone.get() {
        return;
    }
    let now = engine.now();
    let Some(last) = run.last.get() else {
        return;
    };
    if now <= last {
        return;
    }
    let t = run
        .elapsed
        .get()
        .saturating_add(micros(now.saturating_since(last)));
    run.elapsed.set(t);
    run.last.set(Some(now));
    run.step(engine, t);
    if run.want_complete.take() {
        complete(engine, run.anim);
    } else if run.at_end.get() {
        finish(engine, run);
    }
}

/// `stop()`, or `running` set to false.
pub(crate) fn stop(engine: &Engine, anim: ObjectId) {
    let d = driver(engine);
    let Some(run) = d.find(anim) else {
        return;
    };
    if run.driven || run.finishing.get() {
        return;
    }
    catch_up(engine, &run);
    if run.gone.get() {
        return;
    }
    if run.paused.replace(false) {
        run.last.set(d.ticking.get());
        show(engine, anim, Animation::PAUSED.index, false);
    }
    let to_end = engine
        .untrack(|| engine.read(anim, Animation::ALWAYS_RUN_TO_END.index))
        .to_boolean();
    if to_end && run.inert {
        // Its end is now: the next frame finishes it.
        run.finishing.set(true);
        run.at_end.set(true);
        show(engine, anim, Animation::RUNNING.index, false);
        engine.request_wake();
        return;
    }
    // The timeline is let go before `running` shows false: a handler of
    // that which starts it again gives it its loops back at once.
    let cut = to_end
        && run
            .timeline
            .try_borrow_mut()
            .map(|mut timeline| timeline.end_after_pass(run.elapsed.get()))
            .is_ok();
    if cut {
        run.finishing.set(true);
        show(engine, anim, Animation::RUNNING.index, false);
        engine.request_wake();
        return;
    }
    run.gone.set(true);
    let endless = run.timeline.try_borrow().is_ok_and(|t| t.is_endless());
    if endless {
        // Qt reports an animation without end as finished when stopped.
        emit(engine, anim, "finished");
    }
    engine.batch(|| {
        show(engine, anim, Animation::RUNNING.index, false);
        emit(engine, anim, "stopped");
    });
}

/// `pause()`, `resume()`, or `paused` set.
pub(crate) fn set_paused(engine: &Engine, anim: ObjectId, want: bool) {
    let d = driver(engine);
    let Some(run) = d.find(anim).filter(|r| !r.driven) else {
        if want {
            warn(
                engine,
                anim,
                "setPaused() cannot be used when animation isn't running.",
            );
        }
        return;
    };
    if want == run.paused.get() {
        return;
    }
    if want {
        catch_up(engine, &run);
        if run.gone.get() {
            return;
        }
        run.paused.set(true);
        show(engine, anim, Animation::PAUSED.index, true);
    } else {
        run.paused.set(false);
        // Goes on from the frame it is resumed in.
        run.last.set(d.ticking.get());
        show(engine, anim, Animation::PAUSED.index, false);
        engine.request_wake();
    }
}

/// `complete()`: at its end at once; one without end at the end of the
/// pass it is in.
pub(crate) fn complete(engine: &Engine, anim: ObjectId) {
    let d = driver(engine);
    let Some(run) = d.find(anim).filter(|r| !r.driven) else {
        return;
    };
    let Ok(mut timeline) = run.timeline.try_borrow_mut() else {
        // From a handler of what its own step wrote: when that returns.
        run.want_complete.set(true);
        return;
    };
    let end = if timeline.is_endless() {
        let end = timeline.end_of_pass(run.elapsed.get());
        timeline.end_after_pass(run.elapsed.get());
        end
    } else {
        timeline.total()
    };
    drop(timeline);
    run.elapsed.set(end);
    run.step(engine, end);
    if !run.gone.get() {
        finish(engine, &run);
    }
}

pub(crate) fn is_running(engine: &Engine, anim: ObjectId) -> bool {
    driver(engine)
        .find(anim)
        .is_some_and(|r| !r.finishing.get())
}

pub(crate) fn is_paused(engine: &Engine, anim: ObjectId) -> bool {
    driver(engine).find(anim).is_some_and(|r| r.paused.get())
}

/// Whether a run of `anim` is under way.
pub(crate) fn has_run(engine: &Engine, anim: ObjectId) -> bool {
    driver(engine).find(anim).is_some()
}

/// Starts `anim` for a Behavior: towards `defaults.to` from where the
/// property is. It shows `running` but emits nothing, and replaces a run
/// of it under way. An animation that moves something else runs as well,
/// as on the desktop: whether the Behavior holds its property back is
/// [`moves`]'s to say, not whether its animation runs.
pub(crate) fn start_driven(
    engine: &Engine,
    anim: ObjectId,
    defaults: &Defaults,
    done: Option<Done>,
) {
    let d = driver(engine);
    let Some(timeline) = Timed::build(engine, anim, Some(defaults), d.reduced.get()) else {
        return;
    };
    if let Some(old) = d.find(anim) {
        old.gone.set(true);
    }
    begin(engine, &d, anim, timeline, Mode::Driven, done);
}

/// Runs a transition's `timeline` under `key`, the item it moves, as the
/// desktop's `start_timeline`: it replaces a run under `key` under way,
/// shows nothing on any animation, and calls `done` when it ends by
/// itself.
pub(crate) fn start_timeline(engine: &Engine, key: ObjectId, timeline: Timed, done: Option<Done>) {
    let d = driver(engine);
    if let Some(old) = d.find(key) {
        old.gone.set(true);
    }
    begin(engine, &d, key, timeline, Mode::Silent, done);
}

/// Whether `anim` would move the property `defaults` names.
pub(crate) fn moves(engine: &Engine, anim: ObjectId, defaults: &Defaults) -> bool {
    Timed::build(engine, anim, Some(defaults), false).is_some_and(|t| t.touches(engine, defaults))
}

/// Stops a Behavior's run where it is.
pub(crate) fn stop_driven(engine: &Engine, anim: ObjectId) {
    if forget_driven(engine, anim) {
        show(engine, anim, Animation::RUNNING.index, false);
    }
}

/// Ends a Behavior's run without writing anything, for where nothing may
/// be written (inside a binding). True if there was one; the caller owes
/// the animation its `running: false`.
pub(crate) fn forget_driven(engine: &Engine, anim: ObjectId) -> bool {
    match driver(engine).find(anim) {
        Some(run) if run.driven => {
            run.gone.set(true);
            true
        }
        _ => false,
    }
}

/// One run as it was when it was asked for: what started it can end it
/// later, and leave alone a run started on the same key since.
#[derive(Debug)]
pub(crate) struct RunRef(Weak<Run>);

/// The run under way on `key`, to end later with [`RunRef::forget`].
pub(crate) fn run_of(engine: &Engine, key: ObjectId) -> Option<RunRef> {
    driver(engine)
        .find(key)
        .map(|run| RunRef(Rc::downgrade(&run)))
}

impl RunRef {
    /// Ends the run where it is, unless it ended already. True when it was
    /// under way.
    pub(crate) fn forget(&self) -> bool {
        match self.0.upgrade() {
            Some(run) if !run.gone.get() => {
                run.gone.set(true);
                true
            }
            _ => false,
        }
    }
}

/// `running: false` for an animation whose run [`forget_driven`] ended,
/// unless another began since.
pub(crate) fn settle_driven(engine: &Engine, anim: ObjectId) {
    if !has_run(engine, anim) {
        show(engine, anim, Animation::RUNNING.index, false);
    }
}

/// Steps every run to `now`: one frame.
pub fn advance(engine: &Engine, now: Time) {
    let d = driver(engine);
    d.runs.borrow_mut().retain(|r| !r.gone.get());
    d.last_frame.set(Some(now));
    if d.runs.borrow().is_empty() {
        return;
    }
    d.ticking.set(Some(now));
    // One batch: what follows several animated values is worked out once
    // per frame. By index: a handler may start a run, which goes at the
    // end and begins with this frame.
    engine.batch(|| {
        let mut i = 0;
        while let Some(run) = d.run_at(i) {
            i += 1;
            if run.gone.get() || run.paused.get() {
                continue;
            }
            if !engine.is_alive(run.anim) {
                run.gone.set(true);
                continue;
            }
            // A frozen object's run stands still with its clock.
            if engine.is_frozen(run.anim) {
                continue;
            }
            let t = match run.last.replace(Some(now)) {
                Some(last) => run
                    .elapsed
                    .get()
                    .saturating_add(micros(now.saturating_since(last))),
                None => run.elapsed.get(),
            };
            run.elapsed.set(t);
            run.step(engine, t);
        }
    });
    let mut i = 0;
    while let Some(run) = d.run_at(i) {
        i += 1;
        if run.at_end.get() && !run.gone.get() {
            finish(engine, &run);
        }
    }
    d.ticking.set(None);
}

/// When [`advance`] must next run: the next frame while a run goes on,
/// `None` when none does.
pub fn next_deadline(engine: &Engine) -> Option<Time> {
    let d = driver(engine);
    let any = d.runs.borrow().iter().any(|r| {
        !r.gone.get()
            && !r.paused.get()
            && !(r.inert && !r.at_end.get())
            && !engine.is_frozen(r.anim)
    });
    if !any {
        return None;
    }
    Some(
        d.last_frame
            .get()
            .map_or(Time::ZERO, |t| t.saturating_add(d.interval())),
    )
}
