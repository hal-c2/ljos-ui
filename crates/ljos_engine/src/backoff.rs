//! When to try again after a fault that was not the code's own.
//!
//! A full script heap, an interrupted script or a panic in native work
//! may be over by the next try: what filled the heap may let go, what ran
//! long may have finished. So whatever such a fault stopped (a `Loader`'s
//! item, a view's delegate, a singleton, an `ErrorBoundary`'s content) is
//! tried again, with no last time. Qt has none of these faults to recover
//! from: a script that never returns hangs it, and running out of memory
//! ends it.
//!
//! [`Backoff`] spaces the tries: the first at once, then, for each fault
//! that comes soon after the try before it ([`SECOND_CHANCE`]), a wait
//! from [`FIRST_WAIT`] doubling up to [`LONGEST_WAIT`]. Something that
//! fails every time costs one try a minute.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;
use core::time::Duration;

use ljos_reactive::NodeId;
use ljos_runtime::{Fault, Time, TimerId};

use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::ObjectId;
use crate::value::Value;

/// How long after a try a fault counts as that try's own, and makes the
/// next one wait.
pub const SECOND_CHANCE: Duration = Duration::from_secs(10);

/// The wait before the try that follows a fault soon after the last try;
/// each such fault after it doubles the wait.
pub const FIRST_WAIT: Duration = Duration::from_secs(1);

/// The longest wait between tries: what fails each time is tried once in
/// this long, and never given up on.
pub const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// When to try again after faults that are not the code's own: at once
/// after the first, and after a wait for each that comes within
/// [`SECOND_CHANCE`] of the try before it, from [`FIRST_WAIT`] doubling
/// up to [`LONGEST_WAIT`]. There is no last time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Backoff {
    /// When it was last tried again for such a fault.
    last_try: Option<Time>,
    /// How many such faults in a row came soon after the try before.
    streak: u32,
}

impl Backoff {
    /// A fault at `at` to try again for: how long to wait first.
    pub fn fault(&mut self, at: Time) -> Duration {
        let soon = self
            .last_try
            .is_some_and(|t| at.saturating_since(t) < SECOND_CHANCE);
        self.streak = if soon {
            self.streak.saturating_add(1)
        } else {
            0
        };
        wait_for(self.streak)
    }

    /// It is tried again at `at`.
    pub fn trying(&mut self, at: Time) {
        self.last_try = Some(at);
    }
}

/// The wait before a try that follows `streak` faults in a row, each soon
/// after the try before: none for the first.
pub fn wait_for(streak: u32) -> Duration {
    match streak {
        0 => Duration::ZERO,
        n => FIRST_WAIT
            .saturating_mul(1_u32.checked_shl(n - 1).unwrap_or(u32::MAX))
            .min(LONGEST_WAIT),
    }
}

/// `1 s`, `1.5 s`: a wait as the log words it.
pub fn seconds(d: Duration) -> String {
    format!("{} s", d.as_secs_f64())
}

impl EngineError {
    /// Whether this is a fault the code did not cause and a later try may
    /// not meet: a full script heap, an interrupted script, a panic in
    /// native work. What it stopped is tried again with a [`Backoff`].
    pub fn is_resource_fault(&self) -> bool {
        matches!(
            self,
            EngineError::JsOutOfMemory(_) | EngineError::JsInterrupted(_) | EngineError::Panic(_)
        )
    }
}

/// Whether `fault` is one the code did not cause
/// ([`EngineError::is_resource_fault`]).
pub fn is_resource_fault(fault: &Fault) -> bool {
    matches!(
        fault,
        Fault::JsOutOfMemory | Fault::JsInterrupted { .. } | Fault::Panic(_)
    )
}

/// The runs a resource fault cut short, run again: every binding whose
/// run met one depends on `node` from that run, and a timer bumps it once
/// the wait its [`Backoff`] says is over. A binding whose script never
/// loaded read nothing else, so nothing else would ever run it again.
#[derive(Default)]
struct RunAgain {
    backoff: Cell<Backoff>,
    node: Cell<Option<NodeId>>,
    timer: Cell<Option<TimerId>>,
    /// A fault since the last bump was a full heap: collect before.
    full: Cell<bool>,
    /// Every resource fault so far that leaves what met it less than
    /// whole (a full heap, a panic), and the last: what made something
    /// tells by them whether one broke it. An interrupted script is not
    /// one: the binding it cut short runs again here, and a script that
    /// always runs over its slice would otherwise be made forever.
    seen: Cell<u64>,
    /// The latest of those, each with its number in `seen` and, for a full
    /// heap, the boundary that discards all its code cut short, if one
    /// does ([`Engine::discarded_by`]): when that is inside what was made
    /// and nothing else it wrote is, what was made is whole. Bounded: a
    /// count past what it holds is taken as breaking.
    recent: core::cell::RefCell<crate::collections::VecDeque<(u64, Fault, Option<Taken>)>>,
}

