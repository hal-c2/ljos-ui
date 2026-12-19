//! What a board's adapter turns raw input into: encoder edges into detents,
//! button levels into presses and releases, touch samples into a touch's
//! phases, and when an input with no interrupt line is worth sampling.

use std::time::Duration;

use ljos_bare::input::{ButtonLevels, Contact, Quadrature, Sampler};
use ljos_bare::{ButtonEvent, Phase, TouchEvent};
use ljos_runtime::Time;

/// The levels of A and B, clockwise (A leads B), from rest at both low.
const CLOCKWISE: [(bool, bool); 4] = [(true, false), (true, true), (false, true), (false, false)];

fn turn(q: &mut Quadrature, steps: &[(bool, bool)]) -> Vec<i16> {
    steps.iter().map(|&(a, b)| q.update(a, b)).collect()
}

#[test]
fn a_detent_is_counted_when_its_last_edge_lands() {
    // Two edges a detent, as an encoder with half as many pulses as
    // detents has.
    let mut q = Quadrature::new(false, false, 2);
    assert_eq!(turn(&mut q, &CLOCKWISE), [0, 1, 0, 1]);
}

#[test]
fn counter_clockwise_counts_down() {
    let mut q = Quadrature::new(false, false, 2);
    let back: Vec<_> = CLOCKWISE
        .iter()
        .rev()
        .skip(1)
        .copied()
        .chain([(false, false)])
        .collect();
    assert_eq!(turn(&mut q, &back), [0, -1, 0, -1]);
}

#[test]
fn contact_bounce_cancels_out() {
    // A chatters on its first edge before the turn goes on: the edges
    // back and forth cancel, so the detent still counts once.
    let mut q = Quadrature::new(false, false, 2);
    let bouncy = [(true, false), (false, false), (true, false), (true, true)];
    assert_eq!(turn(&mut q, &bouncy), [0, 0, 0, 1]);
}

#[test]
fn a_missed_edge_is_not_guessed() {
    // Both lines changed between two reads: the direction is unknown, so
    // nothing is counted, and the decoder follows from the new levels.
    let mut q = Quadrature::new(false, false, 2);
    assert_eq!(q.update(true, true), 0);
    assert_eq!(turn(&mut q, &[(false, true), (false, false)]), [0, 1]);
}

#[test]
fn an_encoder_wired_the_other_way_round_is_reversed() {
    let mut q = Quadrature::new(false, false, 2).reversed();
    assert_eq!(turn(&mut q, &CLOCKWISE), [0, -1, 0, -1]);
}

#[test]
fn a_full_cycle_a_detent() {
    let mut q = Quadrature::new(false, false, 4);
    assert_eq!(turn(&mut q, &CLOCKWISE), [0, 0, 0, 1]);
}

#[test]
fn levels_become_presses_and_releases() {
    let mut b = ButtonLevels::new();
    assert_eq!(b.update(0b01).collect::<Vec<_>>(), [ButtonEvent::Press(0)]);
    // The same levels again say nothing new.
    assert_eq!(b.update(0b01).count(), 0);
    assert_eq!(
        b.update(0b10).collect::<Vec<_>>(),
        [ButtonEvent::Release(0), ButtonEvent::Press(1)]
    );
    assert_eq!(b.held(), 0b10);
    assert_eq!(b.update(0).collect::<Vec<_>>(), [ButtonEvent::Release(1)]);
}

fn at(phase: Phase, x: u16, y: u16) -> Option<TouchEvent> {
    Some(TouchEvent { phase, x, y })
}

#[test]
fn samples_become_a_touch() {
    let mut c = Contact::new();
    assert_eq!(c.update(None), None);
    assert_eq!(c.update(Some((10, 20))), at(Phase::Down, 10, 20));
    assert!(c.is_down());
    // A finger held still is not news.
    assert_eq!(c.update(Some((10, 20))), None);
    assert_eq!(c.update(Some((12, 25))), at(Phase::Move, 12, 25));
    // A panel reports no point once the finger is gone: the touch ends
    // where it was last seen.
    assert_eq!(c.update(None), at(Phase::Up, 12, 25));
    assert!(!c.is_down());
    assert_eq!(c.update(None), None);
}

const PERIOD: Duration = Duration::from_millis(20);
const LINGER: Duration = Duration::from_secs(5);

fn ms(n: u64) -> Time {
    Time::from_millis(n)
}

#[test]
fn sampling_starts_when_woken_and_stops_once_idle() {
    let mut s = Sampler::new(PERIOD, LINGER);
    assert!(!s.is_sampling());
    assert_eq!(s.wake(ms(1_000)), Some(ms(1_020)));
    assert!(s.is_sampling());
    // Nothing in use: it samples on until the linger is over, then stops,
    // and nothing is armed while idle.
    assert_eq!(s.sampled(ms(1_020), false), Some(ms(1_040)));
    assert_eq!(s.sampled(ms(5_990), false), Some(ms(6_010)));
    assert_eq!(s.sampled(ms(6_010), false), None);
    assert!(!s.is_sampling());
}

#[test]
fn input_in_use_keeps_sampling() {
    let mut s = Sampler::new(PERIOD, LINGER);
    s.wake(ms(0));
    // A finger held down for longer than the linger keeps it going, and
    // the linger counts from when it lifts.
    assert_eq!(s.sampled(ms(9_000), true), Some(ms(9_020)));
    assert_eq!(s.sampled(ms(13_990), false), Some(ms(14_010)));
    assert_eq!(s.sampled(ms(14_000), false), None);
}

#[test]
fn a_wake_while_sampling_arms_nothing_new() {
    let mut s = Sampler::new(PERIOD, LINGER);
    s.wake(ms(0));
    // The alarm is already running; the wake only pushes the linger on.
    assert_eq!(s.wake(ms(4_000)), None);
    assert_eq!(s.sampled(ms(8_000), false), Some(ms(8_020)));
    assert_eq!(s.sampled(ms(9_000), false), None);
    // Once stopped, a wake starts it again.
    assert_eq!(s.wake(ms(20_000)), Some(ms(20_020)));
}
