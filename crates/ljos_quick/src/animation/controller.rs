//! `AnimationController`: an animation moved by hand.
//!
//! The controller never starts its animation. It keeps one pass of the
//! animation's timeline and brings it to the moment `progress` names, so
//! the animation's `running` stays false and it emits nothing. What lies
//! on the way happens: a `ScriptAction` runs when its moment is reached,
//! and going back when it is left.
//!
//! Let go (`completeToEnd()`, `completeToBeginning()`), it runs on from
//! where it is, at the animation's own pace. Until it is there it is in
//! the driver's list of what wants every frame ([`driver::add_frames`]),
//! and `progress` follows it.

use std::cell::Cell;

use ljos_engine::{Cx, Engine, EngineError, LjosObject, ObjectId, QtObject, Value, ljos_impl};
use ljos_reactive::WriteKind;
use ljos_runtime::Time;

use super::driver;
use super::timeline::{Ctx, FOREVER, Timed, warn};

/// The moment before the first one: what is due at 0 has not happened.
const BEFORE: i64 = -1;

/// How often in a row the scripts of the animation may move the controller
/// they run under. Qt follows them for as long as they do, so one that
/// always does would never let go; none that means to stop needs as many.
const MAX_ROUNDS: usize = 1000;

/// `AnimationController` (QtQuick).
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "AnimationController",
    extends = QtObject,
    default = "animation"
)]
pub struct AnimationController {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, object = "Animation")]
    pub animation: Option<ObjectId>,
    /// 0 is the animation's start, 1 its end.
    #[ljos(notify)]
    pub progress: f64,
    #[ljos(skip)]
    hand: Hand,
}

/// Where a controller has its animation.
#[derive(Debug, Default)]
struct Hand {
    /// One pass of the animation as it was when last read (`reload()`
    /// reads again). `None` without one, and while it is `out`.
    timeline: Option<Box<Timed>>,
    /// The timeline is being moved: its scripts, and what hears its
    /// values, may come back here.
    out: bool,
    /// The moment shown, in microseconds, or [`BEFORE`].
    at: i64,
    going: Option<Going>,
    /// The `progress` it last did something about. What tells of a write may
    /// come late, when a script has gone on to ask for more: see [`hear`].
    heard: f64,
    /// Asked for while the timeline was out: showing the moment `progress`
    /// names, and reading the animation again.
    seek: bool,
    reload: bool,
}

impl Hand {
    /// Whether the animation repeats without end, so that there is no end to
    /// run on to. Not known while the timeline is `out`.
    fn is_endless(&self) -> bool {
        self.timeline
            .as_deref()
            .is_some_and(|t| t.pass() >= FOREVER)
    }
}

/// Running on to an end.
#[derive(Clone, Copy, Debug)]
struct Going {
    to_end: bool,
    /// The frame time it was last brought to.
    last: Option<Time>,
}

#[ljos_impl]
impl AnimationController {
    /// Reads the animation's properties again.
    #[ljos(invokable)]
    fn reload(cx: &Cx) -> Result<(), EngineError> {
        reload(cx.engine, cx.this);
        Ok(())
    }

    /// Lets the animation run back to its beginning from where it is.
    #[ljos(invokable)]
    fn complete_to_beginning(cx: &Cx) -> Result<(), EngineError> {
        complete(cx.engine, cx.this, false);
        Ok(())
    }

    /// Lets the animation run on to its end from where it is.
    #[ljos(invokable)]
    fn complete_to_end(cx: &Cx) -> Result<(), EngineError> {
        complete(cx.engine, cx.this, true);
        Ok(())
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let me = cx.this;
        cx.engine
            .watch(me, AnimationController::ANIMATION.index, move |e, _| {
                reload(e, me);
            })?;
        cx.engine
            .watch(me, AnimationController::PROGRESS.index, move |e, _| {
                if hear(e, me) {
                    seek(e, me);
                }
            })?;
        reload(cx.engine, me);
        Ok(())
    }
}

fn hand<R>(engine: &Engine, me: ObjectId, f: impl FnOnce(&mut Hand) -> R) -> Option<R> {
    engine
        .with_mut::<AnimationController, _>(me, |c| f(&mut c.hand))
        .ok()
}

fn within(progress: f64) -> f64 {
    if progress.is_nan() {
        0.0
    } else {
        progress.clamp(0.0, 1.0)
    }
}

fn progress(engine: &Engine, me: ObjectId) -> f64 {
    let v = engine.untrack(|| engine.read(me, AnimationController::PROGRESS.index));
    within(v.to_number())
}

