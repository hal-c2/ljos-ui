//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod arrays;
mod bench;
mod color;
mod common;
mod heap_owners;
mod host;
mod jobs;
mod value_kinds;
