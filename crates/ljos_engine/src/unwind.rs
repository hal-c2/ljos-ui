//! Catching a panic, where panics unwind.
//!
//! With the standard library these are std's own. Without it a panic
//! aborts (a bare-metal target has no unwinder), so nothing is ever caught:
//! [`catch_unwind`] runs its closure and returns what it returned, which
//! leaves every `Err` arm of a caller unreachable, as `ljos_runtime` does
//! for its own catch.

#[cfg(feature = "std")]
pub(crate) use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
#[cfg(feature = "std")]
pub(crate) use std::thread::panicking;

#[cfg(not(feature = "std"))]
pub(crate) use core::panic::AssertUnwindSafe;

#[cfg(not(feature = "std"))]
use alloc::boxed::Box;

/// What a caught panic carries, as std's `catch_unwind` returns it.
#[cfg(not(feature = "std"))]
pub(crate) type Payload = Box<dyn core::any::Any + Send>;

/// Runs `f`: a panic in it aborts, so it is never caught.
#[cfg(not(feature = "std"))]
pub(crate) fn catch_unwind<R>(f: impl FnOnce() -> R) -> Result<R, Payload> {
    Ok(f())
}

/// Never called: [`catch_unwind`] catches nothing to pass on.
#[cfg(not(feature = "std"))]
pub(crate) fn resume_unwind(_payload: Payload) -> ! {
    unreachable!("a panic is never caught without the standard library")
}

/// Whether a panic is unwinding: never, since a panic aborts.
#[cfg(not(feature = "std"))]
pub(crate) fn panicking() -> bool {
    false
}
