//! Bounded, coalescing mailbox into the UI thread (ARCHITECTURE.md 3.3).
//!
//! Any thread or tokio task holds a [`UiHandle`]; the UI thread owns the single
//! [`UiInbox`]. The payload type `M` is a parameter so the engine defines its
//! own message enum (`Service`, `Model`, `Reload`, ...) without this crate
//! knowing about it.
//!
//! # Why a `std::sync::Mutex`
//!
//! The critical section is a `VecDeque` push or pop and one `HashMap` probe,
//! tens of nanoseconds. The UI thread takes the lock once per message and never
//! while running a handler, so senders are never blocked behind user code. A
//! lock-free queue would not add anything for this hold time and could not
//! support in-place coalescing. The UI thread never waits on a condvar or
//! polls: it sleeps in the shell's event loop and the [`WakeHook`] is the
//! only thing that wakes it. A poisoned lock is recovered, because every mutation
//! leaves the queue consistent and a sender's panic must not take the UI down.
//! Replaced or rejected payloads are dropped outside the lock, since `M::drop`
//! is arbitrary code.
//!
//! # Waiting for room
//!
//! A sender that must not lose a message (an ordered event stream, a file
//! watcher, a child process's output) has no right answer to
//! [`SendError::Full`] except to wait. [`UiHandle::send_blocking`] waits on a
//! condvar and [`UiHandle::send_async`] registers a task waker, both under the
//! queue's lock, and [`UiInbox::drain`] signals them as it frees slots. Only
//! senders wait; a drain that finds no one waiting pays one length check per
//! message. A sender that would rather drop keeps [`UiHandle::send`]'s fast
//! failure, and a latest-value stream keeps [`UiHandle::send_coalesced`].
//!
//! # Wake protocol
//!
//! The hook fires once per transition from empty to non-empty, decided under
//! the lock, so it is exact: no lost wake-up and no hook call per message. If a
//! budgeted [`UiInbox::drain`] leaves messages behind it re-arms the hook, so a
//! partially drained inbox always schedules another frame.
//!
//! The sender's hook runs before the lock is let go. A drain pops under the
//! same lock, so it never takes a message whose wake is still to come: a
//! sender paused between the two would otherwise wake the UI thread after
//! the message was handled, for a frame with nothing in it, while the
//! application is idle.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use thiserror::Error;

use crate::batch::{self, BatchPolicy, BatchSender, UiBatch};
use crate::observe::{self, MailboxKind, MailboxProbe, MailboxSample};
use crate::time::Clock;

pub use crate::WakeHook;

/// Identifies a stream of "latest value wins" messages (a progress bar, a
/// scroll position, a model snapshot). Chosen by the sender.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CoalesceKey(pub u64);

impl From<u64> for CoalesceKey {
    fn from(v: u64) -> Self {
        Self(v)
    }
}

/// Why a send failed. The rejected message is handed back.
#[derive(Error)]
pub enum SendError<M> {
    /// The inbox is at capacity. Back-pressure: drop, retry later or coalesce.
    #[error("UI inbox is full")]
    Full(M),
    /// The [`UiInbox`] was dropped. The receiver is gone for good.
    #[error("UI inbox is disconnected")]
    Disconnected(M),
}

impl<M> SendError<M> {
    pub fn into_inner(self) -> M {
        match self {
            Self::Full(m) | Self::Disconnected(m) => m,
        }
    }

    pub fn is_full(&self) -> bool {
        matches!(self, Self::Full(_))
    }

    pub fn is_disconnected(&self) -> bool {
        matches!(self, Self::Disconnected(_))
    }
}

// Manual so `M` need not be `Debug`.
impl<M> fmt::Debug for SendError<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full(_) => f.write_str("Full(..)"),
            Self::Disconnected(_) => f.write_str("Disconnected(..)"),
        }
    }
}

struct Slot<M> {
    key: Option<CoalesceKey>,
    msg: M,
    /// When it was queued, kept only while observed: an observer asks how
    /// long the front message has waited.
    at: Option<Instant>,
}

/// FIFO with O(1) in-place replacement by key. Slots are only ever pushed at
/// the back and popped from the front, so a slot's sequence number minus
/// `front_seq` is its index.
struct Queue<M> {
    slots: VecDeque<Slot<M>>,
    front_seq: u64,
    keyed: HashMap<CoalesceKey, u64>,
    closed: bool,
    /// Threads in [`UiHandle::send_blocking`] waiting for a free slot.
    blocked: usize,
    /// Tasks in [`UiHandle::send_async`] waiting for a free slot.
    wakers: Vec<Waker>,
}

impl<M> Queue<M> {
    fn push_back(&mut self, key: Option<CoalesceKey>, msg: M) {
        if let Some(k) = key {
            self.keyed
                .insert(k, self.front_seq + self.slots.len() as u64);
        }
        let at = observe::is_enabled().then(Instant::now);
        self.slots.push_back(Slot { key, msg, at });
    }

    fn pop_front(&mut self) -> Option<M> {
        let slot = self.slots.pop_front()?;
        self.front_seq += 1;
        if let Some(k) = slot.key {
            self.keyed.remove(&k);
        }
        Some(slot.msg)
    }
}

struct Shared<M> {
    queue: Mutex<Queue<M>>,
    /// Signalled when a slot frees up or the inbox closes, for blocked
    /// senders.
    room: Condvar,
    capacity: usize,
    /// Mirrors `Queue::closed` for lock-free `is_closed`.
    closed: AtomicBool,
    wake: OnceLock<WakeHook>,
    /// The live side streams made from a handle ([`UiHandle::batch`]),
    /// which wake through `wake`: a hook installed late must wake those
    /// that were sent to before it. A stream takes itself out when its
    /// `UiBatch` is dropped, so this holds as many as are alive.
    streams: Mutex<Vec<Weak<dyn batch::Queued>>>,
    /// Set by [`UiInbox::observe_as`].
    watch: OnceLock<Watch<M>>,
    counts: Counts,
    /// The [`UiHandle`]s alive, counted by the handles themselves: the
    /// `Arc`'s count also holds whatever else has the inbox for a moment,
    /// such as another observer's sample of every mailbox (#1620).
    senders: AtomicUsize,
}

