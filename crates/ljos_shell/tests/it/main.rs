//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod accesskit_fork;
mod common;
mod demos;
mod dev;
mod no_eframe;
mod no_mcp;
mod no_parser;
mod shell;
mod tools;
