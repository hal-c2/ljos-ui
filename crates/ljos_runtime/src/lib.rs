//! Runtime core of Ljós: how work reaches the UI thread and when it runs.
//!
//! Nothing here depends on egui, the engine or a JS runtime. The engine
//! instantiates the generic pieces ([`UiInbox<M>`], [`Scheduler<C>`]) with its
//! own message and context types.
//!
//! | Module | Role | ARCHITECTURE.md |
//! |---|---|---|
//! | [`inbox`] | bounded, coalescing `UiInbox`/`UiHandle` | 3.3 |
//! | [`batch`] | bounded side streams `UiBatch`/`BatchSender`, drained a run at a time | 3.3 |
//! | [`time`] | `Time`, `Clock`, `SystemClock`, `VirtualClock` | 8.1 |
//! | [`frame_scheduler`] | next wake time, timers, 0 % idle | 8.1 |
//! | [`lane`], [`budget`], [`job`], [`scheduler`] | lanes, slices, jobs, `FrameReport` | 9.1 |
//! | [`fault`], [`supervisor`] | `Fault`, restart policy and intensity, the supervisor tree, supervised tokio tasks (feature `tasks`) | 9.3, 9.4 |
//! | [`pool`] | `ComputePool`: bounded worker threads for decode and parse | 3.3 |
//! | [`memory`] | `MemoryPressure`, `Evictable`, byte budgets, `ByteLru` | 8.5 |
//! | [`counting_alloc`] | `CountingAlloc`: what a program allocates, the runtime's and the app's apart | 8.5 |
//! | [`observe`] | named mailboxes and their counters, for an observer | 3.4, 19.4 |
//! | [`platform`] | points to pixels and the starting font, per platform | 7 |
//! | [`slots`] | `Slots`, `SecondarySlots`: tables in pages that give emptied pages back; `Table`, `SecondaryTable`: a slotmap with std, those without | 8.5 |
//! | [`room`] | room for lists that are kept: `Vec`'s own growth with std, a quarter at a time without | 8.5 |
//! | [`sync`] | statics made on first use, a lock and per-thread statics, with or without std | — |
//! | [`stderr`] | stderr written off the UI thread, never waited for, started by the first line | 0 % idle, 3.3 |
//!
//! Nothing in this crate polls or sleeps: the only things that wake the UI
//! thread are the shell's event loop and the inbox's wake hook, which side
//! streams share.
//!
//! # Without the standard library
//!
//! With its default `std` feature off the crate needs only an allocator, so a
//! device with no operating system runs the same frame scheduler, timers,
//! lanes, jobs and supervisor a desktop does (`mise run check:nostd`). What
//! only threads give is left out: the inbox and side streams other threads
//! send through, the compute pool, stderr written off the UI thread, the
//! named mailboxes an observer reads, and [`SystemClock`]: such a host has
//! one thread, feeds its input to the engine on it, and brings its own
//! [`Clock`].

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

#[cfg(feature = "std")]
pub mod batch;
pub mod budget;
#[cfg(target_has_atomic = "ptr")]
pub mod counting_alloc;
pub mod fault;
pub mod frame_scheduler;
#[cfg(feature = "std")]
pub mod inbox;
pub mod job;
pub mod lane;
pub mod memory;
#[cfg(feature = "std")]
pub mod observe;
pub mod platform;
#[cfg(feature = "std")]
pub mod pool;
pub mod room;
pub mod scheduler;
pub mod slots;
#[cfg(feature = "std")]
pub mod stderr;
pub mod supervisor;
pub mod sync;
pub mod time;

/// Wakes the UI loop: called from a sender's thread when an inbox goes from
/// empty to non-empty, or by a host without threads when its own queue does.
/// A shell passes something like `move || ctx.request_repaint()`. It must be
/// cheap and must not block. It runs under the lock of the inbox or side
/// stream that was sent to (the inbox's wake protocol), so it must not send
/// to, drain or measure that inbox or any of its side streams.
pub type WakeHook = alloc::sync::Arc<dyn Fn() + Send + Sync>;

#[cfg(feature = "std")]
pub use batch::{BatchPolicy, BatchSender, Drain, UiBatch};
pub use budget::{FrameBudget, SliceBudget};
#[cfg(target_has_atomic = "ptr")]
pub use counting_alloc::{
    AllocStats, AllocTag, AllocUse, CountingAlloc, RuntimeWork, RuntimeWorkCounter, TagGuard,
    runtime_thread, runtime_work, set_alloc_counter,
};
pub use fault::{Fault, JsErrorInfo};
pub use frame_scheduler::{
    CURSOR_BLINK_PERIOD, Due, DueTimer, FrameScheduler, MAX_TIMER_SLACK, TIMER_GRANULARITY,
    TimerId, TimerKind, WakeReasons,
};
#[cfg(feature = "std")]
pub use inbox::{CoalesceKey, DrainBudget, SendAsync, SendError, UiHandle, UiInbox};
pub use job::{FnJob, Job, JobCx, JobPoll};
pub use lane::{Lane, ProcId, ProcIdAllocator};
#[cfg(feature = "std")]
pub use memory::usable_memory_under;
pub use memory::{
    ByteLru, DeviceClass, Evictable, MemoryPressure, image_cache_budget, physical_memory,
    usable_memory,
};
#[cfg(feature = "std")]
pub use observe::{MailboxKind, MailboxProbe, MailboxSample, ObserveGuard};
pub use platform::{Platform, pixels_to_points, points_to_pixels};
#[cfg(feature = "std")]
pub use pool::{ComputePool, PoolFull};
pub use scheduler::{DrainReport, FrameReport, Scheduler};
pub use supervisor::{
    APP_INTENSITY, ChildInfo, ChildKind, ChildSpec, Outcome, PLUGIN_INTENSITY, SERVICE_INTENSITY,
    StandardSups, StartError, SupId, SupervisorTree,
};
pub use supervisor::{
    ChildId, Directive, ExitReason, Intensity, IntensityTracker, IntensityVerdict, Restart,
    Strategy, Supervisor, SupervisorError,
};
#[cfg(feature = "std")]
pub use time::SystemClock;
#[cfg(target_has_atomic = "64")]
pub use time::VirtualClock;
pub use time::{Clock, Time, WallClock, host_wall_clock, parse_rfc3339_ms, set_host_wall_clock};
#[cfg(not(feature = "std"))]
pub use time::{HostClock, set_host_clock};
