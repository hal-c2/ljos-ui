//! The animation driver: what is running, and when a frame is next needed
//! for it (ARCHITECTURE §7.2 step 5, §8.1, §8.2).
//!
//! There is one [`Driver`] per engine. A started animation becomes a
//! [`Run`]: its [`Timed`] timeline and the time it has been going. The
//! scene calls [`tick`] once per frame with the frame's time; every run is
//! then brought to that moment. Time comes from nowhere else, so a test
//! (or the BDD clock) that hands out frame times decides what an animation
//! shows.
//!
//! After the frame the scene asks [`next_wake`]. A run whose values show
//! asks for the next frame tick. A run that is between two moving parts, or
//! that moves only what nobody sees, asks for one wake at the moment
//! something happens (a part begins, a script is due, it ends). A paused
//! run and an endless run nobody sees ask for nothing. With no runs the
//! answer is `None`: nothing polls.
//!
//! A run that only moves numbers of its own that nothing observes (no
//! binding, handler, painter or watch) rests: it is not stepped, and each
//! property it moves is kept by the driver ([`Engine::keep_on_read`]), so
//! a read finds where it would be by then. It wakes, and steps with the
//! frames again, when something comes to observe one of them, when one is
//! given a value of its own, and at its end, which a finite run asks one
//! wake for.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use ljos_engine::{Engine, Kept, ObjectId, PropIndex, Value};

use super::AnimationPace;
use ljos_reactive::WriteKind;
use ljos_runtime::{FrameScheduler, Time, TimerId, TimerKind};
use rustc_hash::FxHashMap;

use super::timeline::{Ctx, Defaults, FOREVER, Timed, warn};
use super::types::{Animation, is_managed};

/// Called when a driven run ends by itself.
pub(crate) type Done = Rc<dyn Fn(&Engine)>;

#[derive(Default)]
pub(crate) struct Driver {
    /// In the order they started, which is the order they advance in.
    /// A removed run stays, cancelled, until [`Driver::compact`]: a
    /// restart or an end then costs the same however many runs there are.
    runs: RefCell<Vec<Rc<Run>>>,
    /// Some of `runs` are cancelled.
    stale: Cell<bool>,
    by_anim: RefCell<FxHashMap<ObjectId, Rc<Run>>>,
    /// Turns "a frame per tick" and "a wake at this moment" into one time.
    sched: RefCell<FrameScheduler>,
    /// The wake asked for by the runs that need no frames.
    boundary: Cell<Option<TimerId>>,
    /// The last frame's time and the engine clock's time then: what "now"
    /// is between frames is worked out from the two.
    last_frame: Cell<Option<(Time, Time)>>,
    /// The frame time, while [`tick`] runs.
    ticking: Cell<Option<Time>>,
    /// [`super::register`] ran.
    pub(crate) registered: Cell<bool>,
    /// What [`later`] was given, until the next frame.
    later: RefCell<Vec<Deferred>>,
    /// The `FrameAnimation`s that run and are not paused, and the
    /// `AnimationController`s that run on to an end, in the order they
    /// started: each wants every frame, unless it is in `wants`.
    frames: RefCell<Vec<ObjectId>>,
    /// What says, for the `FrameAnimation`s given to
    /// [`frames_only_while`], whether they want the next frame.
    wants: RefCell<FxHashMap<ObjectId, Wants>>,
    /// A frame is asked for in which the resting runs look again whether
    /// anything observes what they move ([`look_again`]).
    looking: Cell<bool>,
    /// Resting runs are being brought to the present for a read.
    keeping: Cell<bool>,
}

/// Something to do in the next frame.
type Deferred = Box<dyn FnOnce(&Engine)>;

/// Whether a `FrameAnimation` wants the next frame; see
/// [`frames_only_while`].
type Wants = Rc<dyn Fn(&Engine) -> bool>;

