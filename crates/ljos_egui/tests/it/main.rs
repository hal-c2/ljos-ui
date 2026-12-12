//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod a11y;
#[cfg(feature = "wgpu")]
mod blend;
mod common;
mod drop;
mod graft;
mod image;
mod keys;
mod painter_change;
#[cfg(feature = "quick3d")]
mod scene3d;
mod scripts;
#[cfg(feature = "wgpu")]
mod shader;
mod text;
mod trim;
mod view;
mod wheel;
