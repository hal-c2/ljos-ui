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
fn a_missed_edge_drops_what_was_counted_towards_a_detent() {
    // 00, 10, 00, 01, 00 with the middle 00 missed: the knob went one
    // edge forward, back and one edge the other way and back, and ends
    // where it started, so no detent is counted.
    let mut q = Quadrature::new(false, false, 2);
    assert_eq!(
        turn(&mut q, &[(true, false), (false, true), (false, false)]),
        [0, 0, 0]
    );
    // Back at a detent's levels, counting goes on from there.
    assert_eq!(turn(&mut q, &CLOCKWISE), [0, 1, 0, 1]);
}

#[test]
fn after_a_missed_edge_counting_waits_for_a_detent() {
    // A whole cycle a detent, started at 00: a missed edge lands on 11,
    // half a cycle away, which is no detent's levels. The edges after it
    // count nothing until 00 is read again, so the next detent still lands
    // on 00 and not two edges early.
    let mut q = Quadrature::new(false, false, 4);
    assert_eq!(
        turn(&mut q, &[(true, true), (false, true), (false, false)]),
        [0, 0, 0]
    );
    assert_eq!(turn(&mut q, &CLOCKWISE), [0, 0, 0, 1]);
}

#[test]
fn a_duplicate_read_keeps_what_was_counted() {
    let mut q = Quadrature::new(false, false, 2);
    assert_eq!(
        turn(&mut q, &[(true, false), (true, false), (true, true)]),
        [0, 0, 1]
    );
}

#[test]
fn detents_are_counted_from_the_levels_the_encoder_started_at() {
    // Started at rest with both lines high: its detents are at 11 and 00.
    let mut q = Quadrature::new(true, true, 2);
    assert_eq!(
        turn(
            &mut q,
            &[(false, true), (false, false), (true, false), (true, true)]
        ),
        [0, 1, 0, 1]
    );
}

#[test]
fn an_encoder_read_between_detents_counts_from_its_resting_levels() {
    // Rests at 11 and 00, but read at 10 as it was set up (the knob was
    // turning): the edge to 11 only finds a detent, and the next detent
    // is counted at 00, not shifted to 01.
    let mut q = Quadrature::new(true, true, 2).reading(true, false);
    assert_eq!(
        turn(
            &mut q,
            &[
                (true, true),
                (false, true),
                (false, false),
                (true, false),
                (true, true)
            ]
        ),
        [0, 0, 1, 0, 1]
    );
}

#[test]
fn an_encoder_read_at_a_detent_counts_at_once() {
    let mut q = Quadrature::new(true, true, 2).reading(false, false);
    assert_eq!(turn(&mut q, &CLOCKWISE), [0, 1, 0, 1]);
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
fn with_no_linger_input_in_use_is_sampled_until_it_is_released() {
    let mut s = Sampler::new(PERIOD, Duration::ZERO);
    assert_eq!(s.wake(ms(0)), Some(ms(20)));
    assert_eq!(s.sampled(ms(20), true), Some(ms(40)));
    assert_eq!(s.sampled(ms(40), true), Some(ms(60)));
    // Released: sampling stops at once.
    assert_eq!(s.sampled(ms(60), false), None);
    assert!(!s.is_sampling());
}

#[test]
fn a_period_too_short_for_time_still_moves_the_next_sample_on() {
    // Half a microsecond is no time at all to `Time`; a sample due at the
    // instant it was taken would be due again at once.
    let mut s = Sampler::new(Duration::from_nanos(500), Duration::ZERO);
    let start = Time::from_micros(7);
    assert_eq!(s.wake(start), Some(Time::from_micros(8)));
    assert_eq!(
        s.sampled(Time::from_micros(8), true),
        Some(Time::from_micros(9))
    );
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