/// What an observer knows a mailbox by.
struct Watch<M> {
    name: &'static str,
    kind_of: Option<fn(&M) -> &'static str>,
}

/// Moved only while observed (see [`crate::observe`]).
#[derive(Default)]
struct Counts {
    sent: AtomicU64,
    refused: AtomicU64,
    replaced: AtomicU64,
    drained: AtomicU64,
}

impl Counts {
    fn bump(counter: &AtomicU64) {
        if observe::is_enabled() {
            counter.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl<M> Shared<M> {
    fn lock(&self) -> MutexGuard<'_, Queue<M>> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn streams(&self) -> MutexGuard<'_, Vec<Weak<dyn batch::Queued>>> {
        self.streams.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn fire_wake(&self) {
        if let Some(w) = self.wake.get() {
            w();
        }
    }

    /// Pushes `msg` if there is room, under the lock the caller holds.
    /// `Ok(true)` when the queue was empty before, so the UI needs waking.
    fn try_push(
        &self,
        q: &mut Queue<M>,
        key: Option<CoalesceKey>,
        msg: M,
    ) -> Result<Pushed<M>, SendError<M>> {
        // Checked under the lock: `UiInbox::drop` closes under the same lock,
        // so a message is either delivered to a live inbox or rejected.
        if q.closed {
            return Err(SendError::Disconnected(msg));
        }
        if let Some(k) = key
            && let Some(&seq) = q.keyed.get(&k)
        {
            let idx = (seq - q.front_seq) as usize;
            let old = std::mem::replace(&mut q.slots[idx].msg, msg);
            return Ok(Pushed::Replaced(old));
        }
        if q.slots.len() >= self.capacity {
            return Err(SendError::Full(msg));
        }
        let was_empty = q.slots.is_empty();
        q.push_back(key, msg);
        Ok(Pushed::Queued { was_empty })
    }

    /// Takes the front message and tells waiting senders a slot is free.
    fn pop(&self) -> Option<M> {
        let mut q = self.lock();
        let m = q.pop_front();
        if m.is_some() {
            // Under the lock, as a send counts: see `UiHandle::pushed`.
            Counts::bump(&self.counts.drained);
        }
        if m.is_none() || (q.blocked == 0 && q.wakers.is_empty()) {
            return m;
        }
        if q.blocked > 0 {
            self.room.notify_one();
        }
        // Every task is woken, not one: a woken future may have been
        // dropped, and its wake-up must not be the only one there was.
        let wakers = std::mem::take(&mut q.wakers);
        drop(q);
        for w in wakers {
            w.wake();
        }
        m
    }
}

/// What a successful push did.
enum Pushed<M> {
    Queued {
        was_empty: bool,
    },
    /// The message waiting under the same key, to drop outside the lock.
    Replaced(M),
}

/// Sending side. `Clone + Send + Sync`; works from std threads and async tasks
/// alike. [`UiHandle::send`] and [`UiHandle::send_coalesced`] never block;
/// [`UiHandle::send_blocking`] and [`UiHandle::send_async`] wait for room.
pub struct UiHandle<M> {
    shared: Arc<Shared<M>>,
}

impl<M> UiHandle<M> {
    /// The one way a handle is made, so the count of handles alive is
    /// right however the handle came to be.
    fn of(shared: &Arc<Shared<M>>) -> Self {
        shared.senders.fetch_add(1, Ordering::Relaxed);
        Self {
            shared: Arc::clone(shared),
        }
    }
}

impl<M> Clone for UiHandle<M> {
    fn clone(&self) -> Self {
        Self::of(&self.shared)
    }
}

impl<M> Drop for UiHandle<M> {
    fn drop(&mut self) {
        self.shared.senders.fetch_sub(1, Ordering::Relaxed);
    }
}

impl<M> fmt::Debug for UiHandle<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UiHandle")
            .field("capacity", &self.shared.capacity)
            .field("closed", &self.is_closed())
            .finish()
    }
}

impl<M> UiHandle<M> {
    /// Enqueues `msg`, or fails fast with [`SendError::Full`].
    pub fn send(&self, msg: M) -> Result<(), SendError<M>> {
        self.push(None, msg)
    }

    /// Enqueues `msg` under `key`. If a message with this key is still queued
    /// it is replaced in place, so a flood of updates occupies one slot: once
    /// the first message of a key is queued, the ones after it never report
    /// `Full`. That first one needs a free slot like any other message, and on
    /// a full inbox it reports `Full`.
    ///
    /// Replacement keeps the *position* of the first message, so a coalesced
    /// message may be handled before a plain message sent after it. Use it only
    /// for idempotent latest-value updates.
    pub fn send_coalesced(&self, key: CoalesceKey, msg: M) -> Result<(), SendError<M>> {
        self.push(Some(key), msg)
    }

    /// True once the [`UiInbox`] has been dropped. Senders should stop.
    pub fn is_closed(&self) -> bool {
        self.shared.closed.load(Ordering::Acquire)
    }

    fn push(&self, key: Option<CoalesceKey>, msg: M) -> Result<(), SendError<M>> {
        let shared = &*self.shared;
        let mut q = shared.lock();
        let pushed = shared.try_push(&mut q, key, msg);
        self.pushed(q, pushed)
    }

    /// The rest of a push, from under the lock `q` holds: the UI is woken
    /// before it is let go, so no drain takes the message ahead of its
    /// wake; what was replaced or rejected is dropped after.
    fn pushed(
        &self,
        q: MutexGuard<'_, Queue<M>>,
        pushed: Result<Pushed<M>, SendError<M>>,
    ) -> Result<(), SendError<M>> {
        if matches!(pushed, Ok(Pushed::Queued { was_empty: true })) {
            self.shared.fire_wake();
        }
        // Counted under the lock the drain and a sample take: a sample
        // never finds a message drained or queued that was not yet counted
        // sent (#1316).
        let counts = &self.shared.counts;
        match &pushed {
            Ok(Pushed::Queued { .. }) => Counts::bump(&counts.sent),
            Ok(Pushed::Replaced(_)) => {
                Counts::bump(&counts.sent);
                Counts::bump(&counts.replaced);
            }
            Err(e) if e.is_full() => Counts::bump(&counts.refused),
            Err(_) => {}
        }
        drop(q);
        observe::seam::reached("inbox.send");
        match pushed {
            Ok(Pushed::Queued { .. }) => {}
            Ok(Pushed::Replaced(old)) => drop(old),
            Err(e) => return Err(e),
        }
        Ok(())
    }

    /// Enqueues `msg`, waiting for a free slot when the inbox is full. For a
    /// sender that must not lose messages and has a thread to spare: it sleeps
    /// on a condvar that [`UiInbox::drain`] signals, without spinning. The
    /// only error is [`SendError::Disconnected`], also when the inbox is
    /// dropped while this waits.
    ///
    /// Never call it on the thread that drains the inbox (the UI thread): with
    /// the inbox full it would wait for itself.
    pub fn send_blocking(&self, msg: M) -> Result<(), SendError<M>> {
        let shared = &*self.shared;
        let mut q = shared.lock();
        let mut msg = msg;
        loop {
            match shared.try_push(&mut q, None, msg) {
                Err(SendError::Full(back)) => msg = back,
                other => return self.pushed(q, other),
            }
            q.blocked += 1;
            q = shared.room.wait(q).unwrap_or_else(|e| e.into_inner());
            q.blocked -= 1;
        }
    }

    /// Enqueues `msg`, waiting without a thread for a free slot when the inbox
    /// is full: the future's waker is woken when [`UiInbox::drain`] frees one.
    /// Works on any executor. The only error is [`SendError::Disconnected`].
    /// Dropping the future before it completes drops `msg` unsent.
    pub fn send_async(&self, msg: M) -> SendAsync<'_, M> {
        SendAsync {
            handle: self,
            msg: Some(msg),
        }
    }
}

impl<M: Send + 'static> UiHandle<M> {
    /// Makes a side stream ([`crate::batch`]) that wakes the UI thread as
    /// this handle's inbox does: through its [`WakeHook`], the one it has
    /// or the one it is given later. `name` is what an observer lists the
    /// stream by, as a mailbox of kind `batch`, and what a turn that runs
    /// long is named after. `capacity` (at least 1) is fixed; the ring is
    /// allocated here, once.
    ///
    /// The [`UiBatch`] belongs to the UI thread, which drains it (the shell
    /// does, with `Setup::batch`); the [`BatchSender`] goes to the threads
    /// that feed it.
    pub fn batch<T: Send + 'static>(
        &self,
        name: &'static str,
        capacity: usize,
        policy: BatchPolicy<T>,
    ) -> (UiBatch<T>, BatchSender<T>) {
        // Weak: a stream outliving its inbox must not keep the inbox's
        // queue alive, and with the inbox gone there is no one to wake.
        let inbox: Weak<Shared<M>> = Arc::downgrade(&self.shared);
        let wake: WakeHook = Arc::new(move || {
            if let Some(shared) = inbox.upgrade() {
                shared.fire_wake();
            }
        });
        let (mut batch, sender, queued) = batch::channel(name, capacity, policy, wake);
        // The stream's address names its entry: the entry's `Weak` keeps
        // the allocation, so no other stream can take that address while
        // the entry is there.
        let addr = queued.as_ptr() as *const () as usize;
        self.shared.streams().push(queued);
        let inbox = Arc::downgrade(&self.shared);
        batch.on_drop(Box::new(move || {
            if let Some(shared) = inbox.upgrade() {
                shared
                    .streams()
                    .retain(|s| s.as_ptr() as *const () as usize != addr);
            }
        }));
        (batch, sender)
    }
}

