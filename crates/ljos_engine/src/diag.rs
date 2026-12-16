//! The engine's own log lines: `tracing` with the standard library.
//!
//! Without it there is no subscriber to tell and `tracing` is not linked, so
//! a message is formatted into `format_args!` and dropped: the compiler keeps
//! its format right and the arguments it names in use on both builds. Unlike
//! a disabled `tracing` level, that evaluates the arguments, so a log line's
//! arguments stay plain reads with no cost or effect of their own.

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