struct Run {
    anim: ObjectId,
    /// Taken out while it advances: a script in it may come back here.
    /// Boxed, as taking it out and putting it back is every frame's.
    timeline: RefCell<Option<Box<Timed>>>,
    /// Microseconds it has been going, pauses left out.
    elapsed: Cell<i64>,
    /// The frame time `elapsed` is of. `None`: it begins with the next
    /// frame.
    last: Cell<Option<Time>>,
    paused: Cell<bool>,
    /// Stopped or ended: nothing more of it may happen.
    cancelled: Cell<bool>,
    /// `stop()` with `alwaysRunToEnd`: `running` is false already.
    finishing: Cell<bool>,
    /// The loops it was given, for a start while it runs out after a
    /// stop cut them: a second stop and start in the same pass must not
    /// count from what the first start gave it.
    cut: Cell<i64>,
    /// Started again while its timeline was out of reach (taken out by
    /// the step one of its scripts runs in): the time the start came at,
    /// for [`Timed::loops_again`] once the step has it back.
    again: Cell<Option<i64>>,
    /// `complete()` came from one of its own scripts.
    want_complete: Cell<bool>,
    /// `stop()` on the way emits `finished` too.
    finishes_when_stopped: bool,
    /// It rests ([`rest`]): no frame steps it, and the properties it moves
    /// are kept on read.
    resting: Cell<bool>,
    /// Whether its timeline may rest at all ([`Timed::may_rest`]), asked
    /// once.
    may_rest: Cell<Option<bool>>,
    /// While it rests, the properties it moves.
    kept: RefCell<Vec<(ObjectId, PropIndex)>>,
    /// Something else runs it (a `Behavior`; later a `Transition`): it
    /// shows `running` and emits nothing.
    driven: bool,
    /// A driven run of something that is no animation (the animations of a
    /// transition between states, under the transition): it has no
    /// `running` of its own to show.
    silent: bool,
    /// `loops: 0`: it runs without end and without effect, and a stop
    /// with `alwaysRunToEnd` ends it with the next frame, not at a time.
    inert: bool,
    done: Option<Done>,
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
        self.by_anim.borrow().get(&anim).cloned()
    }

    fn add(&self, run: &Rc<Run>) {
        self.runs.borrow_mut().push(Rc::clone(run));
        self.by_anim.borrow_mut().insert(run.anim, Rc::clone(run));
    }

    /// Ends `run`. What its Animators show is written now: where they got
    /// to, as Qt does.
    fn remove(&self, engine: &Engine, run: &Rc<Run>) {
        // What it moves holds where it got to, and is kept no longer. A
        // resting run got further than it wrote: an interrupted or
        // replaced one (`forget_driven`, a new start) has had no
        // `catch_up`, and once the keeper is gone a read sees what is held.
        if run.resting.get() {
            bring_quietly(engine, self, run);
        }
        wake(engine, self, run);
        run.cancelled.set(true);
        // Inside its own step (a script that stops it) the timeline is out:
        // the step releases it when it puts it back.
        if let Ok(mut t) = run.timeline.try_borrow_mut()
            && let Some(t) = t.as_mut()
        {
            t.release(engine);
        }
        self.stale.set(true);
        let mut by_anim = self.by_anim.borrow_mut();
        if by_anim.get(&run.anim).is_some_and(|r| Rc::ptr_eq(r, run)) {
            by_anim.remove(&run.anim);
        }
    }

    /// Drops the cancelled runs; each is passed over until then.
    fn compact(&self) {
        if self.stale.replace(false) {
            self.runs.borrow_mut().retain(|r| !r.cancelled.get());
        }
    }

    /// The frame clock's time now, as far as it is known.
    fn now(&self, engine: &Engine) -> Option<Time> {
        self.ticking.get().or_else(|| {
            self.last_frame
                .get()
                .map(|(frame, clock)| frame + engine.now().saturating_since(clock))
        })
    }
}

impl Run {
    /// Brings the timeline to `t`. A resting run wakes first: what it
    /// writes from here on is heard.
    fn step(&self, engine: &Engine, t: i64) {
        if self.resting.get() {
            wake(engine, &driver(engine), self);
        }
        self.step_with(engine, t, false);
    }

    /// Brings the timeline to `t`; `quiet`: for a read, telling nobody.
    fn step_with(&self, engine: &Engine, t: i64, quiet: bool) {
        let Some(mut timeline) = self.timeline.borrow_mut().take() else {
            return;
        };
        let cx = Ctx {
            engine,
            cancelled: &self.cancelled,
            by_hand: false,
            quiet,
            calm: None,
        };
        // A start that came while something else had the timeline.
        if let Some(at) = self.again.take() {
            timeline.loops_again(at, self.cut.get());
        }
        timeline.advance(t, &cx);
        // One that came from inside this advance: the end it may have
        // reached is no end any more, and the run goes on to `t`.
        while let Some(at) = self.again.take()
            && !self.cancelled.get()
        {
            timeline.loops_again_after(at, self.cut.get(), t, &cx);
        }
        if self.cancelled.get() {
            timeline.release(engine);
        }
        *self.timeline.borrow_mut() = Some(timeline);
    }

    /// Gives a run that a stop cut the loops it was given again
    /// ([`Timed::loops_again`]), counted from the pass it is in now. A
    /// start from inside its own step finds the timeline taken out: the
    /// step gives them when it has it back, before it says whether the
    /// run ended.
    fn loops_again(&self) {
        let at = self.elapsed.get();
        if let Ok(mut t) = self.timeline.try_borrow_mut()
            && let Some(t) = t.as_mut()
        {
            t.loops_again(at, self.cut.get());
        } else {
            self.again.set(Some(at));
        }
    }

    /// Whether reduced motion retimes it: not a run without end, nor one
    /// that keeps time.
    fn follows_motion(&self, engine: &Engine, timeline: &Timed) -> bool {
        !timeline.is_endless()
            && !engine
                .with::<Animation, _>(self.anim, |a| a.way.keeps_time)
                .unwrap_or(false)
    }

    fn is_done(&self) -> bool {
        self.timeline
            .borrow()
            .as_deref()
            .is_some_and(Timed::is_done)
    }

    /// Times the run for reduced motion when the system asks for it, and
    /// by its own durations when it no longer does, from where it is
    /// (ARCHITECTURE §14, [`Timed::retime`]). A run without end keeps its
    /// pace: it says that something is still busy, and frozen it would
    /// say nothing. So does one that keeps time ([`Way::keeps_time`](super::types::Way::keeps_time)).
    fn follow_motion(&self, engine: &Engine, calm: bool) {
        let Ok(mut timeline) = self.timeline.try_borrow_mut() else {
            return;
        };
        let Some(timeline) = timeline.as_mut() else {
            return;
        };
        if timeline.calm() != calm && self.follows_motion(engine, timeline) {
            let at = timeline.retime(engine, calm, self.elapsed.get());
            self.elapsed.set(at);
        }
    }
}