/// The future of [`UiHandle::send_async`].
#[must_use = "a future does nothing unless awaited"]
pub struct SendAsync<'a, M> {
    handle: &'a UiHandle<M>,
    msg: Option<M>,
}

// The message is moved out by value, never pinned in place.
impl<M> Unpin for SendAsync<'_, M> {}

impl<M> fmt::Debug for SendAsync<'_, M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendAsync")
            .field("sent", &self.msg.is_none())
            .finish()
    }
}

impl<M> Future for SendAsync<'_, M> {
    type Output = Result<(), SendError<M>>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let Some(msg) = self.msg.take() else {
            panic!("SendAsync polled after it completed");
        };
        let shared = &*self.handle.shared;
        let mut q = shared.lock();
        match shared.try_push(&mut q, None, msg) {
            Err(SendError::Full(back)) => {
                // Registered under the lock a drain pops under: a slot freed
                // after this check finds the waker.
                if !q.wakers.iter().any(|w| w.will_wake(cx.waker())) {
                    q.wakers.push(cx.waker().clone());
                }
                drop(q);
                self.msg = Some(back);
                Poll::Pending
            }
            other => Poll::Ready(self.handle.pushed(q, other)),
        }
    }
}

/// How much one [`UiInbox::drain`] call may do. At least one message is always
/// delivered if any is queued and `max_messages > 0`, so a frame that is already
/// over budget still makes progress and a burst cannot starve the UI of itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrainBudget {
    pub max_messages: usize,
    pub max_time: Duration,
}

impl DrainBudget {
    pub const UNLIMITED: DrainBudget = DrainBudget {
        max_messages: usize::MAX,
        max_time: Duration::MAX,
    };

    pub fn time(max_time: Duration) -> Self {
        Self {
            max_messages: usize::MAX,
            max_time,
        }
    }

    pub fn count(max_messages: usize) -> Self {
        Self {
            max_messages,
            max_time: Duration::MAX,
        }
    }
}

pub use crate::scheduler::DrainReport;

/// Receiving side, owned by the UI thread. Dropping it disconnects every
/// handle and discards queued messages.
pub struct UiInbox<M> {
    shared: Arc<Shared<M>>,
}

impl<M> fmt::Debug for UiInbox<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UiInbox")
            .field("capacity", &self.shared.capacity)
            .field("len", &self.len())
            .finish()
    }
}

