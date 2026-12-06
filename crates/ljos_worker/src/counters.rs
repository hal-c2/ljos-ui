//! What a worker and its owner share: the flags that stop it, and the
//! counters an observer reads.
//!
//! Everything is an atomic, written by whichever side does the thing it
//! counts, so an observer on any thread reads a worker without asking it
//! and without stopping it. The counts are each exact; read together they
//! are a moment's, not one instant's.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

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
    pub(crate) capacity: usize,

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

    pub(crate) sent: AtomicU64,
    pub(crate) refused: AtomicU64,
    pub(crate) drained: AtomicU64,
    pub(crate) depth: AtomicUsize,
    pub(crate) wakes: AtomicU64,
    pub(crate) faults: AtomicU64,
    pub(crate) heap_bytes: AtomicU64,
    /// `drained` when the worker last ran out of messages; [`NEVER`] before
    /// it first did. At rest while it is at least `sent`.
    pub(crate) rested: AtomicU64,
}

/// [`Shared::rested`] before the worker first ran out of messages.
pub(crate) const NEVER: u64 = u64::MAX;

impl Shared {
    pub(crate) fn new(id: WorkerId, label: String, thread_name: String, capacity: usize) -> Self {
        Self {
            id,
            label,
            thread_name,
            capacity,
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
            refused: AtomicU64::new(0),
            drained: AtomicU64::new(0),
            depth: AtomicUsize::new(0),
            wakes: AtomicU64::new(0),
            faults: AtomicU64::new(0),
            heap_bytes: AtomicU64::new(0),
            rested: AtomicU64::new(NEVER),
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
            && self.depth.load(Ordering::Acquire) == 0
            && rested >= self.sent.load(Ordering::Acquire)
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
    pub(crate) fn queuing(&self) {
        // `depth` first: the worker, which counts it down when it takes
        // the message, never sees it below zero.
        self.depth.fetch_add(1, Ordering::Relaxed);
        self.sent.fetch_add(1, Ordering::AcqRel);
    }

    /// Takes back [`Shared::queuing`] for a message the inbox refused.
    pub(crate) fn not_queued(&self) {
        self.sent.fetch_sub(1, Ordering::AcqRel);
        self.depth.fetch_sub(1, Ordering::Relaxed);
    }

    pub(crate) fn bump(counter: &AtomicU64) {
        counter.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn stats(&self) -> WorkerStats {
        WorkerStats {
            capacity: self.capacity,
            depth: self.depth.load(Ordering::Relaxed),
            sent: self.sent.load(Ordering::Relaxed),
            refused: self.refused.load(Ordering::Relaxed),
            drained: self.drained.load(Ordering::Relaxed),
            wakes: self.wakes.load(Ordering::Relaxed),
            faults: self.faults.load(Ordering::Relaxed),
            heap_bytes: self.heap_bytes.load(Ordering::Relaxed),
            // The script's own top level is not a message: a reader that
            // waits for a message to run must not see its load as one.
            running: !matches!(self.running.load(Ordering::Acquire), 0 | LOADING),
            ready: self.ready.load(Ordering::Acquire),
            alive: self.alive.load(Ordering::Acquire),
        }
    }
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
    /// Messages refused: the inbox was full.
    pub refused: u64,
    /// Messages the worker took out of its inbox.
    pub drained: u64,
    /// Times the thread woke from waiting for a message. A burst that finds
    /// it awake wakes it once.
    pub wakes: u64,
    /// Out-of-memory, time-limit and panic faults ([`crate::WorkerFault`]).
    pub faults: u64,
    /// What the heap held, measured when the worker last ran out of
    /// messages. 0 before its first.
    pub heap_bytes: u64,
    /// Whether it is handling a message now.
    pub running: bool,
    /// Whether its script has run and it handles messages.
    pub ready: bool,
    /// Whether its thread runs.
    pub alive: bool,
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
        shared.depth.fetch_sub(1, Ordering::Relaxed);
        Shared::bump(&shared.drained);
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
}
