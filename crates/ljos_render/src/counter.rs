//! Ids handed out once each, program-wide (display lists, images).

#[cfg(target_has_atomic = "64")]
use core::sync::atomic::{AtomicU64, Ordering};

/// A program-wide `u64` counter. A 64-bit atomic where the CPU has one; a
/// lock where it does not (a 32-bit microcontroller), since a 32-bit id
/// could wrap in a long-running device and name two lists at once.
pub(crate) struct IdCounter {
    #[cfg(target_has_atomic = "64")]
    next: AtomicU64,
    #[cfg(not(target_has_atomic = "64"))]
    next: ljos_runtime::sync::Lock<u64>,
}

impl IdCounter {
    /// A counter whose first id is `first`.
    pub(crate) const fn starting_at(first: u64) -> Self {
        Self {
            #[cfg(target_has_atomic = "64")]
            next: AtomicU64::new(first),
            #[cfg(not(target_has_atomic = "64"))]
            next: ljos_runtime::sync::Lock::new(first),
        }
    }

    /// An id no earlier call returned.
    pub(crate) fn next(&self) -> u64 {
        #[cfg(target_has_atomic = "64")]
        {
            self.next.fetch_add(1, Ordering::Relaxed)
        }
        #[cfg(not(target_has_atomic = "64"))]
        {
            self.next.write(|n| {
                let id = *n;
                *n += 1;
                id
            })
        }
    }
}