/// The boundary that took a full heap, and what the run cut short wrote
/// outside what that boundary discards. Those writes are made whatever
/// the boundary does: an object holding one of them is not whole.
struct Taken {
    by: ObjectId,
    wrote: Vec<ObjectId>,
}

/// How many of the latest breaking faults [`RunAgain`] keeps.
const RECENT_FAULTS: usize = 32;

impl Engine {
    /// A resource fault (`fault`) cut short what runs now: the binding
    /// running, if any, is run again after a wait, as is every other one
    /// cut short until then. Called where every fault is reported, with
    /// the objects whose code it was thrown `through` before that.
    pub(crate) fn run_again_after(
        &self,
        origin: Option<ObjectId>,
        through: &[ObjectId],
        fault: &Fault,
    ) {
        if matches!(fault, Fault::JsOutOfMemory) {
            self.note_heap_ran_out();
        }
        let r = self.extension::<RunAgain>();
        if !is_resource_fault(fault) {
            // While a resource fault waits to be tried again, a script
            // error may be its doing (a type whose script never loaded):
            // the binding it stopped runs again with the rest. One that is
            // the code's own fails again, once a wait, until the waits end.
            if let (Some(node), Some(_)) = (r.node.get(), r.timer.get()) {
                let _ = self.inner.graph.try_get(node);
            }
            return;
        }
        if !matches!(fault, Fault::JsInterrupted { .. }) {
            let seq = r.seen.get() + 1;
            r.seen.set(seq);
            // Who takes it is known now, while what met it is still where
            // it was met: it may be gone by the time anyone asks.
            // Only of a full heap: that is retried for as long as it
            // takes. A panic is counted, and its boundary may give up with
            // what it discarded never made again.
            let taker = matches!(fault, Fault::JsOutOfMemory)
                .then(|| self.discarded_by(origin, through))
                .flatten()
                .and_then(|by| {
                    let written = self.written_in_run();
                    // Past what is kept, what was written is not known.
                    (written.len() <= crate::fault::THROWN_THROUGH_KEPT).then(|| Taken {
                        by,
                        wrote: written
                            .iter()
                            .copied()
                            .filter(|w| !self.discards_all(by, &[*w]))
                            .collect(),
                    })
                });
            let mut recent = r.recent.borrow_mut();
            if recent.len() == RECENT_FAULTS {
                recent.pop_front();
            }
            recent.push_back((seq, fault.clone(), taker));
        }
        self.run_binding_again(fault);
    }

    /// The binding running now, if any, met a resource fault (`fault`):
    /// it depends on the run-again node, which a timer bumps once its
    /// [`Backoff`] says, and runs again then. Also for a run nested in a
    /// dispatch that an interrupt ends, which is not reported on its own:
    /// the dispatch's report comes once it has unwound, outside the binding.
    pub(crate) fn run_binding_again(&self, fault: &Fault) {
        let r = self.extension::<RunAgain>();
        let g = &self.inner.graph;
        // Outside a binding, what met the fault has its own way back (a
        // Loader's, a view's, a singleton's) or is the caller's to retry.
        if !g.is_tracking() {
            return;
        }
        let node = match r.node.get() {
            Some(n) => n,
            None => match g.property(g.root(), Value::Int(0)) {
                Ok(n) => {
                    r.node.set(Some(n));
                    n
                }
                Err(_) => return,
            },
        };
        // Read where it is tracked: the binding cut short depends on it.
        let _ = g.try_get(node);
        if matches!(fault, Fault::JsOutOfMemory) {
            r.full.set(true);
        }
        if r.timer.get().is_some() {
            return;
        }
        let now = self.now();
        let mut backoff = r.backoff.get();
        let wait = backoff.fault(now);
        r.backoff.set(backoff);
        // Never at once: the fault is in the middle of a run.
        let timer = self.call_at(now + wait, move |e| {
            let r = e.extension::<RunAgain>();
            r.timer.set(None);
            // Timers run between scripts, where the heap can be.
            if r.full.take() {
                e.collect_garbage_for_full_heap();
            }
            let mut backoff = r.backoff.get();
            backoff.trying(e.now());
            r.backoff.set(backoff);
            let g = &e.inner.graph;
            let next = match g.get_untracked(node) {
                Value::Int(i) => i.wrapping_add(1),
                _ => 1,
            };
            g.set(node, Value::Int(next));
        });
        r.timer.set(Some(timer));
    }