impl<M> UiInbox<M> {
    /// Creates an inbox holding at most `capacity` messages (minimum 1).
    pub fn channel(capacity: usize) -> (UiInbox<M>, UiHandle<M>) {
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue {
                slots: VecDeque::new(),
                front_seq: 0,
                keyed: HashMap::new(),
                closed: false,
                blocked: 0,
                wakers: Vec::new(),
            }),
            room: Condvar::new(),
            capacity: capacity.max(1),
            closed: AtomicBool::new(false),
            wake: OnceLock::new(),
            streams: Mutex::new(Vec::new()),
            watch: OnceLock::new(),
            counts: Counts::default(),
            senders: AtomicUsize::new(0),
        });
        let handle = UiHandle::of(&shared);
        (UiInbox { shared }, handle)
    }

    /// Like [`UiInbox::channel`] with the wake hook installed up front.
    pub fn channel_with_wake(capacity: usize, wake: WakeHook) -> (UiInbox<M>, UiHandle<M>) {
        let (inbox, handle) = Self::channel(capacity);
        let _ = inbox.shared.wake.set(wake);
        (inbox, handle)
    }

    /// Installs the wake hook once, for shells that only get their repaint
    /// handle after the inbox exists. Returns the hook back if one is already
    /// set. If messages are already queued, here or in a side stream made
    /// from a handle ([`UiHandle::batch`]), the hook fires immediately (once),
    /// so nothing sent before installation is stranded.
    pub fn set_wake(&self, wake: WakeHook) -> Result<(), WakeHook> {
        self.shared.wake.set(wake)?;
        if !self.is_empty() || self.a_stream_holds_items() {
            self.shared.fire_wake();
        }
        Ok(())
    }

    fn a_stream_holds_items(&self) -> bool {
        // The registry lock is released before any stream's ring is
        // locked: a sender holds its ring while a `Coalesce` key function
        // runs, and a `UiBatch` dropped from there takes the registry
        // lock to leave it. Holding both here, in the other order, could
        // deadlock. Upgraded streams are dropped outside the lock too.
        let live: Vec<_> = self
            .shared
            .streams()
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        live.iter().any(|s| s.holds_items())
    }

    /// Another sending handle.
    pub fn handle(&self) -> UiHandle<M> {
        UiHandle::of(&self.shared)
    }

    pub fn len(&self) -> usize {
        self.shared.lock().slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn capacity(&self) -> usize {
        self.shared.capacity
    }

    /// Delivers queued messages to `handle` in FIFO order until the queue is
    /// empty or `budget` is spent. Overflow stays queued (which is what pushes
    /// back on senders). The lock is released while `handle` runs, so a handler
    /// may itself send to this inbox.
    pub fn drain(
        &self,
        budget: DrainBudget,
        clock: &dyn Clock,
        mut handle: impl FnMut(M),
    ) -> DrainReport {
        // The clock is read from the first message on: a drain that finds
        // the queue empty, as most of a UI thread's do, reads nothing, and
        // one without a time limit reads it only to say how long it took.
        let mut start = None;
        let mut drained = 0usize;
        let remaining;
        loop {
            if drained >= budget.max_messages
                || (budget.max_time != Duration::MAX
                    && start.is_some_and(|t| clock.now() - t >= budget.max_time))
            {
                remaining = self.len();
                break;
            }
            let next = self.shared.pop();
            match next {
                Some(m) => {
                    start.get_or_insert_with(|| clock.now());
                    observe::seam::reached("inbox.drain");
                    handle(m);
                    drained += 1;
                }
                None => {
                    remaining = 0;
                    break;
                }
            }
        }
        if remaining > 0 {
            // Messages left behind: no sender will transition empty -> non-empty
            // for them, so ask for another frame ourselves.
            self.shared.fire_wake();
        }
        DrainReport {
            drained,
            remaining,
            elapsed: start.map_or(Duration::ZERO, |t| clock.now() - t),
        }
    }
}

impl<M> UiInbox<M> {
    /// The name [`UiInbox::observe_as`] gave this inbox.
    pub fn name(&self) -> Option<&'static str> {
        self.shared.watch.get().map(|w| w.name)
    }

    /// What [`UiInbox::observe_as`] names `m`'s kind, if it names kinds:
    /// what a turn that handles `m` is said to run.
    pub fn kind_of(&self, m: &M) -> Option<&'static str> {
        self.shared.watch.get()?.kind_of.map(|k| k(m))
    }
}

impl<M: Send + 'static> UiInbox<M> {
    /// Names this inbox for an observer (`app_processes`), once; a second
    /// name is ignored. `kind_of` names a message's kind for the counts
    /// by kind and the peek; it must not look further into the payload
    /// than its variant, because what it returns is shown. Costs nothing
    /// until an observer attaches.
    pub fn observe_as(&self, name: &'static str, kind_of: Option<fn(&M) -> &'static str>) {
        if self.shared.watch.set(Watch { name, kind_of }).is_ok() {
            let weak: Weak<Shared<M>> = Arc::downgrade(&self.shared);
            observe::register(weak);
        }
    }
}