/// Leaves a binding on `progress` in place.
fn write_progress(engine: &Engine, me: ObjectId, progress: f64) {
    let _ = engine.write_internal(
        me,
        AnimationController::PROGRESS.index,
        Value::Real(progress),
        WriteKind::Host,
    );
}

/// Shows `progress` where running on has brought it.
fn tell(engine: &Engine, me: ObjectId, progress: f64) {
    hand(engine, me, |h| h.heard = progress);
    write_progress(engine, me, progress);
}

/// Whether `progress` was moved by hand since it was last asked about: it
/// is kept between the ends, and ends a run on to one of them.
fn hear(engine: &Engine, me: ObjectId) -> bool {
    let raw = engine
        .untrack(|| engine.read(me, AnimationController::PROGRESS.index))
        .to_number();
    if hand(engine, me, |h| h.heard) == Some(raw) {
        return false;
    }
    let kept = within(raw);
    hand(engine, me, |h| h.heard = kept);
    if raw != kept {
        write_progress(engine, me, kept);
    }
    stop(engine, me);
    true
}

/// It runs on no more.
fn stop(engine: &Engine, me: ObjectId) {
    if hand(engine, me, |h| h.going.take().is_some()) == Some(true) {
        driver::remove_frames(engine, me);
    }
}

/// Reads the animation, before its beginning.
fn read(engine: &Engine, me: ObjectId) {
    let anim = engine
        .untrack(|| engine.read(me, AnimationController::ANIMATION.index))
        .as_object()
        .filter(|a| engine.is_alive(*a));
    let timeline =
        anim.map(|a| Box::new(engine.untrack(|| Timed::build(engine, a, None)).one_pass()));
    if timeline.is_none() {
        stop(engine, me);
    }
    hand(engine, me, |h| {
        h.timeline = timeline;
        h.at = BEFORE;
    });
}

fn reload(engine: &Engine, me: ObjectId) {
    stop(engine, me);
    if hand(engine, me, |h| {
        h.reload |= h.out;
        h.out
    }) != Some(false)
    {
        return;
    }
    read(engine, me);
    show(engine, me, false);
    settle(engine, me, true);
}

/// Shows the moment `progress` names.
fn seek(engine: &Engine, me: ObjectId) {
    if hand(engine, me, |h| {
        h.seek |= h.out;
        h.out
    }) == Some(false)
    {
        show(engine, me, false);
        settle(engine, me, false);
    }
}

/// Does what was asked for while the timeline was out. A script that
/// reloads the controller it runs under would run again with each reload:
/// what a reload itself brings on does not reload.
fn settle(engine: &Engine, me: ObjectId, mut reloaded: bool) {
    let mut rounds = 0;
    while let Some((again, moved)) = hand(engine, me, |h| {
        (std::mem::take(&mut h.reload), std::mem::take(&mut h.seek))
    }) {
        let again = again && !reloaded;
        reloaded |= again;
        if again {
            read(engine, me);
        } else if !moved {
            break;
        }
        if rounds == MAX_ROUNDS {
            stop(engine, me);
            warn(
                engine,
                me,
                format_args!("the animation's own scripts keep moving \"progress\""),
            );
            break;
        }
        rounds += 1;
        show(engine, me, true);
    }
}

