//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod declarative;
mod design;
mod design_fixtures;
mod front;
mod golden_tools;
mod protocol;
