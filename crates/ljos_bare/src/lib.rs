//! Ljós on a device with no operating system.
//!
//! A microcontroller has no window system to wake the UI and no thread to
//! park it on. This crate is what stands in for them: the seams a board
//! implements ([`Display`], [`Touch`], [`Buttons`], [`Timer`], [`Wait`]), a
//! loop ([`Host`]) that runs a frame only when something is due and
//! otherwise sleeps until an interrupt or the next deadline, and the
//! bounded [`Mailbox`] interrupt handlers talk to it through. [`input`]
//! holds what every adapter needs between its pins and those seams:
//! encoder decoding, button levels, a touch's phases, and when to read an
//! input that cannot interrupt the core.
//!
//! The crate knows no board, pin or panel controller: a board's adapter
//! implements the seams (ARCHITECTURE.md principle 9), and QEMU's virtual
//! panel is one more [`Display`]. It knows no engine either: what runs is a
//! [`Program`], which a scene crate implements over the engine and a
//! renderer. Without the `testing` feature it needs only `core`, an
//! allocator for what a program brings, and a critical section.
//!
//! Nothing here polls (rule 6). A turn of the loop happens because input
//! arrived, a message was sent, or a deadline the program named came due;
//! between them the host calls [`Wait::wait`] once, with the next
//! deadline armed on the [`Timer`].

#![cfg_attr(not(test), no_std)]

#[cfg(feature = "testing")]
extern crate alloc;

pub mod damage;
pub mod host;
pub mod input;
pub mod mailbox;
pub mod seams;
#[cfg(all(feature = "testing", target_has_atomic = "64"))]
pub mod testing;

pub use damage::{Bands, LineDamage};
pub use host::{Host, HostError, HostStats, Program, Seams, Turn};
pub use mailbox::{Full, Mailbox, Message, Source, Waker};
pub use seams::{
    Band, ButtonEvent, Buttons, Display, Input, Phase, Timer, Touch, TouchEvent, Wait, rgb888,
};
