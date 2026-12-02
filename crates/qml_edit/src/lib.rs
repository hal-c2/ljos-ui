// rename-qml: keep-file
//! Renamed to [`ljos_edit`] (scripts/rename-qml.py). This crate re-exports
//! it under its old name for one release, so crates that depend on
//! `qml_edit` build while they move.

pub use ljos_edit::*;
