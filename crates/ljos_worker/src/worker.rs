//! The owner's side of a worker: its inbox, and the thread it stops.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::thread::JoinHandle;

use ljos_runtime::UiHandle;
use ljos_runtime::observe;
use tokio::sync::mpsc::{self, error::TrySendError};

use crate::counters::Shared;
use crate::thread::{self, Entry, Start};
use crate::{Delivery, Source, WorkerConfig, WorkerId, WorkerProbe, WorkerStats, WorkerValue};

/// How many messages a worker's inbox holds before it refuses more. Enough
/// for a burst a UI sends in one turn; past it the worker has fallen behind
/// and the owner is told rather than the application grown.
pub const INBOX_CAPACITY: usize = 256;

/// Numbers the threads `ljos-worker-1`, `ljos-worker-2`, ... for the life
/// of the process, so that an observer's thread rows never show two
/// workers under one name.
static NEXT_THREAD: AtomicU64 = AtomicU64::new(1);

/// Why a worker could not be started.
#[derive(Debug, thiserror::Error)]
pub enum WorkerError {
    #[error("cannot start a worker's thread: {0}")]
    Spawn(#[from] std::io::Error),
}

/// Why a message was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// The inbox holds [`INBOX_CAPACITY`] messages the worker has not yet
    /// taken. `first` is set for the first refusal since the worker last
    /// caught up, so that an owner warns once a spell, not once a message.
    #[error("the worker's inbox is full ({capacity} messages)")]
    Full { capacity: usize, first: bool },
    /// The worker has ended (it panicked, or was stopped).
    #[error("the worker has ended")]
    Stopped,
}

