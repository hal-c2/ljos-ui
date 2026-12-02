// rename-qml: keep-file
//! Renamed to [`ljos_syntax`] (scripts/rename-qml.py). This crate re-exports
//! it under its old name for one release, so crates that depend on
//! `qml_syntax` build while they move.

pub use ljos_syntax::*;
