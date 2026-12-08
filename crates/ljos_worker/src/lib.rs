//! Workers: scripts that run beside the UI, each in a runtime of its own on a
//! thread of its own (ARCHITECTURE.md §3.2, principles 6 and 7;
//! hal-c2/ljos-ui#990).
//!
//! A [`Worker`] is a pinned thread named `ljos-worker-N` that owns one
//! QuickJS runtime and context. Nothing on it is shared with the UI's script
//! host: a worker's heap has its own limit, its stack its own limit, and what
//! goes wrong in it stays its own. The UI talks to it through a bounded inbox
//! and hears back through the UI inbox ([`UiHandle`]), the one way threads
//! talk to the Engine.
//!
//! # Why a runtime per worker
//!
//! QuickJS runtimes are single-threaded and share nothing. Giving each worker
//! one means a script that spins, fills its heap or panics is that worker's
//! fault ([`WorkerFault`]): the UI and every other worker go on, and stopping
//! the worker interrupts its script even when the script never returns, so a
//! worker never keeps an application from quitting (in Qt 6.11 it does).
//!
//! # Messages are copied
//!
//! What crosses between threads is a [`WorkerValue`]: an owned copy, made by
//! the rules Qt's WorkerScript copies by (functions and host objects become
//! `undefined`, an object keeps its own string-keyed properties, the
//! prototype is lost). A value that holds itself, nests deeper than
//! [`MAX_DEPTH`] or throws while it is read is refused with a
//! [`CopyError`] that says why, where Qt crashes or hangs.
//!
//! # Bounded, and idle at rest
//!
//! The inbox holds [`INBOX_CAPACITY`] messages and refuses the rest
//! ([`Refused::Full`]), so a worker that falls behind cannot grow the
//! application without end. The thread sleeps in the inbox's receive: it has
//! no timer, its promise jobs run right after the message that made them,
//! and its heap is measured when it runs out of messages, not on a clock.
//! A reply waits for room in the UI inbox rather than drop, and that wait
//! ends when the worker is stopped, so a UI that stops a worker while its
//! own inbox is full cannot wait for itself.
//!
//! # Observed
//!
//! Every worker publishes its counters ([`WorkerStats`]) in atomics an
//! observer reads from any thread through a [`WorkerProbe`], without
//! stopping the worker: what was sent, refused and handled, how deep the
//! inbox is, how many times the thread woke, its faults, and its heap as
//! measured after its last message. Its inbox is listed among the
//! process's mailboxes ([`ljos_runtime::observe`]) under the name its
//! owner gave ([`WorkerConfig::name`]). What only an observer reads moves
//! only while one is attached, and the time the script takes on each
//! message only while a client records ([`WorkerProbe::set_profiled`]).

mod counters;
mod fault;
mod limits;
mod load;
mod park;
mod thread;
mod value;
mod worker;

pub use counters::{WorkerProbe, WorkerStats};
pub use fault::{Delivery, LogLevel, WorkerFault, WorkerId};
pub use limits::{Api, LoweredScript, OnRest, Source, Transform, WorkerConfig, WorkerLimits};
pub use value::{CopyError, HostHook, MAX_DEPTH, WorkerValue};
pub use worker::{INBOX_CAPACITY, Refused, Retired, Worker, WorkerError};

/// Re-export so the UI's side converts with the exact `ljos_runtime` this
/// crate replies through.
pub use ljos_runtime::UiHandle;
