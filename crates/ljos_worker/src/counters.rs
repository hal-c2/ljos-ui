//! What a worker and its owner share: the flags that stop it, and the
//! counters an observer reads.
//!
//! Everything is an atomic, written by whichever side does the thing it
//! counts, so an observer on any thread reads a worker without asking it
//! and without stopping it. The counts are each exact; read together they
//! are a moment's, not one instant's, but read in the order
//! [`Shared::counts`] reads them they still add up: what shows taken or
//! waiting was sent (#1316).
//!
//! What only an observer reads (refusals, wakes, faults, the heap) moves
//! only while one is attached ([`ljos_runtime::observe::is_enabled`]), as
//! the UI thread's own mailboxes count: one relaxed load per event
//! otherwise. What the worker's own rest is judged by (sent, drained, the
//! depth) always moves. The script's time is counted only while a client
//! records ([`WorkerProbe::set_profiled`]).

use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ljos_runtime::observe::{self, MailboxKind, MailboxProbe, MailboxSample};
use tokio::sync::Notify;

use crate::WorkerId;

/// [`Shared::running`] while the script's top level runs.
pub(crate) const LOADING: u64 = u64::MAX;

pub(crate) struct Shared {
    pub(crate) id: WorkerId,
    /// The script's name, as faults and warnings name it.
    pub(crate) label: String,
    /// `ljos-worker-N`.
    pub(crate) thread_name: String,
    /// What an observer lists its inbox by ([`crate::WorkerConfig::name`]).
    pub(crate) mailbox: String,
    pub(crate) capacity: usize,
    /// Set when the owner let go of the inbox and the worker only finishes
    /// what it holds: nobody sends to it any more.
    pub(crate) retired: AtomicBool,

    /// Set when the worker is to end now: whatever runs is interrupted and
    /// whatever waits in its inbox is dropped.
    pub(crate) stop: AtomicBool,
    /// Wakes a reply that waits for room in the UI inbox when `stop` or
    /// `cut` is set. `notify_one` keeps a permit, so a wait that starts
    /// after either returns at once; one woken for nothing waits again.
    pub(crate) wake: Notify,
    /// Messages up to this number are interrupted: the one running when the
    /// owner moved on to another script (see `Worker::retire`). 0: none.
    pub(crate) cut: AtomicU64,
    /// Past this many nanoseconds after `born`, whatever runs is cut off,
    /// the script's first run too: the grace a retirement gave the worker
    /// (see `Worker::retire_within`). 0: no such limit.
    pub(crate) cut_after: AtomicU64,
    pub(crate) born: Instant,
    /// The number of the message being handled, counted from 1;
    /// [`LOADING`] while the script itself runs; 0 while the worker waits.
    pub(crate) running: AtomicU64,
    pub(crate) ready: AtomicBool,
    pub(crate) alive: AtomicBool,
    /// Set by the first refusal of a full inbox, cleared when the worker
    /// has caught up: one warning a spell, however many are refused in it.
    pub(crate) full_spell: AtomicBool,

    /// Messages counted on their way into the inbox, refused ones too:
    /// it only grows, so a reader that loads it last never finds less sent
    /// than it found taken or waiting. What was sent is this less
    /// `unsent` ([`Shared::counts`]).
    pub(crate) sent: AtomicU64,
    /// Of `sent`, the messages the inbox refused after all.
    pub(crate) unsent: AtomicU64,
    pub(crate) refused: AtomicU64,
    pub(crate) drained: AtomicU64,
    pub(crate) depth: AtomicUsize,
    pub(crate) wakes: AtomicU64,
    pub(crate) faults: AtomicU64,
    pub(crate) heap_bytes: AtomicU64,
    /// `drained` when the worker last ran out of messages; [`NEVER`] before
    /// it first did. At rest while it is at least what was sent: `sent`
    /// less `unsent` ([`Shared::counts`]).
    pub(crate) rested: AtomicU64,

    /// Which recording of the script's time this is: odd while one runs.
    /// A client records while it records the engine's bindings and
    /// handlers, so that a worker's handler is measured by the same
    /// recording. Each start and each stop moves it on, so a message
    /// knows whether the recording it began in is still the one running
    /// when it ends.
    pub(crate) recording: AtomicU64,
    /// What the recording counted. Locked only while one runs: once a
    /// message, and by a start, a stop or a reader.
    pub(crate) script: Mutex<ScriptTimes>,
    /// Stops each message after it read the recording and before it is
    /// said to run, until the test lets it go: what a message reads before
    /// that point and what after is then told apart by the test, not by
    /// how fast threads happen to run.
    #[cfg(test)]
    pub(crate) hold: Mutex<Option<Hold>>,
}

