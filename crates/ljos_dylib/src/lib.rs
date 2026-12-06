//! Ljós's runtime as one shared library.
//!
//! Every program built statically carries its own copy of the engine, the
//! scene, the renderer and the shell, so two Ljós programs on one machine
//! hold two copies of the same code on disk and in memory. A program that
//! depends on this crate (`use ljos_dylib as _;`) links `ljos` and
//! everything under it from `libljos_dylib-<hash>.so` instead, and every
//! program of a set maps that one file, sharing its pages
//! (docs/research/15-runtime-modules.md, step D1).
//!
//! The crate adds nothing of its own: it is the `ljos` facade, re-exported,
//! with the facade's features passed through by name. The program still
//! writes against `ljos`; rustc finds `ljos` inside this library and links
//! it from there.

pub use ljos::*;