/// `start()`, or `running` set to true.
pub(crate) fn start(engine: &Engine, anim: ObjectId) {
    let d = driver(engine);
    if is_managed(engine, anim) {
        warn(
            engine,
            anim,
            format_args!("setRunning() cannot be used on non-root animation nodes."),
        );
        return;
    }
    let mut found = d.find(anim);
    if let Some(run) = found.take_if(|run| run.want_complete.get()) {
        // Completed by one of its own scripts: Qt's is over by the time
        // `complete()` returns, so this is a new run.
        finish(engine, &d, &run);
        if d.find(anim).is_some() {
            return;
        }
    }
    if let Some(run) = found {
        if !run.finishing.get() {
            return;
        }
        if run.inert {
            // Its end is the next frame: started again before that, it
            // runs on however far the clock moved, so it is not caught up.
            run.loops_again();
            run.finishing.set(false);
            show(engine, anim, Animation::RUNNING.index, true);
            return;
        }
        // Started again while running out after a stop: brought to now
        // first, as it may have reached its end between two frames.
        catch_up(engine, &d, &run);
        if run.cancelled.get() {
            // It ended in the catch-up, and a handler of that end started
            // it again: that run is the start asked for.
            if d.find(anim)
                .is_some_and(|r| !Rc::ptr_eq(&r, &run) && !r.cancelled.get())
            {
                return;
            }
        } else {
            let loops = run.cut.get();
            // Qt 6.11: a run of one loop begins again from `from`, with
            // `started` and no `stopped` for the run it replaces; one of
            // more loops goes on where it is and has all of them again,
            // counted from the one it is in.
            if loops == 1 {
                d.remove(engine, &run);
            } else {
                run.loops_again();
                run.finishing.set(false);
                show(engine, anim, Animation::RUNNING.index, true);
                return;
            }
        }
    }
    let defaults = engine
        .with::<Animation, _>(anim, |a| (a.on, a.way.default_on))
        .ok()
        .and_then(|(on, default_on)| on.or_else(|| default_on?(engine, anim)))
        .map(|(obj, prop)| Defaults {
            obj,
            prop,
            to: None,
            place: None,
            aimed: None,
        });
    begin(engine, &d, anim, defaults.as_ref(), false, None);
}

/// Starts `anim` for something that runs it itself: it shows `running`
/// but emits no `started`, `stopped` or `finished`, and `done` is called
/// when it ends by itself. A run of it that is under way is replaced
/// without `running` changing.
pub(crate) fn start_driven(
    engine: &Engine,
    anim: ObjectId,
    defaults: &Defaults,
    done: Option<Done>,
) {
    let d = driver(engine);
    let reused = engine.batch(|| {
        let old = d.find(anim)?;
        // A Behavior given value after value between two frames: the
        // timeline the run has is the one a build would make, unless the
        // animation was changed since.
        let live = old.driven
            && !old.silent
            && !old.cancelled.get()
            && !old.finishing.get()
            && !old.paused.get();
        let reused = live
            .then(|| old.timeline.try_borrow_mut().ok())
            .flatten()
            .and_then(|mut t| {
                let fits = t
                    .as_mut()
                    .is_some_and(|t| t.restart_towards(engine, anim, defaults));
                if fits { t.take() } else { None }
            });
        d.remove(engine, &old);
        reused
    });
    // Outside the batch: a run that is over in its first step (reduced
    // motion, no duration) calls `done` with what it wrote already heard,
    // as one that ends in a frame does.
    match reused {
        // `running` shows true already.
        Some(timeline) => launch(engine, &d, anim, *timeline, true, done, false),
        None => begin(engine, &d, anim, Some(defaults), true, done),
    }
}

/// Ends a driven run where it is.
pub(crate) fn stop_driven(engine: &Engine, anim: ObjectId) {
    if forget_driven(engine, anim) {
        show(engine, anim, Animation::RUNNING.index, false);
    }
}

/// Ends a driven run without touching a property, for where nothing may
/// be written. True if there was one; the caller owes the animation its
/// `running: false` ([`stop_driven`] does both).
pub(crate) fn forget_driven(engine: &Engine, anim: ObjectId) -> bool {
    let d = driver(engine);
    match d.find(anim) {
        Some(run) if run.driven => {
            d.remove(engine, &run);
            true
        }
        _ => false,
    }
}

/// The driven run under `key` moves `prop` of `obj` no more, and goes on
/// with the rest ([`Timed::let_go`]). False when it has nothing else to
/// move, there is no such run, or it is in the middle of a step.
pub(crate) fn let_go(engine: &Engine, key: ObjectId, obj: ObjectId, prop: PropIndex) -> bool {
    let d = driver(engine);
    let Some(run) = d.find(key).filter(|run| run.driven) else {
        return false;
    };
    // A resting run keeps what it moves on read.
    if run.resting.get() {
        bring_quietly(engine, &d, &run);
        wake(engine, &d, &run);
    }
    let Ok(mut timeline) = run.timeline.try_borrow_mut() else {
        return false;
    };
    let Some(timeline) = timeline.as_mut() else {
        return false;
    };
    timeline.let_go(engine, obj, prop);
    let mut left = Vec::new();
    timeline.moved(&mut left);
    !left.is_empty()
}