/// [`Shared::hold`]: says the number of each message held, and waits for
/// one `go` per message.
#[cfg(test)]
pub(crate) struct Hold {
    pub(crate) at: std::sync::mpsc::Sender<u64>,
    pub(crate) go: std::sync::mpsc::Receiver<()>,
}

/// The script's time over one recording ([`Shared::recording`]).
#[derive(Clone, Copy, Default)]
pub(crate) struct ScriptTimes {
    pub(crate) took: Duration,
    pub(crate) runs: u64,
    pub(crate) longest: Duration,
}

/// [`Shared::rested`] before the worker first ran out of messages.
pub(crate) const NEVER: u64 = u64::MAX;

impl Shared {
    pub(crate) fn new(
        id: WorkerId,
        label: String,
        thread_name: String,
        mailbox: String,
        capacity: usize,
    ) -> Self {
        Self {
            id,
            label,
            thread_name,
            mailbox,
            capacity,
            retired: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            wake: Notify::new(),
            cut: AtomicU64::new(0),
            cut_after: AtomicU64::new(0),
            born: Instant::now(),
            running: AtomicU64::new(0),
            ready: AtomicBool::new(false),
            alive: AtomicBool::new(true),
            full_spell: AtomicBool::new(false),
            sent: AtomicU64::new(0),
            unsent: AtomicU64::new(0),
            refused: AtomicU64::new(0),
            drained: AtomicU64::new(0),
            depth: AtomicUsize::new(0),
            wakes: AtomicU64::new(0),
            faults: AtomicU64::new(0),
            heap_bytes: AtomicU64::new(0),
            rested: AtomicU64::new(NEVER),
            recording: AtomicU64::new(0),
            script: Mutex::new(ScriptTimes::default()),
            #[cfg(test)]
            hold: Mutex::new(None),
        }
    }

    /// Waits before message `seq` is said to run while a test holds it.
    #[cfg(test)]
    pub(crate) fn held(&self, seq: u64) {
        let hold = self.hold.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(hold) = hold.as_ref()
            && hold.at.send(seq).is_ok()
        {
            // A test that let go of `go` holds nothing more.
            let _ = hold.go.recv();
        }
    }

    /// Whether the worker has nothing to do: it has handled every message
    /// it took, its replies are sent, and it waits for the next; or it has
    /// ended. Its replies may still wait in the UI inbox.
    pub(crate) fn at_rest(&self) -> bool {
        if !self.alive.load(Ordering::Acquire) {
            return true;
        }
        let rested = self.rested.load(Ordering::Acquire);
        // `sent` counts a message before it is queued, so one the worker
        // has taken is never missing from it; `depth` covers one queued
        // while the worker last rested.
        rested != NEVER
            && self.running.load(Ordering::Acquire) == 0
            && self.depth.load(Ordering::SeqCst) == 0
            && rested >= self.counts().sent
    }

