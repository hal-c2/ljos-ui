//! What a board's adapter needs between its pins and the [`Touch`] and
//! [`Buttons`] seams: the parts that are the same on every board, kept out
//! of the adapters so each is tested once, here, on the host.
//!
//! - [`Quadrature`] turns a rotary encoder's two lines into detents.
//! - [`ButtonLevels`] turns sampled button levels into presses and
//!   releases.
//! - [`Contact`] turns a touch panel's samples (a point, or none) into a
//!   touch's phases.
//! - [`Sampler`] says when an input that cannot interrupt the core (a
//!   panel or button behind an expander whose interrupt line is not wired)
//!   is worth reading: only while it may be in use, so a device at rest
//!   arms no timer for it.
//!
//! [`Touch`]: crate::Touch
//! [`Buttons`]: crate::Buttons

use core::time::Duration;

use ljos_runtime::Time;

use crate::seams::{ButtonEvent, Phase, TouchEvent};

/// A rotary encoder's A and B lines, decoded edge by edge into detents.
///
/// Every change of either line is fed in. A change that follows the Gray
/// code one way or the other is a step; a step back undoes a step forward,
/// so a contact that chatters adds nothing. A detent is counted when its
/// last step lands.
///
/// A read where both lines changed (an edge was missed) is not guessed
/// at: the knob moved two steps one way or the other, so how far it is
/// from its last detent is unknown, and what was counted towards the next
/// is dropped. Counting starts again once the lines read a detent's
/// levels, so a missed edge can lose a detent but never make one up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quadrature {
    state: u8,
    /// Where on the cycle the encoder started, which is a detent.
    origin: i8,
    steps: i8,
    per_detent: i8,
    sign: i8,
    /// Whether `steps` is known: false from a missed edge until the lines
    /// read a detent's levels again.
    synced: bool,
}

/// Position of each `(A << 1) | B` state along the clockwise cycle, where
/// A leads B: 00, 10, 11, 01.
const POSITION: [i8; 4] = [0, 3, 1, 2];

impl Quadrature {
    /// An encoder resting at a detent whose lines read `a` and `b` now,
    /// with `steps_per_detent` edges from one detent to the next (4 when a
    /// detent is a whole cycle, 2 when it is half of one, as on encoders
    /// with half as many pulses as detents, 1 when every edge is one).
    ///
    /// The levels given here are taken to be a detent's: the detents are
    /// counted from them, and found again from them after a missed edge.
    /// Give the levels the encoder rests at, and the levels read now with
    /// [`Quadrature::reading`] when they may not be those. Since a detent's levels repeat
    /// every cycle, `steps_per_detent` divides the cycle's 4 edges: 0 is
    /// taken as 1, and 3 or more as 4.
    pub const fn new(a: bool, b: bool, steps_per_detent: u8) -> Self {
        let per_detent = match steps_per_detent {
            0 | 1 => 1,
            2 => 2,
            _ => 4,
        };
        let state = ((a as u8) << 1) | b as u8;
        Self {
            state,
            origin: POSITION[state as usize],
            steps: 0,
            per_detent,
            sign: 1,
            synced: true,
        }
    }

    /// The same encoder with its lines reading `a` and `b` now, which
    /// need not be a detent's: one turned as it was set up reads between
    /// two. Counting then starts once the lines read a detent's levels,
    /// so the detents stay where [`Quadrature::new`] put them.
    pub const fn reading(mut self, a: bool, b: bool) -> Self {
        let state = ((a as u8) << 1) | b as u8;
        self.state = state;
        self.steps = 0;
        self.synced = (POSITION[state as usize] - self.origin).rem_euclid(self.per_detent) == 0;
        self
    }

    /// The same encoder counted the other way round, for one whose B
    /// leads A when it turns clockwise.
    pub const fn reversed(mut self) -> Self {
        self.sign = -self.sign;
        self
    }

    /// Takes the lines' levels after an edge; returns the detents that
    /// edge completed, clockwise positive (0, or ±1).
    pub fn update(&mut self, a: bool, b: bool) -> i16 {
        let state = (u8::from(a) << 1) | u8::from(b);
        let from = POSITION[usize::from(self.state)];
        let to = POSITION[usize::from(state)];
        self.state = state;
        let at_detent = (to - self.origin).rem_euclid(self.per_detent) == 0;
        let step = match (to - from).rem_euclid(4) {
            0 => return 0,
            1 => 1,
            3 => -1,
            // Both lines moved, direction unknown: what was counted
            // towards a detent is no longer known.
            _ => {
                self.steps = 0;
                self.synced = at_detent;
                return 0;
            }
        };
        if !self.synced {
            // Whether this edge ends a detent or comes back to one is
            // unknown; counting starts from here.
            self.synced = at_detent;
            return 0;
        }
        self.steps += step * self.sign;
        if self.steps >= self.per_detent {
            self.steps -= self.per_detent;
            1
        } else if self.steps <= -self.per_detent {
            self.steps += self.per_detent;
            -1
        } else {
            0
        }
    }
}

