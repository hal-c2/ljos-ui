//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod a11y;
mod common;
mod drop;
mod graft;
mod image;
mod keys;
#[cfg(feature = "quick3d")]
mod scene3d;
mod scripts;
mod text;
mod trim;
mod view;
mod wheel;