    pub(crate) fn stopping(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    /// Ends the worker: interrupts its script, and a reply that waits for
    /// room.
    pub(crate) fn request_stop(&self) {
        self.stop.store(true, Ordering::Release);
        self.wake.notify_one();
    }

    /// Cuts off the message running now, if any: what a retirement does.
    /// The script's own first run is not cut: the messages sent before the
    /// owner moved on are still answered by it, as Qt answers them. A
    /// reply of the cut message that waits for room is woken, to be
    /// dropped: the owner that would read it has moved on.
    pub(crate) fn cut_running(&self) {
        let running = self.running.load(Ordering::Acquire);
        if running != LOADING {
            self.cut.store(running, Ordering::Release);
            self.wake.notify_one();
        }
    }

    /// Cuts off whatever runs once `grace` has passed from now.
    pub(crate) fn cut_within(&self, grace: Duration) {
        let at = self.born.elapsed().saturating_add(grace).as_nanos();
        // At least 1: 0 means no limit.
        let at = u64::try_from(at).unwrap_or(u64::MAX).max(1);
        self.cut_after.store(at, Ordering::Release);
    }

    /// Whether the message running now was cut off by a retirement, or a
    /// retirement's grace has run out while it runs.
    pub(crate) fn cut_off(&self) -> bool {
        let running = self.running.load(Ordering::Acquire);
        if running == 0 {
            return false;
        }
        let cut = self.cut.load(Ordering::Acquire);
        if cut != 0 && running <= cut {
            return true;
        }
        // Only a retired worker reads the clock here.
        let after = self.cut_after.load(Ordering::Acquire);
        after != 0 && self.born.elapsed().as_nanos() >= u128::from(after)
    }

    /// Counts a message `Worker::put` is about to queue, before the worker
    /// can take it: a rest is never read between the queue and the count.
    ///
    /// Both move before the worker can take the message, so it never counts
    /// `depth` below zero; `sent` first, so that no reader finds a message
    /// waiting that was not sent ([`Shared::counts`]).
    pub(crate) fn queuing(&self) {
        self.sent.fetch_add(1, Ordering::SeqCst);
        self.depth.fetch_add(1, Ordering::SeqCst);
    }

    /// Takes back [`Shared::queuing`] for a message the inbox refused:
    /// out of `depth` first, then counted unsent, the reverse of how it
    /// came in.
    pub(crate) fn not_queued(&self) {
        self.depth.fetch_sub(1, Ordering::SeqCst);
        self.unsent.fetch_add(1, Ordering::SeqCst);
    }

    /// Counts a message the worker took out of its inbox: out of `depth`
    /// first, then drained.
    pub(crate) fn took(&self) {
        self.depth.fetch_sub(1, Ordering::SeqCst);
        self.drained.fetch_add(1, Ordering::SeqCst);
    }

    /// What was sent, taken and is waiting, read so that they add up
    /// however the owner and the worker move between the loads (#1316).
    /// Each count is loaded after every count that moves before it on a
    /// message's way: `unsent` first (one read early only makes `sent` the
    /// larger), then `drained`, then `depth`, then `sent`, which the
    /// others only follow. So whatever shows taken or waiting was counted
    /// sent by the time `sent` is read: `drained + depth <= sent`.
    pub(crate) fn counts(&self) -> Counts {
        let unsent = self.unsent.load(Ordering::SeqCst);
        seam::reached(1);
        let drained = self.drained.load(Ordering::SeqCst);
        seam::reached(2);
        let depth = self.depth.load(Ordering::SeqCst);
        seam::reached(3);
        let sent = self.sent.load(Ordering::SeqCst);
        Counts {
            sent: sent.saturating_sub(unsent),
            drained,
            depth,
        }
    }

    /// Counts what only an observer reads, while one is attached.
    pub(crate) fn count(counter: &AtomicU64) {
        if observe::is_enabled() {
            counter.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The recording a message beginning now is counted in, if one runs.
    /// One load while none does.
    pub(crate) fn recording(&self) -> Option<u64> {
        let recording = self.recording.load(Ordering::Acquire);
        (recording % 2 == 1).then_some(recording)
    }

    /// Counts the time of a message begun in `recording`, if that
    /// recording still runs. One open when a recording starts or stops
    /// ends unseen, as a run does in the engine's own recording: a
    /// recording holds only what ran inside it.
    pub(crate) fn record_script(&self, recording: u64, took: Duration) {
        // A counter's lock is never held across a panic that matters.
        let mut times = self.script.lock().unwrap_or_else(PoisonError::into_inner);
        // Read under the lock a start or a stop moves it under.
        if self.recording.load(Ordering::Relaxed) != recording {
            return;
        }
        times.took = times.took.saturating_add(took);
        times.runs += 1;
        times.longest = times.longest.max(took);
    }

    /// Starts or stops counting the script's time. Starting starts afresh,
    /// as the engine's own recording does; asking for what already holds
    /// changes nothing.
    pub(crate) fn set_profiled(&self, on: bool) {
        let mut times = self.script.lock().unwrap_or_else(PoisonError::into_inner);
        let recording = self.recording.load(Ordering::Relaxed);
        if (recording % 2 == 1) == on {
            return;
        }
        if on {
            *times = ScriptTimes::default();
        }
        self.recording
            .store(recording.wrapping_add(1), Ordering::Release);
    }

    pub(crate) fn stats(&self) -> WorkerStats {
        let times = *self.script.lock().unwrap_or_else(PoisonError::into_inner);
        let Counts {
            sent,
            drained,
            depth,
        } = self.counts();
        WorkerStats {
            capacity: self.capacity,
            depth,
            sent,
            refused: self.refused.load(Ordering::Relaxed),
            drained,
            wakes: self.wakes.load(Ordering::Relaxed),
            faults: self.faults.load(Ordering::Relaxed),
            heap_bytes: self.heap_bytes.load(Ordering::Relaxed),
            // The script's own top level is not a message: a reader that
            // waits for a message to run must not see its load as one.
            running: !matches!(self.running.load(Ordering::Acquire), 0 | LOADING),
            ready: self.ready.load(Ordering::Acquire),
            alive: self.alive.load(Ordering::Acquire),
            retired: self.retired.load(Ordering::Acquire),
            profiled: self.recording().is_some(),
            script: times.took,
            script_runs: times.runs,
            longest_script: times.longest,
        }
    }
}

/// A worker's inbox as an observer lists it beside the UI thread's
/// mailboxes ([`ljos_runtime::observe::mailboxes`]).
impl MailboxProbe for Shared {
    fn sample(self: Arc<Self>, peek: usize) -> Option<MailboxSample> {
        if !self.alive.load(Ordering::Acquire) {
            return None;
        }
        let Counts {
            sent,
            drained,
            depth,
        } = self.counts();
        Some(MailboxSample {
            name: Cow::Owned(self.mailbox.clone()),
            kind: MailboxKind::Inbox,
            thread: Some(Cow::Owned(self.thread_name.clone())),
            capacity: self.capacity,
            depth,
            // The queue keeps no time a message was put in it, and stamping
            // each one would cost every send a clock read.
            oldest: None,
            sent,
            refused: self.refused.load(Ordering::Relaxed),
            // A worker's inbox neither replaces nor evicts: it refuses.
            replaced: 0,
            evicted: 0,
            drained,
            // The owner is its one sender, until it retires the worker.
            senders: usize::from(!self.retired.load(Ordering::Acquire)),
            // The owner is the UI thread, which never waits for room.
            waiting: 0,
            // Every message is the script's: one kind.
            kinds: if depth > 0 {
                vec![("message", depth)]
            } else {
                Vec::new()
            },
            peek: vec!["message"; depth.min(peek)],
        })
    }
}

/// [`Shared::counts`]: what was sent, taken and is waiting, adding up.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Counts {
    pub(crate) sent: u64,
    pub(crate) drained: u64,
    pub(crate) depth: usize,
}

/// Between two of a sample's loads: what the owner or the worker can do
/// there a test does there instead, so a sample that adds up only when
/// nothing moves between its loads shows up in one run (#1316). Nothing
/// outside tests.
mod seam {
    #[cfg(test)]
    type At = Option<(u8, Box<dyn FnOnce()>)>;

    #[cfg(test)]
    thread_local! {
        static AT: std::cell::RefCell<At> = const { std::cell::RefCell::new(None) };
    }

    /// Runs `then` once, the next time this thread reaches `point`.
    #[cfg(test)]
    pub(super) fn at(point: u8, then: impl FnOnce() + 'static) {
        AT.with(|at| *at.borrow_mut() = Some((point, Box::new(then))));
    }

    #[cfg(test)]
    pub(super) fn reached(point: u8) {
        let then = AT.with(|at| {
            let mut at = at.borrow_mut();
            if at.as_ref().is_some_and(|(p, _)| *p == point) {
                at.take()
            } else {
                None
            }
        });
        if let Some((_, then)) = then {
            then();
        }
    }

    #[cfg(not(test))]
    #[inline(always)]
    pub(super) fn reached(_point: u8) {}
}

/// A worker's counters at one moment, as an observer lists them (Erlang's
/// observer lists a process's message queue, heap and reductions).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkerStats {
    /// The most messages the inbox holds.
    pub capacity: usize,
    /// Messages waiting now.
    pub depth: usize,
    /// Messages the inbox took.
    pub sent: u64,
    /// Messages refused: the inbox was full. Counted while observed.
    pub refused: u64,
    /// Messages the worker took out of its inbox.
    pub drained: u64,
    /// Times the thread woke from waiting for a message. A burst that finds
    /// it awake wakes it once. Counted while observed.
    pub wakes: u64,
    /// Out-of-memory, time-limit and panic faults ([`crate::WorkerFault`]).
    /// Counted while observed.
    pub faults: u64,
    /// What the heap held, measured when the worker last ran out of
    /// messages while observed. Like the other counts an observer reads,
    /// it is kept when the observer goes: one attached later reads the
    /// last measure until the worker rests again. 0: never measured.
    pub heap_bytes: u64,
    /// Whether it is handling a message now.
    pub running: bool,
    /// Whether its script has run and it handles messages.
    pub ready: bool,
    /// Whether its thread runs.
    pub alive: bool,
    /// Whether its owner has let it go and it only finishes what it holds.
    pub retired: bool,
    /// Whether its script's time is being counted.
    pub profiled: bool,
    /// The time its script spent on messages while counted: from the call
    /// of its handler to the end of the promise jobs it made, less what
    /// it waited for room in the UI inbox. A message open when the
    /// counting starts or stops is not counted.
    pub script: Duration,
    /// The messages that time was counted for.
    pub script_runs: u64,
    /// The longest of them.
    pub longest_script: Duration,
}

/// Reads a worker's counters from any thread, while the worker runs and
/// after it has gone. What an observer's mailbox and process rows are made
/// from.
#[derive(Clone)]
pub struct WorkerProbe(pub(crate) Arc<Shared>);

impl WorkerProbe {
    pub fn stats(&self) -> WorkerStats {
        self.0.stats()
    }