impl<M: Send> MailboxProbe for Shared<M> {
    fn sample(self: Arc<Self>, peek: usize) -> Option<MailboxSample> {
        let watch = self.watch.get()?;
        if self.closed.load(Ordering::Acquire) {
            return None;
        }
        let mut kinds: Vec<(&'static str, usize)> = Vec::new();
        let mut front = Vec::new();
        let (depth, oldest, waiting, counts) = {
            let q = self.lock();
            if let Some(kind_of) = watch.kind_of {
                for (i, slot) in q.slots.iter().enumerate() {
                    let kind = kind_of(&slot.msg);
                    match kinds.iter_mut().find(|(k, _)| *k == kind) {
                        Some((_, n)) => *n += 1,
                        None => kinds.push((kind, 1)),
                    }
                    if i < peek {
                        front.push(kind);
                    }
                }
            }
            let oldest = q.slots.front().and_then(|s| s.at).map(|at| at.elapsed());
            // Read under the lock every count moves under, with the depth:
            // one moment's, so they add up (#1316).
            let c = &self.counts;
            let counts =
                [&c.sent, &c.refused, &c.replaced, &c.drained].map(|n| n.load(Ordering::Relaxed));
            (q.slots.len(), oldest, q.blocked + q.wakers.len(), counts)
        };
        observe::seam::reached_in("inbox.sample", watch.name);
        let [sent, refused, replaced, drained] = counts;
        kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        Some(MailboxSample {
            name: watch.name.into(),
            kind: MailboxKind::Inbox,
            thread: None,
            capacity: self.capacity,
            depth,
            oldest,
            sent,
            refused,
            replaced,
            // An inbox refuses rather than evicts.
            evicted: 0,
            drained,
            senders: self.senders.load(Ordering::Relaxed),
            waiting,
            kinds,
            peek: front,
        })
    }
}

impl<M> Drop for UiInbox<M> {
    fn drop(&mut self) {
        let (slots, keyed, wakers) = {
            let mut q = self.shared.lock();
            q.closed = true;
            self.shared.closed.store(true, Ordering::Release);
            (
                std::mem::take(&mut q.slots),
                std::mem::take(&mut q.keyed),
                std::mem::take(&mut q.wakers),
            )
        };
        // Waiting senders learn they are disconnected.
        self.shared.room.notify_all();
        for w in wakers {
            w.wake();
        }
        // Dropped outside the lock: arbitrary `M::drop` code.
        drop(slots);
        drop(keyed);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::time::VirtualClock;
    use std::sync::mpsc;

    fn counting_wake() -> (WakeHook, Arc<AtomicUsize>) {
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = Arc::clone(&n);
        (
            Arc::new(move || {
                n2.fetch_add(1, Ordering::SeqCst);
            }),
            n,
        )
    }

    fn drain_all(inbox: &UiInbox<u32>) -> Vec<u32> {
        let mut out = Vec::new();
        inbox.drain(DrainBudget::UNLIMITED, &VirtualClock::new(), |m| {
            out.push(m)
        });
        out
    }

    /// A wake hook that stops the sender inside it until `go` is sent, as
    /// a busy machine may stop a sender at any point: `entered` is told
    /// once the sender is there.
    pub(crate) fn paused_wake() -> (WakeHook, mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (entered_tx, entered) = mpsc::channel();
        let (go, go_rx) = mpsc::channel();
        let go_rx = Mutex::new(go_rx);
        let hook: WakeHook = Arc::new(move || {
            let _ = entered_tx.send(());
            let _ = go_rx.lock().unwrap().recv();
        });
        (hook, entered, go)
    }

    /// A sender stopped between queueing a message and waking the UI
    /// thread must not let the UI thread take the message first: its wake
    /// would then come after the message was handled, a frame for nothing
    /// in a window that is idle (#572). Each way of sending is held to it.
    #[test]
    fn no_drain_takes_a_message_before_its_wake() {
        type Sending = fn(&UiHandle<u32>);
        let sends: [(&str, Sending); 4] = [
            ("send", |tx| tx.send(7).unwrap()),
            ("send_coalesced", |tx| {
                tx.send_coalesced(CoalesceKey(1), 7).unwrap()
            }),
            ("send_blocking", |tx| tx.send_blocking(7).unwrap()),
            ("send_async", |tx| {
                let mut fut = std::pin::pin!(tx.send_async(7));
                let mut cx = Context::from_waker(Waker::noop());
                assert!(fut.as_mut().poll(&mut cx).is_ready());
            }),
        ];
        for (how, send) in sends {
            let (hook, entered, go) = paused_wake();
            let (inbox, tx) = UiInbox::<u32>::channel_with_wake(4, hook);
            let sender = std::thread::spawn(move || send(&tx));
            entered.recv().unwrap();
            // A drain pops under this lock: held, it waits for the wake.
            assert!(
                inbox.shared.queue.try_lock().is_err(),
                "{how}: a drain could take the message before its wake"
            );
            go.send(()).unwrap();
            sender.join().unwrap();
            assert_eq!(drain_all(&inbox), vec![7], "{how}");
        }
    }

    #[test]
    fn the_stream_registry_holds_only_the_live_streams() {
        let (inbox, tx) = UiInbox::<u32>::channel(4);
        let registered = || inbox.shared.streams().len();
        let mut kept = Vec::new();
        // Senders that outlive their streams do not keep them listed.
        let mut senders = Vec::new();
        for i in 0..64 {
            let (batch, sender) = tx.batch("test.registry", 4, crate::BatchPolicy::DropNewest);
            sender.send(i).unwrap();
            if i % 16 == 0 {
                kept.push(batch);
            }
            senders.push(sender);
        }
        assert_eq!(registered(), 4);
        kept.truncate(1);
        assert_eq!(registered(), 1);
        drop(kept);
        assert_eq!(registered(), 0);
        assert!(senders.iter().all(BatchSender::is_closed));
    }

    #[test]
    fn a_stream_whose_item_panics_as_it_drops_still_leaves_the_registry() {
        struct PanicsOnDrop;
        impl Drop for PanicsOnDrop {
            fn drop(&mut self) {
                panic!("an item that panics as it drops");
            }
        }
        let (inbox, tx) = UiInbox::<u32>::channel(4);
        let (batch, sender) = tx.batch("test.panicking", 4, crate::BatchPolicy::DropNewest);
        assert!(sender.send(PanicsOnDrop).is_ok());
        assert_eq!(inbox.shared.streams().len(), 1);
        let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(batch)));
        assert!(dropped.is_err(), "the item's drop panics");
        assert_eq!(inbox.shared.streams().len(), 0);
        assert!(sender.is_closed());
    }

    #[test]
    fn fifo_and_bounded() {
        let (inbox, tx) = UiInbox::channel(3);
        for i in 0..3 {
            tx.send(i).unwrap();
        }
        let err = tx.send(99).unwrap_err();
        assert!(err.is_full());
        assert_eq!(err.into_inner(), 99);
        assert_eq!(drain_all(&inbox), vec![0, 1, 2]);
        tx.send(7).unwrap();
        assert_eq!(drain_all(&inbox), vec![7]);
    }

