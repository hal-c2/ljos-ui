//! Settling and letting time pass one step at a time, for a host that
//! must let go of the scene between frames: one whose test code, run from
//! a timer or a `Qt.callLater`, sends input of its own. [`Driver`]
//! (crate::Driver) runs the same steps for everyone else.

use std::time::{Duration, Instant};

use ljos_engine::Engine;
use ljos_platform::Platform;
use ljos_quick::{ImageStore, QuickScene};
use ljos_runtime::Time;

use crate::{DriveError, DriveState, SceneClock};

/// Frames a scene may need to come to rest before something is wrong with
/// it.
pub const MAX_SETTLE_FRAMES: usize = 64;
/// Stops one advance may make (timers firing, frames an animation asks
/// for) before a timer with no interval is blamed for time not passing.
pub const MAX_TIMER_STEPS: usize = 100_000;
/// Rounds of answers that ask for more answers (a feed whose rows ask for
/// their pictures) before the rest is left for later.
pub const MAX_ANSWER_ROUNDS: usize = 8;

/// One settle under way: frames until the scene is at rest.
#[derive(Debug)]
pub struct Settling {
    frames: usize,
    deadline: Option<Instant>,
}

impl Settling {
    pub fn new(clock: &dyn SceneClock) -> Self {
        Self {
            frames: 0,
            deadline: clock.settle_wall().map(|d| Instant::now() + d),
        }
    }

    /// Makes one frame at the present time. `Ok(true)` once the scene is
    /// at rest: it needs no frame now, and nothing is due before its next
    /// wake, which `state` keeps.
    pub fn frame(
        &mut self,
        engine: &Engine,
        scene: &mut QuickScene,
        clock: &dyn SceneClock,
        state: &mut DriveState,
    ) -> Result<bool, DriveError> {
        if self.frames >= MAX_SETTLE_FRAMES || self.deadline.is_some_and(|d| Instant::now() > d) {
            return Err(DriveError::Unsettled {
                frames: self.frames,
            });
        }
        let now = clock.now();
        let out = scene.frame(engine, now);
        self.frames += 1;
        state.frames += 1;
        if out.changed {
            state.shown += 1;
        }
        let rest = !scene.needs_frame()
            && out.next_wake.is_none_or(|t| t > now)
            && !engine.has_due_calls();
        if rest {
            state.wake = out.next_wake;
        }
        Ok(rest)
    }
}

/// Whether a frame would find something to do now, by which a host decides
/// to make one. A settle without it is not for free: the wake its frame
/// names takes the place of the one the scene asked for at rest (a held
/// press's next frame).
pub fn has_work(engine: &Engine, scene: &QuickScene) -> bool {
    scene.needs_frame() || engine.has_due_calls() || engine.has_deferred_deletes()
}

/// One advance under way: the stops between now and its end.
#[derive(Debug)]
pub struct Advance {
    end: Time,
    ms: u64,
    started: Instant,
    stops: usize,
    done: bool,
    due: bool,
}

impl Advance {
    /// Lets `ms` pass from now. Only a test clock lets time pass when
    /// asked.
    pub fn new(clock: &dyn SceneClock, ms: u64) -> Result<Self, DriveError> {
        let now = clock.now();
        // Asked before anything moves, so that a real clock refuses here.
        clock.move_to(now)?;
        Ok(Self {
            end: now + Duration::from_millis(ms),
            ms,
            started: Instant::now(),
            stops: 0,
            done: false,
            due: false,
        })
    }

    /// Where it ends.
    pub fn end(&self) -> Time {
        self.end
    }

    /// The machine's time still to give to what does not run on the test
    /// clock (the workers): as much of it as the advance lets pass, for the
    /// whole advance and not for each stop, and none once its end is
    /// reached.
    pub fn real_time_left(&self) -> Duration {
        if self.done {
            return Duration::ZERO;
        }
        Duration::from_millis(self.ms).saturating_sub(self.started.elapsed())
    }

    /// Whether the last stop was at something due (a timer, the scene's
    /// wake, the caller's deadline), as a host's event loop would wake
    /// for it, rather than only the end of the time that passes.
    pub fn stopped_for_something_due(&self) -> bool {
        self.due
    }

    /// Where [`stop`](Self::stop) would move the clock now, given the
    /// same `wake` and `also`; `None` once the end has been reached. What
    /// runs on the wall clock (a server) is given the time until then
    /// before the stop is made.
    pub fn next(&self, engine: &Engine, wake: Option<Time>, also: Option<Time>) -> Option<Time> {
        if self.done {
            return None;
        }
        Some(self.at(engine, wake, also).0)
    }

    /// The next stop, and whether something is due there.
    fn at(&self, engine: &Engine, wake: Option<Time>, also: Option<Time>) -> (Time, bool) {
        let next = [engine.next_timer_deadline(), wake, also]
            .into_iter()
            .flatten()
            .min();
        match next {
            Some(t) if t <= self.end => (t, true),
            _ => (self.end, false),
        }
    }