/// One run as it was when it was asked for: what started it can end it
/// later, and leave alone a run started on the same key since.
pub(crate) struct RunRef(std::rc::Weak<Run>);

impl std::fmt::Debug for RunRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("RunRef")
            .field(&self.0.upgrade().map(|run| run.anim))
            .finish()
    }
}

/// The run under way on `key`, to end later with [`RunRef::forget`].
pub(crate) fn run_of(engine: &Engine, key: ObjectId) -> Option<RunRef> {
    driver(engine)
        .find(key)
        .map(|run| RunRef(Rc::downgrade(&run)))
}

impl RunRef {
    /// Ends the driven run where it is, as [`forget_driven`] does, unless
    /// it ended or another took its key since. True when it was under way.
    pub(crate) fn forget(&self, engine: &Engine) -> bool {
        let Some(run) = self.0.upgrade() else {
            return false;
        };
        let d = driver(engine);
        match d.find(run.anim) {
            Some(now) if Rc::ptr_eq(&now, &run) && run.driven => {
                d.remove(engine, &run);
                true
            }
            _ => false,
        }
    }
}

/// Runs a timeline built elsewhere under `key`, which need not be an
/// animation: nothing is shown on it and nothing is emitted. `done` is
/// called when the timeline ends by itself, which may be before this
/// returns. A run under `key` that is under way is replaced; end one with
/// [`forget_driven`].
pub(crate) fn start_timeline(engine: &Engine, key: ObjectId, timeline: Timed, done: Option<Done>) {
    let d = driver(engine);
    if let Some(old) = d.find(key) {
        d.remove(engine, &old);
    }
    let loops = timeline.loops();
    let run = Rc::new(Run {
        anim: key,
        finishes_when_stopped: false,
        timeline: RefCell::new(Some(Box::new(timeline))),
        elapsed: Cell::new(0),
        last: Cell::new(d.ticking.get()),
        paused: Cell::new(false),
        cancelled: Cell::new(false),
        finishing: Cell::new(false),
        cut: Cell::new(loops),
        again: Cell::new(None),
        want_complete: Cell::new(false),
        driven: true,
        silent: true,
        inert: false,
        done,
        resting: Cell::new(false),
        may_rest: Cell::new(None),
        kept: RefCell::new(Vec::new()),
    });
    d.add(&run);
    run.follow_motion(engine, crate::system_prefs::reduced_motion_now(engine));
    engine.batch(|| run.step(engine, 0));
    settle(engine, &d, &run);
    if !run.cancelled.get() {
        engine.request_wake();
    }
}

/// The frame clock's time now; `None` before the first frame.
pub(crate) fn frame_now(engine: &Engine) -> Option<Time> {
    driver(engine).now(engine)
}

/// `me` is triggered from the next frame on.
pub(crate) fn add_frames(engine: &Engine, me: ObjectId) {
    let d = driver(engine);
    let mut frames = d.frames.borrow_mut();
    if !frames.contains(&me) {
        frames.push(me);
        engine.request_wake();
    }
}

pub(crate) fn remove_frames(engine: &Engine, me: ObjectId) {
    driver(engine).frames.borrow_mut().retain(|f| *f != me);
}

pub(crate) fn has_frames(engine: &Engine, me: ObjectId) -> bool {
    driver(engine).frames.borrow().contains(&me)
}

/// From now on the `FrameAnimation` `me` asks for a frame only while
/// `wants` says so. Running, it is still triggered on every frame that
/// comes, with the time since the one before: a clock whose work nobody
/// sees for now rides along with the frames others ask for, and is where
/// its time says when it is seen again.
pub fn frames_only_while(engine: &Engine, me: ObjectId, wants: impl Fn(&Engine) -> bool + 'static) {
    let d = driver(engine);
    let mut all = d.wants.borrow_mut();
    all.retain(|o, _| engine.is_alive(*o));
    all.insert(me, Rc::new(wants));
}

/// Whether a `FrameAnimation` wants the next frame.
fn frames_want(engine: &Engine, d: &Driver) -> bool {
    let asked: Vec<Wants> = {
        let frames = d.frames.borrow();
        let wants = d.wants.borrow();
        let mut asked = Vec::new();
        for f in frames.iter() {
            if !engine.is_alive(*f) || engine.is_frozen(*f) {
                continue;
            }
            match wants.get(f) {
                None => return true,
                Some(w) => asked.push(Rc::clone(w)),
            }
        }
        asked
    };
    // Asked unborrowed: what decides reads the engine.
    asked.iter().any(|w| engine.untrack(|| w(engine)))
}

/// Calls `f` at the start of the next frame, and asks for that frame.
/// For what must not happen before the code that caused it has returned.
pub(crate) fn later(engine: &Engine, f: Box<dyn FnOnce(&Engine)>) {
    driver(engine).later.borrow_mut().push(f);
    engine.request_wake();
}