    #[test]
    fn coalescing_keeps_latest_per_key_in_one_slot() {
        let (inbox, tx) = UiInbox::channel(2);
        let (a, b) = (CoalesceKey(1), CoalesceKey(2));
        for i in 0..100 {
            tx.send_coalesced(a, i).unwrap();
        }
        tx.send_coalesced(b, 500).unwrap();
        tx.send_coalesced(b, 501).unwrap();
        // Both slots in use, but replacement never reports Full.
        tx.send_coalesced(a, 1000).unwrap();
        assert!(tx.send(1).unwrap_err().is_full());
        assert_eq!(inbox.len(), 2);
        assert_eq!(drain_all(&inbox), vec![1000, 501]);
        // After the drain the key is free again.
        tx.send_coalesced(a, 5).unwrap();
        assert_eq!(drain_all(&inbox), vec![5]);
    }

    #[test]
    fn coalescing_index_survives_pops() {
        let (inbox, tx) = UiInbox::channel(8);
        tx.send(0).unwrap();
        tx.send(1).unwrap();
        tx.send_coalesced(CoalesceKey(9), 2).unwrap();
        let clock = VirtualClock::new();
        let mut first = Vec::new();
        inbox.drain(DrainBudget::count(1), &clock, |m| first.push(m));
        assert_eq!(first, vec![0]);
        tx.send_coalesced(CoalesceKey(9), 3).unwrap();
        assert_eq!(drain_all(&inbox), vec![1, 3]);
    }

