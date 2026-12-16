//! The process environment, where there is one.
//!
//! Switches (`LJOS_AOT`, `LJOS_TIER1`, Qt's compatibility variables) are read
//! from it on a desktop. A build without the standard library has no process
//! environment, so there every switch keeps its default.

use alloc::string::String;

/// The variable `name`, when it is set and is Unicode.
#[cfg(feature = "std")]
pub(crate) fn var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// No environment: nothing is ever set.
#[cfg(not(feature = "std"))]
pub(crate) fn var(_name: &str) -> Option<String> {
    None
}
