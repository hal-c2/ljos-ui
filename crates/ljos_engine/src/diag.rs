//! The engine's own log lines: `tracing` with the standard library.
//!
//! Without it there is no subscriber to tell and `tracing` is not linked, so
//! a message is only checked by the compiler, which keeps the arguments it
//! names in use and its format right on both builds.

macro_rules! debug {
    ($($arg:tt)*) => {{
        #[cfg(feature = "std")]
        ::tracing::debug!($($arg)*);
        #[cfg(not(feature = "std"))]
        let _ = ::core::format_args!($($arg)*);
    }};
}

macro_rules! warning {
    ($($arg:tt)*) => {{
        #[cfg(feature = "std")]
        ::tracing::warn!($($arg)*);
        #[cfg(not(feature = "std"))]
        let _ = ::core::format_args!($($arg)*);
    }};
}

pub(crate) use {debug, warning};