/// Up to eight buttons' levels, one bit each (bit `n` is button `n`, set
/// when held), turned into presses and releases as they change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonLevels {
    held: u8,
}

impl ButtonLevels {
    /// Nothing held.
    pub const fn new() -> Self {
        Self { held: 0 }
    }

    /// Takes a sample of the levels; yields what changed since the last,
    /// button by button from bit 0.
    pub fn update(&mut self, held: u8) -> Changes {
        let changed = self.held ^ held;
        self.held = held;
        Changes { changed, held }
    }

    /// The buttons held at the last sample.
    pub fn held(&self) -> u8 {
        self.held
    }
}

/// The presses and releases one sample of [`ButtonLevels`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Changes {
    changed: u8,
    held: u8,
}

impl Iterator for Changes {
    type Item = ButtonEvent;

    fn next(&mut self) -> Option<ButtonEvent> {
        if self.changed == 0 {
            return None;
        }
        let n = self.changed.trailing_zeros() as u16;
        self.changed &= self.changed - 1;
        Some(if self.held & (1 << n) != 0 {
            ButtonEvent::Press(n)
        } else {
            ButtonEvent::Release(n)
        })
    }
}

/// One finger on a touch panel, followed from sample to sample.
///
/// A sample is the point the panel reports, or `None` when it reports
/// none. The first point is a touch's [`Phase::Down`], a new point a
/// [`Phase::Move`], and the first `None` after them its [`Phase::Up`] at
/// the last point seen; a point that did not move is not news.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contact {
    at: Option<(u16, u16)>,
}

impl Contact {
    /// No finger down.
    pub const fn new() -> Self {
        Self { at: None }
    }

    /// Takes a sample; returns what it means for the touch, if anything.
    pub fn update(&mut self, sample: Option<(u16, u16)>) -> Option<TouchEvent> {
        let (phase, (x, y)) = match (self.at, sample) {
            (None, Some(p)) => (Phase::Down, p),
            (Some(was), Some(p)) if was != p => (Phase::Move, p),
            (Some(was), None) => (Phase::Up, was),
            _ => return None,
        };
        self.at = sample;
        Some(TouchEvent { phase, x, y })
    }

    /// Whether a finger was down at the last sample.
    pub fn is_down(&self) -> bool {
        self.at.is_some()
    }
}

/// When to read an input that cannot interrupt the core.
///
/// Sampling starts when something the core does see (an interrupting
/// input, the device starting) says the user is there: [`Sampler::wake`].
/// It goes on every `period` while what is sampled is in use and for
/// `linger` after it was last in use or last woken, then stops, so a
/// device at rest arms nothing for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sampler {
    period: Duration,
    linger: Duration,
    last_active: Time,
    sampling: bool,
}

impl Sampler {
    /// Stopped, sampling every `period` once woken and for `linger` after
    /// the last sign of use.
    ///
    /// A `period` under a microsecond, which [`Time`] cannot tell from
    /// none, is taken as one: a sample due at the instant it was taken
    /// would be due again at once, and the board would spin on it.
    pub const fn new(period: Duration, linger: Duration) -> Self {
        let period = if period.as_nanos() < 1_000 {
            Duration::from_micros(1)
        } else {
            period
        };
        Self {
            period,
            linger,
            last_active: Time::ZERO,
            sampling: false,
        }
    }

    /// The user may be there (at `now`). Returns when to sample first,
    /// or `None` when sampling is already running and its next sample is
    /// already armed.
    pub fn wake(&mut self, now: Time) -> Option<Time> {
        self.last_active = now;
        if self.sampling {
            None
        } else {
            self.sampling = true;
            Some(now + self.period)
        }
    }

    /// A sample was taken at `now`; `busy` when it found the input in use
    /// (a finger down, a button held). Returns when to sample next, or
    /// `None` once sampling has stopped. Input in use is always sampled
    /// again, so its release is seen whatever the linger, zero included.
    pub fn sampled(&mut self, now: Time, busy: bool) -> Option<Time> {
        if busy {
            self.last_active = now;
        }
        self.sampling = busy || now.saturating_since(self.last_active) < self.linger;
        self.sampling.then(|| now + self.period)
    }

    /// Whether a sample is due at some point.
    pub fn is_sampling(&self) -> bool {
        self.sampling
    }
}
