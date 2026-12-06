//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

#[cfg(feature = "mcp")]
mod conformance;
#[cfg(feature = "mcp")]
mod inspector;
#[cfg(feature = "mcp")]
mod inspector_http;
mod reloader;
mod roots;
mod watch;