/// Shows `running: false` on an animation whose driven run was forgotten,
/// unless it runs again by now.
pub(crate) fn settle_driven(engine: &Engine, anim: ObjectId) {
    if !has_run(engine, anim) {
        show(engine, anim, Animation::RUNNING.index, false);
    }
}

/// Whether a run of `anim` exists, driven or not.
pub(crate) fn has_run(engine: &Engine, anim: ObjectId) -> bool {
    driver(engine).find(anim).is_some()
}

fn begin(
    engine: &Engine,
    d: &Rc<Driver>,
    anim: ObjectId,
    defaults: Option<&Defaults>,
    driven: bool,
    done: Option<Done>,
) {
    let timeline = Timed::build(engine, anim, defaults);
    launch(engine, d, anim, timeline, driven, done, true);
}

/// Runs `timeline`, built for `anim`, from its beginning.
/// `show_running`: `running` does not show true yet.
fn launch(
    engine: &Engine,
    d: &Rc<Driver>,
    anim: ObjectId,
    mut timeline: Timed,
    driven: bool,
    done: Option<Done>,
    show_running: bool,
) {
    let inert = timeline.loops() == 0;
    if inert {
        // Qt runs such an animation without end and without effect.
        timeline = Timed::inert();
    }
    let loops = timeline.loops();
    let run = Rc::new(Run {
        anim,
        finishes_when_stopped: timeline.finishes_when_stopped(),
        timeline: RefCell::new(Some(Box::new(timeline))),
        elapsed: Cell::new(0),
        // Inside a frame it begins with that frame, else with the next.
        last: Cell::new(d.ticking.get()),
        paused: Cell::new(false),
        cancelled: Cell::new(false),
        finishing: Cell::new(false),
        cut: Cell::new(loops),
        again: Cell::new(None),
        want_complete: Cell::new(false),
        driven,
        silent: false,
        inert,
        done,
        resting: Cell::new(false),
        may_rest: Cell::new(None),
        kept: RefCell::new(Vec::new()),
    });
    // Known to the driver before `running` says so: whoever follows
    // `running` must find the two agree.
    d.add(&run);
    engine.batch(|| {
        if show_running {
            show(engine, anim, Animation::RUNNING.index, true);
        }
        if !driven {
            emit(engine, anim, "started");
        }
        run.follow_motion(engine, crate::system_prefs::reduced_motion_now(engine));
        // The first moment: `from` values, and whatever takes no time.
        run.step(engine, 0);
    });
    settle(engine, d, &run);
    rest(engine, &run);
    if !run.cancelled.get() {
        engine.request_wake();
    }
}

/// Puts `run` to rest when nothing but a read sees what it moves: from
/// then on it is not stepped, and each of those properties is kept on
/// read ([`keep`]).
fn rest(engine: &Engine, run: &Rc<Run>) {
    if run.resting.get()
        || run.cancelled.get()
        || run.paused.get()
        || run.finishing.get()
        || engine.is_frozen(run.anim)
    {
        return;
    }
    let slots = {
        let Ok(timeline) = run.timeline.try_borrow() else {
            return;
        };
        let Some(timeline) = timeline.as_deref() else {
            return;
        };
        let may = run.may_rest.get().unwrap_or_else(|| {
            let may = timeline.may_rest();
            run.may_rest.set(Some(may));
            may
        });
        if !may || timeline.is_done() || !timeline.unwatched(engine) {
            return;
        }
        let mut slots = Vec::new();
        timeline.slots(&mut slots);
        slots
    };
    for (obj, prop) in &slots {
        let _ = engine.keep_on_read(*obj, *prop, keep);
    }
    *run.kept.borrow_mut() = slots;
    run.resting.set(true);
}

/// Ends the rest of `run`: it steps with the frames again and writes as
/// it goes. A resting run that moves one of the same properties wakes
/// with it, as the property is kept no longer.
fn wake(engine: &Engine, d: &Driver, run: &Run) {
    if !run.resting.replace(false) {
        return;
    }
    let kept = std::mem::take(&mut *run.kept.borrow_mut());
    for (obj, prop) in &kept {
        engine.stop_keeping(*obj, *prop);
    }
    let sharing: Vec<Rc<Run>> = d
        .runs
        .borrow()
        .iter()
        .filter(|r| r.resting.get() && r.kept.borrow().iter().any(|k| kept.contains(k)))
        .cloned()
        .collect();
    for r in sharing {
        wake(engine, d, &r);
    }
    engine.request_wake();
}

/// The resting runs that move `prop` of `obj`, in the order they started.
fn resting_on(d: &Driver, obj: ObjectId, prop: PropIndex) -> Vec<Rc<Run>> {
    d.runs
        .borrow()
        .iter()
        .filter(|r| r.resting.get() && r.kept.borrow().contains(&(obj, prop)))
        .cloned()
        .collect()
}