    /// How many resource faults that break what met them there have
    /// been: compare with a later count by [`Engine::resource_fault_since`].
    pub(crate) fn resource_faults_seen(&self) -> u64 {
        self.extension::<RunAgain>().seen.get()
    }

    /// The last full heap or panic after `seen`
    /// ([`Engine::resource_faults_seen`]) that `made` is not whole for,
    /// though no error came back. A panic always counts: the boundary that
    /// takes one may give up. A full heap is left out when a boundary inside
    /// `made` (or `made` itself) discards all it cut short: where it was
    /// reported, and every object whose function it was thrown out of
    /// ([`Engine::discarded_by`]), and the run cut short wrote to nothing
    /// else of `made` ([`Engine::note_written`]): content of the boundary
    /// that wrote to what holds it left that half updated. With no `made`,
    /// every one counts.
    /// Interrupted scripts are left out: [`Engine::run_again_after`] runs
    /// them again.
    ///
    /// What is not known is whose a function held as a value is (a closure
    /// counts as the code that called it), and `made` is said to be whole
    /// for it.
    pub(crate) fn resource_fault_since(
        &self,
        seen: u64,
        made: Option<ObjectId>,
    ) -> Option<EngineError> {
        let r = self.extension::<RunAgain>();
        let now = r.seen.get();
        if now == seen {
            return None;
        }
        let recent = r.recent.borrow();
        // Faults past what is kept are not known to be taken inside.
        let all_kept = recent.front().is_some_and(|(n, ..)| *n <= seen + 1);
        let breaking = recent
            .iter()
            .rev()
            .take_while(|(n, ..)| *n > seen)
            .find(|(_, _, taker)| {
                !all_kept
                    || !matches!((made, taker), (Some(m), Some(t))
                        if self.is_within(t.by, m) && !t.wrote.iter().any(|w| self.is_within(*w, m)))
            });
        let fault = match breaking {
            Some((_, f, _)) => f,
            None if all_kept => return None,
            None => &recent.back()?.1,
        };
        Some(match fault {
            Fault::JsOutOfMemory => {
                EngineError::JsOutOfMemory("it ran out of script memory while it was made".into())
            }
            Fault::Panic(m) => EngineError::Panic(format!("a panic while it was made: {m}")),
            _ => return None,
        })
    }

    /// Whether `obj` is `root` or under it, by what owns or shows it: the
    /// walk [`Engine::boundaries_around`] takes.
    fn is_within(&self, obj: ObjectId, root: ObjectId) -> bool {
        self.untrack(|| {
            let mut cur = obj;
            for _ in 0..crate::boundary::MAX_DEPTH {
                if cur == root {
                    return true;
                }
                match self.owner(cur).or_else(|| self.visual_parent(cur)) {
                    Some(p) => cur = p,
                    None => return false,
                }
            }
            false
        })
    }