    #[test]
    fn wake_fires_once_per_empty_to_non_empty_transition() {
        let (wake, count) = counting_wake();
        let (inbox, tx) = UiInbox::channel_with_wake(16, wake);
        tx.send(1).unwrap();
        tx.send(2).unwrap();
        tx.send_coalesced(CoalesceKey(1), 3).unwrap();
        tx.send_coalesced(CoalesceKey(1), 4).unwrap();
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert_eq!(drain_all(&inbox), vec![1, 2, 4]);
        tx.send(5).unwrap();
        assert_eq!(count.load(Ordering::SeqCst), 2);
        // A rejected send does not wake.
        let (wake, count) = counting_wake();
        let (_inbox, tx) = UiInbox::channel_with_wake(1, wake);
        tx.send(1).unwrap();
        let _ = tx.send(2);
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn late_wake_hook_fires_for_stranded_messages() {
        let (inbox, tx) = UiInbox::channel(4);
        tx.send(1).unwrap();
        let (wake, count) = counting_wake();
        assert!(inbox.set_wake(Arc::clone(&wake)).is_ok());
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert!(inbox.set_wake(wake).is_err());
    }

    #[test]
    fn drain_respects_count_budget_and_leaves_overflow() {
        let (wake, count) = counting_wake();
        let (inbox, tx) = UiInbox::channel_with_wake(16, wake);
        for i in 0..10 {
            tx.send(i).unwrap();
        }
        assert_eq!(count.load(Ordering::SeqCst), 1);
        let clock = VirtualClock::new();
        let mut got = Vec::new();
        let r = inbox.drain(DrainBudget::count(4), &clock, |m| got.push(m));
        assert_eq!((r.drained, r.remaining), (4, 6));
        assert_eq!(got, vec![0, 1, 2, 3]);
        // Leftovers re-arm the wake so the shell schedules another frame.
        assert_eq!(count.load(Ordering::SeqCst), 2);
        let r = inbox.drain(DrainBudget::UNLIMITED, &clock, |_| {});
        assert_eq!((r.drained, r.remaining), (6, 0));
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn drain_respects_time_budget_and_reports_elapsed() {
        let (inbox, tx) = UiInbox::channel(16);
        for i in 0..10 {
            tx.send(i).unwrap();
        }
        let clock = VirtualClock::new();
        // Each handled message costs 1 ms of virtual time.
        let r = inbox.drain(DrainBudget::time(Duration::from_millis(3)), &clock, |_| {
            clock.advance_ms(1)
        });
        assert_eq!(r.drained, 3);
        assert_eq!(r.remaining, 7);
        assert_eq!(r.elapsed, Duration::from_millis(3));
    }

    #[test]
    fn zero_time_budget_still_makes_progress() {
        let (inbox, tx) = UiInbox::channel(4);
        tx.send(1).unwrap();
        tx.send(2).unwrap();
        let r = inbox.drain(
            DrainBudget::time(Duration::ZERO),
            &VirtualClock::new(),
            |_| {},
        );
        assert_eq!((r.drained, r.remaining), (1, 1));
    }

    #[test]
    fn handler_may_send_reentrantly() {
        let (inbox, tx) = UiInbox::channel(4);
        tx.send(1).unwrap();
        let tx2 = tx.clone();
        let mut seen = Vec::new();
        inbox.drain(DrainBudget::UNLIMITED, &VirtualClock::new(), |m| {
            seen.push(m);
            if m == 1 {
                tx2.send(2).unwrap();
            }
        });
        assert_eq!(seen, vec![1, 2]);
    }

    #[test]
    fn dropping_inbox_disconnects_handles_and_drops_queued_messages() {
        let payload = Arc::new(());
        let (inbox, tx) = UiInbox::channel(4);
        tx.send(Arc::clone(&payload)).unwrap();
        assert_eq!(Arc::strong_count(&payload), 2);
        assert!(!tx.is_closed());
        drop(inbox);
        assert!(tx.is_closed());
        assert_eq!(Arc::strong_count(&payload), 1);
        let err = tx.send(Arc::clone(&payload)).unwrap_err();
        assert!(err.is_disconnected());
        assert!(
            tx.send_coalesced(CoalesceKey(1), payload)
                .unwrap_err()
                .is_disconnected()
        );
    }

    #[test]
    fn dropping_handles_does_not_disconnect_inbox() {
        let (inbox, tx) = UiInbox::<u32>::channel(4);
        drop(tx);
        assert!(inbox.is_empty());
        let tx = inbox.handle();
        tx.send(1).unwrap();
        assert_eq!(drain_all(&inbox), vec![1]);
    }

    #[test]
    fn many_std_threads_lose_nothing_and_wake_is_bounded() {
        const THREADS: usize = 8;
        const PER: usize = 500;
        let (wake, wakes) = counting_wake();
        let (inbox, tx) = UiInbox::channel_with_wake(THREADS * PER, wake);
        let joins: Vec<_> = (0..THREADS)
            .map(|t| {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    for i in 0..PER {
                        tx.send((t * PER + i) as u32).unwrap();
                    }
                })
            })
            .collect();
        for j in joins {
            j.join().unwrap();
        }
        let mut got = drain_all(&inbox);
        got.sort_unstable();
        assert_eq!(got, (0..(THREADS * PER) as u32).collect::<Vec<_>>());
        // Nothing drained concurrently, so exactly one transition happened.
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn concurrent_send_and_drain_delivers_everything_in_per_sender_order() {
        const THREADS: u32 = 4;
        const PER: u32 = 2000;
        let (inbox, tx) = UiInbox::<(u32, u32)>::channel(64);
        let joins: Vec<_> = (0..THREADS)
            .map(|t| {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    for i in 0..PER {
                        let mut m = (t, i);
                        // Bounded queue: back off until the UI drains.
                        loop {
                            match tx.send(m) {
                                Ok(()) => break,
                                Err(SendError::Full(back)) => {
                                    m = back;
                                    std::thread::yield_now();
                                }
                                Err(e) => panic!("{e}"),
                            }
                        }
                    }
                })
            })
            .collect();
        let clock = VirtualClock::new();
        let mut last = [None::<u32>; THREADS as usize];
        let mut total = 0u32;
        while total < THREADS * PER {
            inbox.drain(DrainBudget::count(32), &clock, |(t, i)| {
                let slot = &mut last[t as usize];
                assert!(slot.is_none_or(|p| p + 1 == i), "reordered or lost");
                *slot = Some(i);
                total += 1;
            });
            std::thread::yield_now();
        }
        for j in joins {
            j.join().unwrap();
        }
    }

    #[test]
    fn coalesced_flood_from_threads_never_fills_inbox() {
        let (inbox, tx) = UiInbox::<u32>::channel(1);
        let joins: Vec<_> = (0..4)
            .map(|_| {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    for i in 0..1000 {
                        tx.send_coalesced(CoalesceKey(7), i).unwrap();
                    }
                })
            })
            .collect();
        for j in joins {
            j.join().unwrap();
        }
        assert_eq!(inbox.len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn senders_work_from_tokio_tasks() {
        let (inbox, tx) = UiInbox::<u32>::channel(100);
        let tasks: Vec<_> = (0..4)
            .map(|t| {
                let tx = tx.clone();
                tokio::spawn(async move {
                    for i in 0..10 {
                        tx.send(t * 10 + i).unwrap();
                        tokio::task::yield_now().await;
                    }
                })
            })
            .collect();
        for t in tasks {
            t.await.unwrap();
        }
        assert_eq!(drain_all(&inbox).len(), 40);
    }

    #[test]
    fn a_new_coalesce_key_needs_a_free_slot() {
        let (inbox, tx) = UiInbox::channel(1);
        tx.send(0).unwrap();
        assert!(tx.send_coalesced(CoalesceKey(7), 1).unwrap_err().is_full());
        assert_eq!(drain_all(&inbox), vec![0]);
        tx.send_coalesced(CoalesceKey(7), 2).unwrap();
        tx.send_coalesced(CoalesceKey(7), 3).unwrap();
        assert_eq!(drain_all(&inbox), vec![3]);
    }

    #[test]
    fn a_blocking_sender_waits_for_the_drain_and_loses_nothing() {
        const N: u32 = 200;
        let (wake, _) = counting_wake();
        let (inbox, tx) = UiInbox::channel_with_wake(4, wake);
        let (sent_tx, sent_rx) = std::sync::mpsc::channel();
        let sender = std::thread::spawn(move || {
            for i in 0..N {
                tx.send_blocking(i).unwrap();
                sent_tx.send(i).unwrap();
            }
        });
        // The sender fills the inbox and then waits: nothing more arrives
        // until this thread drains.
        for i in 0..4 {
            assert_eq!(sent_rx.recv().unwrap(), i);
        }
        assert!(
            sent_rx.recv_timeout(Duration::from_millis(50)).is_err(),
            "a full inbox holds the sender back"
        );
        let mut got = Vec::new();
        let clock = VirtualClock::new();
        while got.len() < N as usize {
            inbox.drain(DrainBudget::count(3), &clock, |m| got.push(m));
            // Wait for the sender to have had its turn, on a channel.
            if got.len() < N as usize {
                let _ = sent_rx.recv();
            }
        }
        sender.join().unwrap();
        assert_eq!(got, (0..N).collect::<Vec<_>>());
    }

    #[test]
    fn dropping_the_inbox_releases_a_blocked_sender() {
        let (inbox, tx) = UiInbox::channel(1);
        tx.send(0).unwrap();
        let (waiting_tx, waiting_rx) = std::sync::mpsc::channel();
        let sender = std::thread::spawn(move || {
            waiting_tx.send(()).unwrap();
            tx.send_blocking(1)
        });
        waiting_rx.recv().unwrap();
        drop(inbox);
        let err = sender.join().unwrap().unwrap_err();
        assert!(err.is_disconnected());
        assert_eq!(err.into_inner(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_async_sender_waits_for_the_drain_and_loses_nothing() {
        const N: u32 = 100;
        let (inbox, tx) = UiInbox::<u32>::channel(2);
        let (sent_tx, sent_rx) = std::sync::mpsc::channel();
        let task = tokio::spawn(async move {
            for i in 0..N {
                tx.send_async(i).await.unwrap();
                sent_tx.send(i).unwrap();
            }
        });
        let got = tokio::task::spawn_blocking(move || {
            let mut got = Vec::new();
            let clock = VirtualClock::new();
            while got.len() < N as usize {
                inbox.drain(DrainBudget::count(1), &clock, |m| got.push(m));
                if got.len() < N as usize {
                    let _ = sent_rx.recv();
                }
            }
            got
        })
        .await
        .unwrap();
        task.await.unwrap();
        assert_eq!(got, (0..N).collect::<Vec<_>>());
    }

    #[tokio::test]
    async fn an_async_send_to_a_dropped_inbox_is_disconnected() {
        let (inbox, tx) = UiInbox::<u32>::channel(1);
        tx.send(0).unwrap();
        let waiting = tokio::spawn(async move { tx.send_async(1).await });
        tokio::task::yield_now().await;
        drop(inbox);
        assert!(waiting.await.unwrap().unwrap_err().is_disconnected());
    }

    fn sample_of(name: &str) -> Option<MailboxSample> {
        observe::mailboxes(4).into_iter().find(|m| m.name == name)
    }

    #[test]
    fn an_observed_inbox_counts_and_names_kinds_but_not_payloads() {
        fn kind(m: &u32) -> &'static str {
            if m.is_multiple_of(2) { "even" } else { "odd" }
        }
        let (inbox, tx) = UiInbox::<u32>::channel(3);
        inbox.observe_as("test.observed", Some(kind));
        let guard = observe::enable();
        tx.send(1).unwrap();
        tx.send(2).unwrap();
        tx.send_coalesced(CoalesceKey(9), 4).unwrap();
        tx.send_coalesced(CoalesceKey(9), 6).unwrap();
        assert!(tx.send(8).unwrap_err().is_full());
        let s = sample_of("test.observed").unwrap();
        assert_eq!((s.capacity, s.depth, s.senders), (3, 3, 1));
        assert_eq!((s.sent, s.refused, s.replaced, s.drained), (4, 1, 1, 0));
        assert_eq!(s.kinds, vec![("even", 2), ("odd", 1)]);
        assert_eq!(s.peek, vec!["odd", "even", "even"]);
        assert!(s.oldest.is_some());
        drain_all(&inbox);
        assert_eq!(sample_of("test.observed").unwrap().drained, 3);
        drop(guard);
        drop(inbox);
        assert!(sample_of("test.observed").is_none());
    }

    /// What a sample says went in is what it says came out or waits
    /// (#1316).
    fn balances(s: &MailboxSample) -> bool {
        s.sent == s.drained + s.depth as u64 + s.replaced
    }

    fn observed(name: &'static str) -> (Arc<UiInbox<u32>>, UiHandle<u32>) {
        let (inbox, tx) = UiInbox::<u32>::channel(4);
        inbox.observe_as(name, None);
        (Arc::new(inbox), tx)
    }

    /// A frame that drains the message a send has just queued, before the
    /// send counts it, must still find it counted as sent.
    #[test]
    fn a_drain_right_after_a_send_lets_go_finds_the_message_sent() {
        let guard = observe::enable();
        let (inbox, tx) = observed("test.inbox-balance-send");
        let seen = std::rc::Rc::new(std::cell::RefCell::new(None));
        let (i, out) = (Arc::clone(&inbox), seen.clone());
        observe::seam::at("inbox.send", move || {
            drain_all(&i);
            *out.borrow_mut() = sample_of("test.inbox-balance-send");
        });
        tx.send(1).unwrap();
        assert!(observe::seam::passed());
        let s = seen.borrow_mut().take().unwrap();
        assert!(balances(&s), "{s:?}");
        drop(guard);
    }

    /// A sample taken while a drain has taken a message and not yet said
    /// so still adds up.
    #[test]
    fn a_sample_inside_a_drain_balances() {
        let guard = observe::enable();
        let (inbox, tx) = observed("test.inbox-balance-drain");
        tx.send(1).unwrap();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(None));
        let out = seen.clone();
        observe::seam::at("inbox.drain", move || {
            *out.borrow_mut() = sample_of("test.inbox-balance-drain");
        });
        drain_all(&inbox);
        assert!(observe::seam::passed());
        let s = seen.borrow_mut().take().unwrap();
        assert!(balances(&s), "{s:?}");
        drop(guard);
    }

    /// A drain between a sample's look at the queue and its look at the
    /// counts must not show a message both waiting and drained.
    #[test]
    fn a_drain_inside_a_sample_does_not_count_twice() {
        let guard = observe::enable();
        let (inbox, tx) = observed("test.inbox-balance-sample");
        tx.send(1).unwrap();
        let i = Arc::clone(&inbox);
        observe::seam::at_in("inbox.sample", "test.inbox-balance-sample", move || {
            drain_all(&i);
        });
        let s = sample_of("test.inbox-balance-sample").unwrap();
        assert!(observe::seam::passed());
        assert!(balances(&s), "{s:?}");
        drop(guard);
    }

    /// Another observer, on another thread or in another runtime of the
    /// process, samples every mailbox and holds the ones it has not come
    /// to yet. A sample taken meanwhile counts the inbox's own handles,
    /// not that observer (#1620). The other observer is stopped at its
    /// first inbox, named first so it is listed first, and this sample
    /// runs there.
    #[test]
    fn a_sample_while_another_observer_samples_counts_only_the_handles() {
        let guard = observe::enable();
        let (_first, _first_tx) = observed("test.handles-first");
        let (_inbox, tx) = observed("test.handles-own");
        let seen = std::rc::Rc::new(std::cell::RefCell::new(None));
        let out = seen.clone();
        observe::seam::at_in("inbox.sample", "test.handles-first", move || {
            *out.borrow_mut() = sample_of("test.handles-own");
        });
        assert!(sample_of("test.handles-first").is_some());
        assert!(observe::seam::passed());
        let s = seen.borrow_mut().take().unwrap();
        assert_eq!(s.senders, 1, "{s:?}");
        drop(tx);
        drop(guard);
    }

    /// The count follows the sending handles, however they are made, and
    /// nothing else that holds the inbox: not a side stream made from it.
    #[test]
    fn an_inbox_counts_its_sending_handles() {
        let (inbox, tx) = observed("test.handles-count");
        let senders = || sample_of("test.handles-count").unwrap().senders;
        assert_eq!(senders(), 1);
        let cloned = tx.clone();
        let made = inbox.handle();
        assert_eq!(senders(), 3);
        let (stream, stream_tx) = tx.batch::<u8>(
            "test.handles-count-stream",
            2,
            crate::BatchPolicy::DropNewest,
        );
        stream_tx.send(1).unwrap();
        assert_eq!(senders(), 3);
        drop(cloned);
        drop(tx);
        assert_eq!(senders(), 1);
        drop(made);
        assert_eq!(senders(), 0);
        drop((stream, stream_tx));
    }
}