/// The keeper of what resting runs move ([`Engine::keep_on_read`]).
fn keep(engine: &Engine, obj: ObjectId, prop: PropIndex, kept: Kept) {
    let d = driver(engine);
    match kept {
        Kept::Read => {
            // A run brought to the present may read what another of its
            // properties holds: that is where it is already.
            if d.keeping.replace(true) {
                return;
            }
            for run in resting_on(&d, obj, prop) {
                bring_quietly(engine, &d, &run);
            }
            d.keeping.set(false);
        }
        Kept::Observed => look_again(engine, &d),
        Kept::Given => {
            // Brought to now first: a Behavior's retarget starts the next
            // run from what the property holds.
            for run in resting_on(&d, obj, prop) {
                bring_quietly(engine, &d, &run);
                wake(engine, &d, &run);
            }
        }
    }
}

/// Brings a resting run to the present for a read, telling nobody. Its
/// end, and what it emits then, is the wake's at that moment.
fn bring_quietly(engine: &Engine, d: &Driver, run: &Run) {
    if run.paused.get() || run.cancelled.get() || engine.is_frozen(run.anim) {
        return;
    }
    let (Some(now), Some(last)) = (d.now(engine), run.last.get()) else {
        return;
    };
    if now <= last {
        return;
    }
    run.follow_motion(engine, crate::system_prefs::reduced_motion_now(engine));
    let t = run
        .elapsed
        .get()
        .saturating_add(micros(now.saturating_since(last)));
    run.elapsed.set(t);
    run.last.set(Some(now));
    run.step_with(engine, t, true);
}

/// Something came to observe a property a resting run moves: the next
/// frame's [`tick`] looks again, once the observer is in place, and the
/// run wakes in it.
fn look_again(engine: &Engine, d: &Driver) {
    if !d.looking.replace(true) {
        later(engine, Box::new(|engine| driver(engine).looking.set(false)));
    }
}

/// After a step: ends the run if that step was its last.
fn settle(engine: &Engine, d: &Rc<Driver>, run: &Rc<Run>) {
    if run.cancelled.get() {
        return;
    }
    if run.want_complete.take() {
        complete_run(engine, d, run);
    } else if run.is_done() {
        finish(engine, d, run);
    }
}

/// The run reached its end.
fn finish(engine: &Engine, d: &Rc<Driver>, run: &Rc<Run>) {
    let anim = run.anim;
    d.remove(engine, run);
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
    let _ = engine.with_mut(anim, |a: &mut Animation| a.way.ended_by_itself = true);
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
    if !finished_held(engine, anim) {
        emit(engine, anim, "finished");
    }
}

fn finished_held(engine: &Engine, anim: ObjectId) -> bool {
    engine
        .with_mut(anim, |a: &mut Animation| {
            std::mem::take(&mut a.way.hold_finished)
        })
        .unwrap_or(false)
}

/// Brings a run to the present before something is done to it between
/// two frames. Without this a run that needs no frames would be stopped
/// or paused where the last frame left it, however long ago that was.
fn catch_up(engine: &Engine, d: &Rc<Driver>, run: &Rc<Run>) {
    if run.paused.get() || run.cancelled.get() {
        return;
    }
    let (Some(now), Some(last)) = (d.now(engine), run.last.get()) else {
        return;
    };
    if now <= last {
        return;
    }
    run.follow_motion(engine, crate::system_prefs::reduced_motion_now(engine));
    let t = run
        .elapsed
        .get()
        .saturating_add(micros(now.saturating_since(last)));
    run.elapsed.set(t);
    run.last.set(Some(now));
    // As in a frame, a handler of what the step writes runs once the
    // timeline is let go: it may start, stop or complete the run.
    engine.batch(|| run.step(engine, t));
    settle(engine, d, run);
}

/// `stop()`, or `running` set to false.
pub(crate) fn stop(engine: &Engine, anim: ObjectId) {
    let d = driver(engine);
    let Some(run) = d.find(anim) else {
        return;
    };
    // One completed by its own script ends when the step that runs it does.
    if run.driven || run.finishing.get() || run.want_complete.get() {
        return;
    }
    catch_up(engine, &d, &run);
    if run.cancelled.get() {
        // It ended in the catch-up. A run that a handler of that started in
        // its place is the one to stop, begun now and so caught up.
        if d.find(anim).is_some() {
            stop(engine, anim);
        }
        return;
    }
    if run.paused.replace(false) {
        run.last.set(d.ticking.get());
        show(engine, anim, Animation::PAUSED.index, false);
    }
    let to_end = engine
        .untrack(|| engine.read(anim, Animation::ALWAYS_RUN_TO_END.index))
        .to_boolean();
    // The timeline is let go before `running` shows false: a handler of
    // that which starts it again gives it its loops back at once.
    let cut = to_end
        && match run.timeline.borrow_mut().as_mut() {
            Some(timeline) => {
                timeline.end_after_pass(run.elapsed.get());
                true
            }
            None => false,
        };
    if cut {
        run.finishing.set(true);
        show(engine, anim, Animation::RUNNING.index, false);
        engine.request_wake();
        return;
    }
    d.remove(engine, &run);
    if run.finishes_when_stopped {
        // Qt reports an animation without end as finished when stopped.
        emit(engine, anim, "finished");
    }
    let _ = engine.with_mut(anim, |a: &mut Animation| a.way.ended_by_itself = false);
    engine.batch(|| {
        show(engine, anim, Animation::RUNNING.index, false);
        emit(engine, anim, "stopped");
    });
    let every = engine
        .with(anim, |a: &Animation| a.way.every_stop_finishes)
        .unwrap_or(false);
    if !finished_held(engine, anim) && every {
        emit(engine, anim, "finished");
    }
}