    /// Moves the clock to the next stop and fires the timers due there:
    /// the earliest of the engine's next timer, the scene's `wake` and
    /// `also` (a deadline of the caller's own) that is not after the end,
    /// or else the end. `None` once the end has been reached; the caller
    /// settles after each stop.
    pub fn stop(
        &mut self,
        engine: &Engine,
        clock: &dyn SceneClock,
        wake: Option<Time>,
        also: Option<Time>,
    ) -> Result<Option<Time>, DriveError> {
        if self.done {
            return Ok(None);
        }
        self.stops += 1;
        if self.stops > MAX_TIMER_STEPS {
            return Err(DriveError::Timers { ms: self.ms });
        }
        let (at, due) = self.at(engine, wake, also);
        self.due = due;
        self.done = !due;
        clock.move_to(at)?;
        let now = clock.now();
        engine.advance_timers(now);
        Ok(Some(now))
    }
}

/// Waits for what the scene was promised: pictures being decoded and the
/// platform's answers (a fetch, a file read off the Engine thread). They
/// take real time the test clock knows nothing of, so they have arrived
/// by the time any time has passed, as they would by the time a user
/// looks: waited for, not slept for. `serve` is called while waiting,
/// for what this thread serves that they wait on (a fake server);
/// `settle` brings the scene to rest after each round of answers. News
/// that was never promised (a position fix, a sensor's reading) is
/// delivered too, held or not, and left for the caller's settle.
pub fn finish_promised<'f, E>(
    engine: &Engine,
    mut serve: Option<&mut (dyn FnMut() + 'f)>,
    mut settle: impl FnMut() -> Result<(), E>,
) -> Result<(), E> {
    let images = ImageStore::of(engine);
    let platform = Platform::of(engine);
    for round in 0..MAX_ANSWER_ROUNDS {
        if images.pending() == 0 && platform.awaited() == 0 {
            // What was posted without a promise is not counted as
            // pending, and only `finish` delivers it while the platform
            // holds answers back.
            // The caller settles after it: a frame here, with nothing new
            // to show, would take back the next frame the one before it
            // asked for (a held press's).
            if round == 0 {
                platform.finish(engine);
            }
            return Ok(());
        }
        match serve.as_deref_mut() {
            Some(serve) => platform.finish_with(engine, serve),
            None => platform.finish(engine),
        }
        // Left unanswered only when it gave up (and said so): waiting
        // again would only give up again.
        let gave_up = platform.awaited() > 0;
        settle()?;
        match serve.as_deref_mut() {
            Some(serve) => images.finish_with(engine, serve),
            None => images.finish(engine),
        }
        settle()?;
        if gave_up || images.pending() > 0 {
            return Ok(());
        }
    }
    Ok(())
}

/// How the real time given to the application's workers ended
/// ([`let_workers_run`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerTime {
    /// What the caller waits for came to hold.
    Done,
    /// Every worker has answered all it was sent, or there is none.
    AtRest,
    /// One was still at work when the time ran out.
    StillAtWork,
}

/// Gives the application's workers up to `budget` of real time and no more
/// than they need, for time a test clock lets pass moves no worker's
/// thread. `done` is called after each delivery to bring the scene to rest
/// and say whether the wait is over; not while every worker is at rest.
pub fn let_workers_run<E>(
    engine: &Engine,
    budget: Duration,
    mut done: impl FnMut() -> Result<bool, E>,
) -> Result<WorkerTime, E> {
    if !ljos_platform::has_workers(engine) {
        return Ok(WorkerTime::AtRest);
    }
    let mut last = Ok(false);
    let in_time = ljos_platform::let_workers_run_until(engine, budget, &mut |_| {
        last = done();
        !matches!(last, Ok(false))
    });
    Ok(match (last?, in_time) {
        (true, _) => WorkerTime::Done,
        (false, true) => WorkerTime::AtRest,
        (false, false) => WorkerTime::StillAtWork,
    })
}

/// Gives the application's live sources (a server's connection) the real
/// time from `now`, where the test clock stands still meanwhile, until the
/// time `next` says. `next` is called first and after each delivery, to
/// bring the scene to rest and say what is due then: an answer may have
/// started a timer. `None` ends the wait. The last source to close ends it
/// too, without a call, so the caller settles after. False when there was
/// no live source and nothing was done.
pub fn let_live_sources_run<E>(
    engine: &Engine,
    now: Time,
    mut next: impl FnMut() -> Result<Option<Time>, E>,
) -> Result<bool, E> {
    if !ljos_platform::has_live_sources(engine) {
        return Ok(false);
    }
    let started = Instant::now();
    let mut ran = Ok(true);
    ljos_platform::let_live_sources_run(engine, &mut |_| match next() {
        Ok(due) => due.map(|due| started + due.saturating_since(now)),
        Err(e) => {
            ran = Err(e);
            None
        }
    });
    ran
}