    pub fn id(&self) -> WorkerId {
        self.0.id
    }

    /// The script's name.
    pub fn label(&self) -> &str {
        &self.0.label
    }

    /// `ljos-worker-N`: the worker's thread as the observer's thread rows
    /// list it.
    pub fn thread_name(&self) -> &str {
        &self.0.thread_name
    }

    /// What an observer lists its inbox by ([`crate::WorkerConfig::name`]).
    pub fn mailbox(&self) -> &str {
        &self.0.mailbox
    }

    /// Counts the time its script spends on each message from now on
    /// ([`WorkerStats::script`]), afresh, or stops counting. Off by
    /// default: one flag load a message while off.
    pub fn set_profiled(&self, on: bool) {
        self.0.set_profiled(on);
    }

    /// Whether the worker has handled everything it was sent and sleeps,
    /// or has ended. What it sent back may not have been delivered yet.
    /// [`crate::WorkerConfig::on_rest`] is told each time it comes to rest.
    pub fn at_rest(&self) -> bool {
        self.0.at_rest()
    }
}

impl std::fmt::Debug for WorkerProbe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkerProbe")
            .field("id", &self.0.id)
            .field("label", &self.0.label)
            .field("thread", &self.0.thread_name)
            .field("stats", &self.0.stats())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rested_worker() -> Shared {
        let shared = Shared::new(
            WorkerId {
                owner: 1,
                generation: 1,
            },
            "a.js".to_owned(),
            "ljos-worker-1".to_owned(),
            "a.js".to_owned(),
            4,
        );
        // It ran out of messages once, and nothing was sent since.
        shared.rested.store(0, Ordering::Release);
        shared
    }

