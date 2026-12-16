//! Statics made on first use, a lock, and per-thread statics, with or
//! without the standard library.
//!
//! With `std` they are std's own: [`LazyLock`], [`OnceLock`], an `RwLock`
//! under [`Lock`], and `thread_local!` under [`local!`](crate::local). Without
//! it a critical section guards each of them (the `critical-section` crate,
//! whose implementation the host links: an embedded HAL brings one). That
//! keeps them sound where a chip has a second core or an interrupt handler
//! that reaches the runtime, which a static marked `Sync` on the promise of
//! one thread would not be.
//!
//! What runs inside a critical section is short: a lookup in a cache, an
//! insert, the first build of a static. Interrupts wait for it, so a caller
//! keeps work that allocates a lot or runs script out of the closure it
//! passes.

#[cfg(not(feature = "std"))]
use core::cell::{OnceCell, RefCell};

#[cfg(feature = "std")]
pub use std::sync::{LazyLock, OnceLock};

#[cfg(not(feature = "std"))]
pub use once_cell::sync::{Lazy as LazyLock, OnceCell as OnceLock};

#[cfg(feature = "std")]
#[doc(hidden)]
pub use std::thread_local as __thread_local;

/// A value read and written for the length of a closure: std's `RwLock`
/// with `std`, a critical section without it.
///
/// A panic inside a closure does not poison it: the value is used as the
/// panic left it, as the callers of a cache want.
pub struct Lock<T> {
    #[cfg(feature = "std")]
    inner: std::sync::RwLock<T>,
    #[cfg(not(feature = "std"))]
    inner: critical_section::Mutex<RefCell<T>>,
}

impl<T> Lock<T> {
    pub const fn new(value: T) -> Self {
        Self {
            #[cfg(feature = "std")]
            inner: std::sync::RwLock::new(value),
            #[cfg(not(feature = "std"))]
            inner: critical_section::Mutex::new(RefCell::new(value)),
        }
    }

    /// Runs `f` on the value. With `std` other readers may run at the same
    /// time; without it every reader runs alone, in a critical section.
    ///
    /// # Panics
    ///
    /// Without `std`, when `f` writes to the same lock (std's lock would
    /// deadlock instead).
    pub fn read<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        #[cfg(feature = "std")]
        {
            f(&self
                .inner
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner))
        }
        #[cfg(not(feature = "std"))]
        {
            critical_section::with(|cs| f(&self.inner.borrow(cs).borrow()))
        }
    }

    /// Runs `f` on the value, alone.
    ///
    /// # Panics
    ///
    /// Without `std`, when `f` reads or writes the same lock (std's lock
    /// would deadlock instead).
    pub fn write<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        #[cfg(feature = "std")]
        {
            f(&mut self
                .inner
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner))
        }
        #[cfg(not(feature = "std"))]
        {
            critical_section::with(|cs| f(&mut self.inner.borrow(cs).borrow_mut()))
        }
    }
}

impl<T: Default> Default for Lock<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T> core::fmt::Debug for Lock<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Lock")
    }
}

/// What [`local!`](crate::local) makes without `std`: one value for the whole
/// program, made on first use, reached under a critical section.
///
/// A host without `std` runs the runtime on one thread, so one value is what
/// `thread_local!` would have given it. The critical section is what makes
/// that sound when a second core or an interrupt reaches it anyway, which is
/// also why the value must be `Send`.
#[cfg(not(feature = "std"))]
pub struct Local<T: 'static> {
    cell: critical_section::Mutex<OnceCell<T>>,
    init: fn() -> T,
}

