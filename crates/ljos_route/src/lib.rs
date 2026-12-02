//! What a router decides, with no engine: which route a location matches,
//! the location a path with parameters names, the location a link from
//! outside the application opens, and where Back goes (ARCHITECTURE.md
//! §10.4).
//!
//! The router of `ljos_quick` (`Router`, `Route`, `Outlet`, `Link`) holds
//! the QML side; this crate is what any host of the same tree shares, the
//! web's among them, so it has no dependency that would not build there.
//!
//! Paths are a subset of WHATWG URLPattern's: literal segments, `:name`
//! for one segment, and `*` as the last segment for the rest of the path.
//! A path is matched a segment at a time, percent-decoded.

mod encode;
mod history;
mod link;
mod location;
mod pattern;
mod table;

pub use encode::{decode, encode_query, encode_segment, encoded_forms};
pub use history::History;
pub use link::deep_link;
pub use location::Location;
pub use pattern::{FillError, Pattern, PatternError, Segment};
pub use table::{Match, RouteId, Table};

/// The name a `*` gives the rest of the path among a match's parameters.
pub const SPLAT: &str = "splat";