/// Moves the timeline by `f`, which is given the moment shown and gives
/// the one shown then.
fn turn(
    engine: &Engine,
    me: ObjectId,
    (by_hand, calm): (bool, Option<f64>),
    f: impl FnOnce(&mut Timed, i64, &Ctx<'_>) -> i64,
) {
    let taken = hand(engine, me, |h| {
        let timeline = h.timeline.take()?;
        h.out = true;
        Some((timeline, h.at))
    });
    let Some((mut timeline, at)) = taken.flatten() else {
        return;
    };
    let cancelled = Cell::new(false);
    let cx = Ctx {
        engine,
        cancelled: &cancelled,
        by_hand,
        quiet: false,
        calm,
    };
    let at = engine.batch(|| f(&mut timeline, at, &cx));
    hand(engine, me, |h| {
        h.timeline = Some(timeline);
        h.out = false;
        h.at = at;
    });
}

/// Brings the timeline to the moment `progress` names, by hand; `on_the_way`
/// where one of its own scripts moved it.
fn show(engine: &Engine, me: ObjectId, on_the_way: bool) {
    let progress = progress(engine, me);
    hand(engine, me, |h| h.heard = progress);
    turn(engine, me, (true, None), |timeline, mut at, cx| {
        if timeline.is_untimed() {
            if at == BEFORE {
                timeline.advance(0, cx);
            }
            return at.max(0);
        }
        // Qt places the animation by whole milliseconds.
        let ms = (progress * (timeline.pass() as f64 / 1000.0)).floor() as i64;
        let to = ms.saturating_mul(1000);
        // Qt 6.11: moved back from its very end, the pass is gone through
        // anew from its beginning (measured on 6.12.1 too). To its scripts it
        // is not at its end yet: what they move back goes back.
        if at > to && timeline.is_done() && !on_the_way {
            timeline.begin_again();
            at = BEFORE;
        }
        if to >= at {
            timeline.advance(to, cx);
        } else {
            timeline.retreat(to, cx);
        }
        to
    });
    if hear(engine, me) {
        // One of its own scripts moved it, and may not have been told yet.
        hand(engine, me, |h| h.seek = true);
    }
}

/// Runs on to the end, or back to the beginning.
fn complete(engine: &Engine, me: ObjectId, to_end: bool) {
    // From where it was put a moment ago.
    if hear(engine, me) {
        seek(engine, me);
    }
    if progress(engine, me) == if to_end { 1.0 } else { 0.0 } {
        stop(engine, me);
        return;
    }
    let last = driver::frame_now(engine);
    let state = hand(engine, me, |h| {
        if (to_end && h.is_endless()) || (h.timeline.is_none() && !h.out) {
            return None;
        }
        let last = h.going.map_or(last, |g| g.last);
        h.going = Some(Going { to_end, last });
        // Moved by hand it stays where a run to its end left it.
        Some((
            h.out,
            h.timeline
                .as_deref()
                .is_some_and(|t| t.is_untimed() && t.is_done()),
        ))
    });
    let Some((out, over)) = state.flatten() else {
        return;
    };
    driver::add_frames(engine, me);
    if out {
        // From one of its own scripts: the next frame takes it from there.
        return;
    }
    if to_end && over {
        read(engine, me);
    }
    // What is due before any time has gone by.
    let mut there = false;
    turn(engine, me, (false, None), |timeline, at, cx| {
        let at_once = timeline.pass() == 0;
        if to_end {
            if at == BEFORE {
                timeline.advance(0, cx);
            }
            there = at_once;
            return at.max(0);
        }
        there = at_once || timeline.is_untimed();
        if there {
            timeline.retreat(BEFORE, cx);
            return BEFORE;
        }
        timeline.leave_end(cx);
        at
    });
    if there {
        arrive(engine, me, to_end);
    }
    settle(engine, me, false);
}

/// It got to the end it ran to, unless a script has it do something else
/// by now.
fn arrive(engine: &Engine, me: ObjectId, to_end: bool) {
    if hand(engine, me, |h| h.going.is_some_and(|g| g.to_end == to_end)) == Some(true) {
        stop(engine, me);
        tell(engine, me, if to_end { 1.0 } else { 0.0 });
    }
}

/// One frame of a controller that runs on, at `now`. False when `me` is no
/// controller.
pub(crate) fn advance(engine: &Engine, me: ObjectId, now: Time) -> bool {
    let Some(going) = hand(engine, me, |h| {
        let going = h.going;
        if let Some(g) = &mut h.going {
            g.last = Some(now);
        }
        going
    }) else {
        return false;
    };
    let Some(Going { to_end, last }) = going else {
        driver::remove_frames(engine, me);
        return true;
    };
    // Asked for by one of its own scripts, when that was not known yet.
    if to_end && hand(engine, me, |h| h.is_endless()) == Some(true) {
        stop(engine, me);
        return true;
    }
    let dt = last.map_or(0, |last| {
        i64::try_from(now.saturating_since(last).as_micros()).unwrap_or(i64::MAX)
    });
    let before = progress(engine, me);
    let calm = crate::system_prefs::reduced_motion_now(engine);
    let end = calm.then_some(if to_end { 1.0 } else { 0.0 });
    let mut part = before;
    let mut there = false;
    turn(engine, me, (false, end), |timeline, at, cx| {
        let pass = timeline.pass();
        let to = match (calm, to_end) {
            (true, _) => timeline.travel(engine, at, dt, to_end),
            (false, true) => at.saturating_add(dt),
            (false, false) => at.saturating_sub(dt),
        };
        there = if to_end { to >= pass } else { to <= 0 };
        let to = match (there, to_end) {
            (true, true) => pass,
            (true, false) => BEFORE,
            (false, _) => to,
        };
        part = to.max(0) as f64 / pass.max(1) as f64;
        if to_end {
            timeline.advance(to, cx);
        } else {
            timeline.retreat(to, cx);
        }
        to
    });
    if hear(engine, me) || progress(engine, me) != before {
        // Something in this step moved it by hand, and may have let it go
        // again since.
        hand(engine, me, |h| h.seek = true);
    } else if there {
        arrive(engine, me, to_end);
    } else {
        tell(engine, me, part);
    }
    settle(engine, me, false);
    true
}