/// A script on a thread of its own. Dropping it stops the script, whatever
/// it is doing, and waits for the thread to end.
pub struct Worker {
    shared: Arc<Shared>,
    inbox: Option<mpsc::Sender<Entry>>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// Starts `source` on a new thread. What the worker says comes to `ui`,
    /// each [`Delivery`] made the owner's message by `wrap`. The script is
    /// read and run on the worker's thread: [`Delivery::Ready`] says when
    /// it has, and what is sent before is kept until then.
    pub fn spawn<M: Send + 'static>(
        config: WorkerConfig,
        source: Source,
        id: WorkerId,
        ui: UiHandle<M>,
        wrap: impl Fn(Delivery) -> M + Send + 'static,
    ) -> Result<Self, WorkerError> {
        let n = NEXT_THREAD.fetch_add(1, Ordering::Relaxed);
        let thread_name = format!("ljos-worker-{n}");
        let label = source.name();
        let mailbox = config.name.clone().unwrap_or_else(|| label.clone());
        let shared = Arc::new(Shared::new(
            id,
            label,
            thread_name.clone(),
            mailbox,
            INBOX_CAPACITY,
        ));
        // Listed among the process's mailboxes until the worker's last
        // holder lets go; sampled only when an observer asks.
        let weak: Weak<Shared> = Arc::downgrade(&shared);
        observe::register(weak);
        let (tx, rx) = mpsc::channel(INBOX_CAPACITY);
        let stack = config.limits.thread_stack;
        let start = Start {
            shared: shared.clone(),
            inbox: rx,
            source,
            config,
            ui,
            wrap: Box::new(wrap),
        };
        let thread = std::thread::Builder::new()
            .name(thread_name)
            .stack_size(stack)
            .spawn(move || thread::run(start))?;
        Ok(Self {
            shared,
            inbox: Some(tx),
            thread: Some(thread),
        })
    }

    /// Puts `value` in the worker's inbox, or says why not. Never waits:
    /// the owner is the UI thread.
    pub fn send(&self, value: WorkerValue) -> Result<(), Refused> {
        self.put(Entry::Message(value))
    }

    /// Panics the worker's thread with `message` once it takes this from
    /// its inbox: the one fault no script can make, for the scenario and
    /// the tests that show a panic is the worker's own.
    pub fn panic(&self, message: impl Into<String>) -> Result<(), Refused> {
        self.put(Entry::Panic(message.into()))
    }

    fn put(&self, entry: Entry) -> Result<(), Refused> {
        let shared = &*self.shared;
        let Some(inbox) = &self.inbox else {
            return Err(Refused::Stopped);
        };
        if !shared.alive.load(Ordering::Acquire) {
            return Err(Refused::Stopped);
        }
        // Counted before it is queued, so that the worker, which counts it
        // down when it takes it, never sees the depth below zero.
        shared.depth.fetch_add(1, Ordering::Relaxed);
        match inbox.try_send(entry) {
            Ok(()) => {
                Shared::bump(&shared.sent);
                Ok(())
            }
            Err(TrySendError::Full(_)) => {
                shared.depth.fetch_sub(1, Ordering::Relaxed);
                Shared::count(&shared.refused);
                let first = !shared.full_spell.swap(true, Ordering::AcqRel);
                Err(Refused::Full {
                    capacity: shared.capacity,
                    first,
                })
            }
            Err(TrySendError::Closed(_)) => {
                shared.depth.fetch_sub(1, Ordering::Relaxed);
                Err(Refused::Stopped)
            }
        }
    }

    pub fn id(&self) -> WorkerId {
        self.shared.id
    }

    /// `ljos-worker-N`.
    pub fn thread_name(&self) -> &str {
        &self.shared.thread_name
    }

    pub fn stats(&self) -> WorkerStats {
        self.shared.stats()
    }

    /// Reads this worker's counters from any thread, after it has gone too.
    pub fn probe(&self) -> WorkerProbe {
        WorkerProbe(self.shared.clone())
    }

    /// Lets the worker finish what it was sent, and no more: what its owner
    /// does when its script changes. Qt answers what was sent before the
    /// change with the old script; so does this, except the message running
    /// now, which is cut off, so that a script that never returns does not
    /// outlive its owner's interest in it. The script's own first run is
    /// not cut. The worker ends once its inbox is empty ([`Delivery::Ended`]);
    /// dropping the [`Retired`] stops it sooner.
    pub fn retire(mut self) -> Retired {
        self.shared.retired.store(true, Ordering::Release);
        self.shared.cut_running();
        // Without a sender the inbox ends once the worker has emptied it.
        drop(self.inbox.take());
        Retired {
            shared: self.shared.clone(),
            thread: self.thread.take(),
        }
    }

    /// Lets the worker finish what it was sent, and no more, for as long as
    /// `grace`: what its owner does when its script changes and the old
    /// script's answers are still wanted. Unlike [`Worker::retire`] the
    /// message running now is not cut at once, which would lose an answer
    /// to a race with the worker's thread; whatever still runs once `grace`
    /// has passed is cut, the script's first run too, so that a script
    /// that never returns still ends. Nothing is said of a cut.
    pub fn retire_within(mut self, grace: std::time::Duration) -> Retired {
        self.shared.retired.store(true, Ordering::Release);
        self.shared.cut_within(grace);
        drop(self.inbox.take());
        Retired {
            shared: self.shared.clone(),
            thread: self.thread.take(),
        }
    }

    /// Stops the worker now: the script is interrupted, what waits in the
    /// inbox is dropped, a reply waiting for room in the UI inbox is
    /// dropped, and the thread is joined. Nothing more is delivered but,
    /// room permitting, [`Delivery::Ended`].
    pub fn stop(mut self) {
        self.halt();
    }

    fn halt(&mut self) {
        // Retired or already stopped: the thread is someone else's, or gone.
        let Some(thread) = self.thread.take() else {
            return;
        };
        self.shared.request_stop();
        drop(self.inbox.take());
        // The thread catches its own panics; an error here means one
        // escaped while it reported the first, and there is nothing more
        // to tell.
        let _ = thread.join();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.halt();
    }
}

impl std::fmt::Debug for Worker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Worker")
            .field("id", &self.shared.id)
            .field("thread", &self.shared.thread_name)
            .field("stats", &self.shared.stats())
            .finish()
    }
}

/// A worker whose owner has moved on, answering what it was sent before.
/// Dropping it stops the worker and joins its thread.
pub struct Retired {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Retired {
    /// Whether its thread has ended: an owner keeps the retired workers
    /// that are not, and drops the rest.
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    pub fn id(&self) -> WorkerId {
        self.shared.id
    }

    pub fn probe(&self) -> WorkerProbe {
        WorkerProbe(self.shared.clone())
    }
}

impl Drop for Retired {
    fn drop(&mut self) {
        self.shared.request_stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl std::fmt::Debug for Retired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Retired")
            .field("id", &self.shared.id)
            .field("thread", &self.shared.thread_name)
            .field("finished", &self.is_finished())
            .finish()
    }
}
