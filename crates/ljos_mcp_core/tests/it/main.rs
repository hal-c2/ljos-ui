//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod asleep;
mod http;
mod local;
mod protocol;
mod remote;
