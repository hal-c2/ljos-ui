//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod additions;
mod ahead;
mod bench;
mod census;
mod cut_short;
mod dispose_bench;
mod edges;
mod lift;
mod loops;
mod model;
mod noted;
mod reach;
mod reparent_scope;
mod semantics;
mod told;
