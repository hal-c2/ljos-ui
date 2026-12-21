//! Paths as QML writes them, with no QML in them: putting one together
//! element by element ([`Builder`]), what can be asked of one that is
//! ([`bounds_of`], [`point_at`], [`lengths`], [`encloses`]) and SVG path
//! data ([`svg::parse`]).
//!
//! Here, not in the crate of the Shape types, so a device with no standard
//! library draws a path from the same steps a desktop does.

mod builder;
pub mod svg;

pub use builder::{Builder, bounds_of, encloses, lengths, point_at};