/// `pause()`, `resume()`, or `paused` set.
pub(crate) fn set_paused(engine: &Engine, anim: ObjectId, want: bool) {
    let d = driver(engine);
    let Some(run) = d.find(anim).filter(|r| !r.driven) else {
        if want {
            warn(
                engine,
                anim,
                format_args!("setPaused() cannot be used when animation isn't running."),
            );
        }
        return;
    };
    if want == run.paused.get() {
        return;
    }
    if want {
        catch_up(engine, &d, &run);
        if run.cancelled.get() {
            // As in [`stop`]: what a handler started in its place pauses.
            if d.find(anim).is_some() {
                set_paused(engine, anim, true);
            }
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

/// `complete()`.
pub(crate) fn complete(engine: &Engine, anim: ObjectId) {
    let d = driver(engine);
    if let Some(run) = d.find(anim).filter(|r| !r.driven) {
        complete_run(engine, &d, &run);
    }
}

fn complete_run(engine: &Engine, d: &Rc<Driver>, run: &Rc<Run>) {
    let end = match run.timeline.borrow().as_ref() {
        // Without an end, the end of the pass it is in.
        Some(t) if t.is_endless() => t.end_of_pass(run.elapsed.get()),
        Some(t) => t.total(),
        None => {
            // Called by one of its own scripts: when that returns.
            run.want_complete.set(true);
            return;
        }
    };
    run.elapsed.set(end);
    engine.batch(|| run.step(engine, end));
    if !run.cancelled.get() {
        finish(engine, d, run);
    }
}

/// Whether `running` should read true.
pub(crate) fn is_running(engine: &Engine, anim: ObjectId) -> bool {
    driver(engine)
        .find(anim)
        .is_some_and(|r| !r.finishing.get())
}

pub(crate) fn is_paused(engine: &Engine, anim: ObjectId) -> bool {
    driver(engine).find(anim).is_some_and(|r| r.paused.get())
}

/// The display's refresh period, for the frames a visible animation asks
/// for. 60 Hz until set.
pub(crate) fn set_frame_period(engine: &Engine, period: Duration) {
    driver(engine).sched.borrow_mut().set_frame_period(period);
}

pub(crate) fn frame_period(engine: &Engine) -> Duration {
    driver(engine).sched.borrow().frame_period()
}

/// Frame step 5: brings every run to `now`, the frame's time.
pub(crate) fn tick(engine: &Engine, now: Time) {
    let d = driver(engine);
    let later = std::mem::take(&mut *d.later.borrow_mut());
    for f in later {
        f(engine);
    }
    d.compact();
    let frames: Vec<ObjectId> = d.frames.borrow().clone();
    if !frames.is_empty() {
        d.ticking.set(Some(now));
        engine.batch(|| {
            for f in frames {
                if !engine.is_alive(f) {
                    remove_frames(engine, f);
                    d.wants.borrow_mut().remove(&f);
                } else if !engine.is_frozen(f)
                    && has_frames(engine, f)
                    && !super::controller::advance(engine, f, now)
                {
                    super::frame::advance(engine, f, now);
                }
            }
        });
        d.ticking.set(None);
    }
    if d.runs.borrow().is_empty() {
        d.last_frame.set(Some((now, engine.now())));
        return;
    }
    d.ticking.set(Some(now));
    let runs: Vec<Rc<Run>> = d.runs.borrow().clone();
    let calm = crate::system_prefs::reduced_motion_now(engine);
    // One batch: what follows several animated values (a layout, a
    // binding on two of them) is worked out once per frame.
    engine.batch(|| {
        for run in &runs {
            if run.cancelled.get() || run.paused.get() {
                continue;
            }
            if !engine.is_alive(run.anim) {
                d.remove(engine, run);
                continue;
            }
            // A frozen page's run stands still with its clock: on thaw it
            // goes on from where it would be by then (§8.3).
            if engine.is_frozen(run.anim) {
                continue;
            }
            if run.resting.get() {
                if !wakes_at(engine, run, now, calm) {
                    continue;
                }
                wake(engine, &d, run);
            }
            run.follow_motion(engine, calm);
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
    for run in &runs {
        settle(engine, &d, run);
        rest(engine, run);
    }
    d.ticking.set(None);
    d.last_frame.set(Some((now, engine.now())));
}

/// Whether a resting run steps in the frame at `now`: it ends by then,
/// something has come to observe what it moves, or the system's reduced
/// motion setting is no longer the one it is timed for (`calm`), so its end
/// moves (`follow_motion`) and its one wake with it.
fn wakes_at(engine: &Engine, run: &Run, now: Time, calm: bool) -> bool {
    let last = *run.last.get().get_or_insert(now);
    run.last.set(Some(last));
    let t = run
        .elapsed
        .get()
        .saturating_add(micros(now.saturating_since(last)));
    run.timeline.borrow().as_deref().is_none_or(|timeline| {
        timeline.is_done()
            || (!timeline.is_endless() && t >= timeline.total())
            || (timeline.calm() != calm && run.follows_motion(engine, timeline))
            || !timeline.unwatched(engine)
    })
}

/// When the runs next need a frame, asked at the end of the frame at
/// `now`. `None`: not before something else changes.
pub(crate) fn next_wake(engine: &Engine, now: Time) -> Option<Time> {
    let d = driver(engine);
    if !d.later.borrow().is_empty() {
        // Asked for after this frame's tick: one more frame, now.
        return Some(now);
    }
    d.compact();
    let frames = frames_want(engine, &d);
    if d.runs.borrow().is_empty() && d.boundary.get().is_none() && !frames {
        return None;
    }
    let mut sched = d.sched.borrow_mut();
    sched.begin_frame(now);
    if let Some(id) = d.boundary.take() {
        sched.cancel(id);
    }
    let mut animating = frames;
    let mut soonest: Option<Time> = None;
    for run in d.runs.borrow().iter() {
        // A frame is asked for already: what is left is the start of a run
        // that has none, not two hundred more looks at the engine.
        if animating && run.last.get().is_some() {
            continue;
        }
        if run.paused.get() || engine.is_frozen(run.anim) {
            continue;
        }
        // Started in this frame after its tick: it began with this frame.
        let last = run.last.get().unwrap_or(now);
        run.last.set(Some(last));
        let timeline = run.timeline.borrow();
        let Some(timeline) = timeline.as_ref() else {
            continue;
        };
        if run.resting.get() {
            // At rest it needs nothing until its end.
            if !timeline.is_endless() {
                let left = timeline.total().saturating_sub(run.elapsed.get());
                let at = last + Duration::from_micros(u64::try_from(left).unwrap_or(0));
                soonest = Some(soonest.map_or(at, |s| s.min(at)));
            }
            continue;
        }
        if animating {
            continue;
        }
        if timeline.wants_frames(engine) {
            animating = true;
        } else if let Some(at) = timeline.next_event(engine, run.elapsed.get()) {
            let wait = u64::try_from(at.saturating_sub(run.elapsed.get())).unwrap_or(0);
            let at = last + Duration::from_micros(wait);
            soonest = Some(soonest.map_or(at, |s| s.min(at)));
        }
    }
    if animating {
        sched.request_animation_frame();
    } else if let Some(at) = soonest {
        d.boundary
            .set(Some(sched.add_timer(at, TimerKind::Animation)));
    }
    sched.next_wake()
}

/// The number of animations under way, paused ones included.
pub(crate) fn run_count(engine: &Engine) -> usize {
    let d = driver(engine);
    d.compact();
    d.runs.borrow().len() + d.frames.borrow().len()
}

/// Whether a run that is not paused is under way: the next tick steps it.
pub(crate) fn any_stepping(engine: &Engine) -> bool {
    let d = driver(engine);
    !d.frames.borrow().is_empty()
        || d.runs
            .borrow()
            .iter()
            .any(|r| !r.cancelled.get() && !r.paused.get())
}

/// How each animation under way goes, as [`runs`] lists them.
pub(crate) fn paces(engine: &Engine) -> Vec<(ObjectId, AnimationPace)> {
    let d = driver(engine);
    let now = d.now(engine);
    let mut all: Vec<(ObjectId, AnimationPace)> = d
        .runs
        .borrow()
        .iter()
        .filter(|r| !r.cancelled.get())
        .map(|r| {
            // Frozen, it steps no more than a paused one (`advance`).
            let pace = if r.paused.get() || engine.is_frozen(r.anim) {
                AnimationPace::Paused
            } else if r.resting.get() {
                let timeline = r.timeline.borrow();
                let left = timeline.as_deref().filter(|t| !t.is_endless()).map(|t| {
                    // Not stepped while it rests: what went by since its
                    // last frame is still to come off.
                    let since = match (now, r.last.get()) {
                        (Some(now), Some(last)) => now.saturating_since(last).as_micros(),
                        _ => 0,
                    };
                    let left = t.total().saturating_sub(r.elapsed.get()).max(0);
                    Duration::from_micros(
                        u64::try_from(left)
                            .unwrap_or(0)
                            .saturating_sub(u64::try_from(since).unwrap_or(u64::MAX)),
                    )
                });
                AnimationPace::Resting { left }
            } else {
                AnimationPace::Stepping
            };
            (r.anim, pace)
        })
        .collect();
    let frames: Vec<ObjectId> = d.frames.borrow().clone();
    for f in frames {
        if !engine.is_alive(f) {
            continue;
        }
        let wants = d.wants.borrow().get(&f).cloned();
        // Frozen, it asks for no frame (`frames_want`), as if paused.
        // Asked unborrowed: what decides reads the engine.
        let pace = match wants {
            _ if engine.is_frozen(f) => AnimationPace::Paused,
            Some(w) if !engine.untrack(|| w(engine)) => AnimationPace::RidingAlong,
            _ => AnimationPace::Stepping,
        };
        all.push((f, pace));
    }
    all
}

pub(crate) fn runs(engine: &Engine) -> Vec<(ObjectId, bool)> {
    let d = driver(engine);
    let runs = d.runs.borrow();
    let runs = runs
        .iter()
        .filter(|r| !r.cancelled.get())
        .map(|r| (r.anim, r.paused.get()));
    let frames = d.frames.borrow();
    runs.chain(frames.iter().map(|f| (*f, false))).collect()
}
