//! The turn marker without the standard library: what `marker.rs` is when
//! the `std` feature is off.
//!
//! The marker is read by the watchdog thread and by an inspector on
//! another thread, and there are no threads to read it here. The engine
//! keeps its place for a marker, so its turns are written the same way,
//! but no marker can be made: every turn takes the path it takes on a
//! desktop with none attached.

use ljos_runtime::time::Instant;

use super::{Cause, Phase, TurnInProgress};

/// What the UI thread of one engine is doing. Without the standard
/// library there is no thread to read it from, so there is never one.
#[derive(Clone, Debug)]
pub enum TurnMarker {}

impl TurnMarker {
    /// The turn in progress, if one is.
    pub fn in_progress(&self) -> Option<TurnInProgress> {
        match *self {}
    }

    /// The phase the UI thread is in now.
    pub fn phase(&self) -> Phase {
        match *self {}
    }

    pub(super) fn reported(&self, _turn: u64) -> bool {
        match *self {}
    }

    pub(super) fn begin(&self, _at: Instant, _phase: Phase, _cause: Cause) -> u64 {
        match *self {}
    }

    pub(super) fn handler(&self, _cause: &Cause) {
        match *self {}
    }

    pub(super) fn swap_phase(&self, _phase: Phase) -> u8 {
        match *self {}
    }

    pub(super) fn restore_phase(&self, _prev: u8) {
        match *self {}
    }

    pub(super) fn close(&self) {
        match *self {}
    }

    pub(super) fn end(&self) {
        match *self {}
    }
}