#[cfg(not(feature = "std"))]
impl<T: 'static> Local<T> {
    #[doc(hidden)]
    pub const fn new(init: fn() -> T) -> Self {
        Self {
            cell: critical_section::Mutex::new(OnceCell::new()),
            init,
        }
    }

    /// Runs `f` on the value, made first if this is its first use. As with
    /// `thread_local!`, `f` may reach the same static again.
    pub fn with<R>(&'static self, f: impl FnOnce(&T) -> R) -> R {
        critical_section::with(|cs| f(self.cell.borrow(cs).get_or_init(self.init)))
    }

    /// [`Self::with`], for code written against `LocalKey::try_with`: a value
    /// that lives as long as the program is never gone.
    ///
    /// # Errors
    ///
    /// Never.
    pub fn try_with<R>(
        &'static self,
        f: impl FnOnce(&T) -> R,
    ) -> Result<R, core::convert::Infallible> {
        Ok(self.with(f))
    }
}

#[cfg(not(feature = "std"))]
impl<T: 'static> core::fmt::Debug for Local<T> {
    // Showing the value would take the critical section from inside a
    // formatter, which may already hold it.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Local").finish_non_exhaustive()
    }
}

/// `thread_local!` with `std`; without it, [`Local`] statics.
///
/// Takes the same input `thread_local!` does: one or more statics, each
/// `static NAME: Type = init;` or `static NAME: Type = const { init };`,
/// with attributes and a visibility.
#[macro_export]
macro_rules! local {
    () => {};
    ($(#[$attr:meta])* $vis:vis static $name:ident : $t:ty = const $init:block $(; $($rest:tt)*)?) => {
        $crate::__local_one!($(#[$attr])* $vis static $name: $t = const $init);
        $crate::local!($($($rest)*)?);
    };
    ($(#[$attr:meta])* $vis:vis static $name:ident : $t:ty = $init:expr $(; $($rest:tt)*)?) => {
        $crate::__local_one!($(#[$attr])* $vis static $name: $t = $init);
        $crate::local!($($($rest)*)?);
    };
}

#[cfg(feature = "std")]
#[doc(hidden)]
#[macro_export]
macro_rules! __local_one {
    ($(#[$attr:meta])* $vis:vis static $name:ident : $t:ty = const $init:block) => {
        $crate::sync::__thread_local! { $(#[$attr])* $vis static $name: $t = const $init; }
    };
    ($(#[$attr:meta])* $vis:vis static $name:ident : $t:ty = $init:expr) => {
        $crate::sync::__thread_local! { $(#[$attr])* $vis static $name: $t = $init; }
    };
}

#[cfg(not(feature = "std"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __local_one {
    ($(#[$attr:meta])* $vis:vis static $name:ident : $t:ty = const $init:block) => {
        $(#[$attr])* $vis static $name: $crate::sync::Local<$t> = $crate::sync::Local::new(|| $init);
    };
    ($(#[$attr:meta])* $vis:vis static $name:ident : $t:ty = $init:expr) => {
        $(#[$attr])* $vis static $name: $crate::sync::Local<$t> = $crate::sync::Local::new(|| $init);
    };
}

#[cfg(test)]
mod tests {
    use core::cell::{Cell, RefCell};

    crate::local! {
        static COUNT: Cell<u32> = const { Cell::new(0) };
        /// Two in one block, the second with no `const`.
        static NAMES: RefCell<alloc::vec::Vec<&'static str>> = RefCell::new(alloc::vec::Vec::new());
    }

    #[test]
    fn a_local_keeps_its_value_between_uses() {
        COUNT.with(|c| c.set(c.get() + 1));
        COUNT.with(|c| c.set(c.get() + 1));
        assert_eq!(COUNT.with(Cell::get), 2);
        NAMES.with(|n| n.borrow_mut().push("a"));
        assert_eq!(NAMES.with(|n| n.borrow().len()), 1);
    }

    #[test]
    fn a_lock_reads_what_was_written() {
        static LOCK: super::Lock<u32> = super::Lock::new(1);
        LOCK.write(|v| *v += 1);
        assert_eq!(LOCK.read(|v| *v), 2);
    }

    #[test]
    fn a_lazy_static_is_made_once() {
        static MADE: super::LazyLock<u32> = super::LazyLock::new(|| 7);
        assert_eq!(*MADE, 7);
    }
}