    /// The wait for [`Engine::run_again_after`] dropped once nothing cut
    /// short is left to run again: a boundary that took the fault threw
    /// those bindings away with its tree, and makes its own tries.
    pub(crate) fn drop_idle_run_again(&self) {
        let r = self.extension::<RunAgain>();
        let (Some(node), Some(timer)) = (r.node.get(), r.timer.get()) else {
            return;
        };
        if !self.inner.graph.has_observers(node) {
            self.cancel_call(timer);
            r.timer.set(None);
            r.full.set(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// What happens to something that faults over and over: when, after
    /// each try, the next fault comes.
    #[derive(Clone, Debug)]
    enum Step {
        /// It faults this long after it was tried.
        Faults(Duration),
        /// It stays up this long, then faults.
        Lasts(Duration),
    }

    fn step() -> impl Strategy<Value = Step> {
        prop_oneof![
            (0..SECOND_CHANCE.as_millis() as u64)
                .prop_map(|ms| Step::Faults(Duration::from_millis(ms))),
            (SECOND_CHANCE.as_millis() as u64..10 * SECOND_CHANCE.as_millis() as u64)
                .prop_map(|ms| Step::Lasts(Duration::from_millis(ms))),
        ]
    }

    proptest! {
        /// Run against a model of the state machine: every fault is followed
        /// by a try (never a last time), a fault after something that lasted
        /// is tried again at once, and a streak of quick faults waits twice
        /// as long each time, from a second up to a minute.
        #[test]
        fn it_always_tries_again_and_waits_as_the_model_says(
            steps in proptest::collection::vec(step(), 1..40),
        ) {
            let mut b = Backoff::default();
            let mut now = Time::ZERO + Duration::from_secs(1);
            // The first try is the application's own, not counted.
            let mut model_streak: Option<u32> = None;
            for s in steps {
                let (quick, after) = match s {
                    Step::Faults(d) => (true, d),
                    Step::Lasts(d) => (false, d),
                };
                now += after;
                let wait = b.fault(now);
                let streak = match (model_streak, quick) {
                    (Some(n), true) => n + 1,
                    _ => 0,
                };
                let expected = if streak == 0 {
                    Duration::ZERO
                } else {
                    Duration::from_secs(1u64 << (streak - 1).min(6)).min(LONGEST_WAIT)
                };
                prop_assert_eq!(wait, expected);
                prop_assert!(wait <= LONGEST_WAIT);
                now += wait;
                b.trying(now);
                model_streak = Some(streak);
            }
        }

        /// What faults at once every time is tried at most once a minute
        /// once the waits are long, and still tried.
        #[test]
        fn a_runaway_is_tried_at_a_bounded_rate(n in 8u32..200) {
            let mut b = Backoff::default();
            let mut now = Time::ZERO;
            let mut tries = Vec::new();
            for _ in 0..n {
                now += b.fault(now);
                b.trying(now);
                tries.push(now);
            }
            prop_assert_eq!(tries.len() as u32, n);
            for w in tries.windows(2).skip(7) {
                prop_assert_eq!(w[1].saturating_since(w[0]), LONGEST_WAIT);
            }
        }
    }

    /// What happens around a binding that a full heap can cut short.
    #[derive(Clone, Debug)]
    enum Op {
        /// The heap fills: the binding's next run is cut short.
        Fill,
        /// It has room again.
        Free,
        /// Time passes, and the timers due run.
        Wait(u64),
        /// Something reads the binding.
        Read,
    }

    fn op() -> impl Strategy<Value = Op> {
        prop_oneof![
            Just(Op::Fill),
            Just(Op::Free),
            (0u64..90_000).prop_map(Op::Wait),
            Just(Op::Read),
        ]
    }

    /// Runs `ops` against a model: a binding a resource fault cut short
    /// keeps its value, is run again (when read) once the wait is over and
    /// not before, always has a try ahead of it no further off than
    /// [`LONGEST_WAIT`], and gives its value once there is room.
    fn runs_again_as_the_model_says(ops: &[Op]) -> Result<(), TestCaseError> {
        use alloc::rc::Rc;

        use ljos_runtime::{Clock, MAX_TIMER_SLACK, VirtualClock};

        let e = Engine::new();
        let clock = VirtualClock::new();
        e.set_clock(Rc::new(clock.clone()));
        let full = Rc::new(Cell::new(false));
        let runs = Rc::new(Cell::new(0u32));
        let g = &e.inner.graph;
        let (f, r, me) = (full.clone(), runs.clone(), e.clone());
        // Cut short, it reads nothing: what a binding whose script did
        // not load does.
        let b = g
            .binding(g.root(), Value::Int(0), move |_| {
                r.set(r.get() + 1);
                if f.get() {
                    me.run_again_after(None, &[], &Fault::JsOutOfMemory);
                    Value::Int(-1)
                } else {
                    Value::Int(1)
                }
            })
            .unwrap();
        let (mut m_full, mut stale, mut value, mut m_runs) = (false, true, 0, 0);
        // When the try is due, by the waits `Backoff` is tested for above.
        // Not read off `next_timer_deadline`: that is when the host must
        // wake at the latest, up to `MAX_TIMER_SLACK` after a timer is due,
        // and a turn made in between fires it.
        let (mut m_backoff, mut m_try) = (Backoff::default(), None::<Time>);
        for (i, op) in ops.iter().enumerate() {
            match *op {
                Op::Fill => {
                    full.set(true);
                    m_full = true;
                }
                Op::Free => {
                    full.set(false);
                    m_full = false;
                }
                Op::Wait(ms) => {
                    let to = clock.now() + Duration::from_millis(ms);
                    clock.set(to);
                    e.advance_timers(to);
                    if m_try.is_some_and(|at| at <= to) {
                        m_try = None;
                        m_backoff.trying(to);
                        stale = true;
                    }
                }
                Op::Read => {
                    let v = g.get(b);
                    if stale {
                        m_runs += 1;
                        value = if m_full { -1 } else { 1 };
                        stale = false;
                        if m_full {
                            let now = clock.now();
                            m_try = Some(now + m_backoff.fault(now));
                        }
                    }
                    prop_assert_eq!(v, Value::Int(value), "op {}, {:?}", i, op);
                    prop_assert_eq!(runs.get(), m_runs, "op {}, {:?}", i, op);
                }
            }
            // What a failure here needs to be read by: shrinking may stop
            // before it dropped the ops that come after the one that failed.
            let wake = e.next_timer_deadline();
            let saw = || {
                let r = e.extension::<RunAgain>();
                format!(
                    "after op {i}, {op:?}, at {:?}: the model's try is at {m_try:?}, the \
                     engine wakes at {wake:?}, with its timer {:?}, {:?} and {} observers \
                     of the run-again node",
                    clock.now(),
                    r.timer.get(),
                    r.backoff.get(),
                    r.node.get().map_or(0, |n| g.observers(n).len()),
                )
            };
            match m_try {
                // Never given up on, never put off past a minute.
                Some(at) => {
                    prop_assert!(
                        wake.is_some_and(|w| at <= w && w <= at + MAX_TIMER_SLACK),
                        "a binding cut short has no try ahead when it is due, {}",
                        saw()
                    );
                    prop_assert!(
                        at.saturating_since(clock.now()) <= LONGEST_WAIT,
                        "a try is too far off, {}",
                        saw()
                    );
                }
                None => prop_assert!(wake.is_none(), "a try nothing waits for, {}", saw()),
            }
        }
        // Room again: at the next try, it gives its value.
        full.set(false);
        if let Some(due) = e.next_timer_deadline() {
            clock.set(due);
            e.advance_timers(clock.now());
        }
        prop_assert_eq!(g.get(b), Value::Int(1));
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn a_binding_cut_short_runs_again_as_the_model_says(
            ops in proptest::collection::vec(op(), 1..40),
        ) {
            runs_again_as_the_model_says(&ops)?;
        }
    }

    /// A turn the host makes for something else, between when a try is due
    /// and when the host would have woken for it, makes the try.
    #[test]
    fn a_try_is_made_by_any_turn_once_it_is_due() {
        for ms in 998..=1006 {
            let ops = [
                Op::Fill,
                Op::Read,
                Op::Wait(0),
                Op::Read,
                // The second try is due 1000 ms after the first.
                Op::Wait(ms),
                Op::Read,
            ];
            if let Err(e) = runs_again_as_the_model_says(&ops) {
                panic!("a turn {ms} ms after the first try: {e}");
            }
        }
    }

    /// What fails every time is tried a minute apart in the end, by any
    /// turn made from then on.
    #[test]
    fn a_try_is_made_a_minute_after_the_last_at_the_longest() {
        let mut ops = Vec::from([Op::Fill, Op::Read]);
        for s in [0, 1, 2, 4, 8, 16, 32, 60, 60] {
            if s > 0 {
                ops.extend([Op::Wait(s * 1000 - 1), Op::Read, Op::Wait(1), Op::Read]);
            } else {
                ops.extend([Op::Wait(0), Op::Read]);
            }
        }
        if let Err(e) = runs_again_as_the_model_says(&ops) {
            panic!("{e}");
        }
    }

    #[test]
    fn waits_double_from_a_second_to_a_minute() {
        let waits: Vec<u64> = (0..10).map(|n| wait_for(n).as_secs()).collect();
        assert_eq!(waits, [0, 1, 2, 4, 8, 16, 32, 60, 60, 60]);
        assert_eq!(wait_for(u32::MAX), LONGEST_WAIT);
    }
}