    #[test]
    fn a_message_in_the_inbox_that_sent_does_not_count_yet_is_no_rest() {
        let shared = rested_worker();
        assert!(shared.at_rest());
        // `Worker::put` between its queue and its count.
        shared.depth.fetch_add(1, Ordering::Relaxed);
        assert!(!shared.at_rest());
    }

    #[test]
    fn a_message_the_worker_took_before_put_returned_is_no_rest() {
        let shared = rested_worker();
        shared.queuing();
        // The worker takes it at once and has not set it running yet.
        shared.took();
        assert!(!shared.at_rest());
    }

    #[test]
    fn a_refused_message_counts_as_never_sent() {
        let shared = rested_worker();
        shared.queuing();
        shared.not_queued();
        assert_eq!(shared.stats().sent, 0);
        assert_eq!(shared.stats().depth, 0);
        assert!(shared.at_rest());
    }

    fn worker() -> Arc<Shared> {
        Arc::new(rested_worker())
    }

    /// What a sample shows taken or waiting was sent (#1316).
    fn adds_up(s: &MailboxSample) -> bool {
        s.drained + s.depth as u64 <= s.sent
    }

    /// A message put and taken between any two of a sample's loads is
    /// never counted drained but not sent.
    #[test]
    fn a_message_taken_while_a_sample_reads_adds_up() {
        for point in [1, 2, 3] {
            let shared = worker();
            let other = Arc::clone(&shared);
            seam::at(point, move || {
                other.queuing();
                other.took();
            });
            let s = Arc::clone(&shared).sample(0).unwrap();
            assert!(adds_up(&s), "at {point}: {s:?}");
        }
    }

    /// A message refused between any two of a sample's loads is never
    /// counted waiting but not sent.
    #[test]
    fn a_message_refused_while_a_sample_reads_adds_up() {
        for point in [1, 2, 3] {
            let shared = worker();
            shared.queuing();
            let other = Arc::clone(&shared);
            seam::at(point, move || other.not_queued());
            let s = Arc::clone(&shared).sample(0).unwrap();
            assert!(adds_up(&s), "at {point}: {s:?}");
        }
    }
}
