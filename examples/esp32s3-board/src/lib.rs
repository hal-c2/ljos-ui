//! What the CrowPanel 2.1" rotary board's firmware decides without
//! touching a register, so a desktop can test it: the CST826's touch
//! report, the PCF8574 expander's port, and how far the SYSTIMER alarm is
//! set. The firmware (`src/main.rs`) reads the bytes and sets the alarm;
//! these say what they mean. Generic input logic (encoder quadrature,
//! button levels, a touch's phases, when to sample) is `ljos_bare::input`'s.
//!
//! The pins, addresses and bits come from the board's schematic and the
//! CST826 datasheet; docs/research/16-small-devices.md cites them.

#![cfg_attr(not(test), no_std)]

pub mod cst826 {
    //! The touch controller (Hynitron CST826, I2C 0x15).

    /// Its 7-bit I2C address.
    pub const ADDRESS: u8 = 0x15;

    /// The first report register: touch count, then the first point's
    /// event, X, ID and Y (`REPORT_LEN` bytes from here).
    pub const REPORT: u8 = 0x02;
    pub const REPORT_LEN: usize = 5;

    const EVENT_UP: u8 = 1;

    /// Where the first finger is, from the report at [`REPORT`]; `None`
    /// when no finger is down. A lift is reported as an "up" event at the
    /// last point, which is no contact: the phase is decided from the
    /// change, by `ljos_bare::input::Contact`.
    pub fn point(report: &[u8; REPORT_LEN]) -> Option<(u16, u16)> {
        let count = report[0] & 0x0f;
        let event = report[1] >> 6;
        if count == 0 || event == EVENT_UP {
            return None;
        }
        let x = (u16::from(report[1] & 0x0f) << 8) | u16::from(report[2]);
        let y = (u16::from(report[3] & 0x0f) << 8) | u16::from(report[4]);
        Some((x, y))
    }

    #[cfg(test)]
    mod tests {
        use super::point;

        #[test]
        fn a_finger_down_reads_its_twelve_bit_point() {
            // One point, event 0 (down), X 0x1DF = 479, ID 0, Y 0x0F0 = 240.
            assert_eq!(point(&[0x01, 0x01, 0xDF, 0x00, 0xF0]), Some((479, 240)));
        }

        #[test]
        fn contact_reads_like_down() {
            // Event 2 (contact) in bits 7:6; ID 1 in bits 7:4 of the Y byte.
            assert_eq!(point(&[0x01, 0x80, 0x0A, 0x10, 0x14]), Some((10, 20)));
        }

        #[test]
        fn a_lift_is_no_contact() {
            assert_eq!(point(&[0x01, 0x40, 0x0A, 0x00, 0x14]), None);
        }

        #[test]
        fn no_touches_is_no_contact() {
            assert_eq!(point(&[0x00, 0x00, 0x0A, 0x00, 0x14]), None);
        }

        #[test]
        fn only_the_low_nibble_counts_touches() {
            assert_eq!(point(&[0xF0, 0x00, 0x0A, 0x00, 0x14]), None);
        }
    }
}

pub mod expander {
    //! The PCF8574 expander (schematic U3): the panel's power and reset,
    //! the touch controller's reset and interrupt, and the knob's press.
    //! Its own interrupt output reaches only a pull-up (R18), not the
    //! ESP32, so what it reads must be sampled.

    use core::time::Duration;

    /// Where the wiki and Elecrow's configuration put it.
    pub const DEFAULT_ADDRESS: u8 = 0x21;

    pub const TP_RST: u8 = 1 << 0;
    pub const TP_INT: u8 = 1 << 2;
    /// The gate of the panel's PMOS power switch: high is off.
    pub const LCD_POWER_OFF: u8 = 1 << 3;
    pub const LCD_RST: u8 = 1 << 4;
    pub const KNOB_SW: u8 = 1 << 5;
    /// A PCF8574 pin written 1 is a weak-pull-up input, so the pins read
    /// as inputs (and the unused ones) are always written high.
    pub const INPUTS: u8 = (1 << 1) | TP_INT | KNOB_SW | (1 << 6) | (1 << 7);

    /// Bit 0 of `ljos_bare::input::ButtonLevels`: the knob's press, the
    /// board's one button and its confirm.
    pub const CONFIRM: u8 = 0;

    /// Powers the panel off with it and touch held in reset, on, then
    /// lets both out of reset: each port value and how long to wait after
    /// writing it. The ST7701S wants 120 ms after reset, the CST826 100.
    pub const POWER_UP: [(u8, Duration); 3] = [
        (INPUTS | LCD_POWER_OFF, Duration::from_millis(20)),
        (INPUTS, Duration::from_millis(20)),
        (INPUTS | TP_RST | LCD_RST, Duration::from_millis(120)),
    ];

    /// The port value once powered up, which every later write keeps.
    pub const RUNNING: u8 = POWER_UP[2].0;

    /// How often a power-up write is tried before the panel is given up
    /// on: a write can lose arbitration to noise once, but an expander
    /// that refuses three in a row is not there.
    pub const WRITE_TRIES: u32 = 3;

    /// A power-up step's write never took.
    #[derive(Debug, PartialEq, Eq)]
    pub struct PowerUpFailed<E> {
        /// The port value it was writing.
        pub port: u8,
        /// The bus's error on its last try.
        pub error: E,
    }

    /// Writes [`POWER_UP`]'s steps in order with `write`, waiting each
    /// one's time with `wait` once its write took. A failed write is tried
    /// again, up to [`WRITE_TRIES`] in all; one that never takes stops the
    /// sequence there, since every later step assumes the earlier ones
    /// (the panel's reset released while its power is still off would
    /// leave it unstarted, and nothing would say why).
    ///
    /// # Errors
    ///
    /// [`PowerUpFailed`] with the step's port value and the last error.
    pub fn power_up<E>(
        mut write: impl FnMut(u8) -> Result<(), E>,
        mut wait: impl FnMut(Duration),
    ) -> Result<(), PowerUpFailed<E>> {
        for (port, after) in POWER_UP {
            let mut tries = 1;
            while let Err(error) = write(port) {
                if tries == WRITE_TRIES {
                    return Err(PowerUpFailed { port, error });
                }
                tries += 1;
            }
            wait(after);
        }
        Ok(())
    }

    /// The expander among the addresses that answered a bus scan: the
    /// documented one, else the first a PCF8574 (0x20-0x27) or PCF8574A
    /// (0x38-0x3f) can have, since the schematic's note disagrees with the
    /// wiki.
    pub fn choose(found: &[u8]) -> Option<u8> {
        if found.contains(&DEFAULT_ADDRESS) {
            return Some(DEFAULT_ADDRESS);
        }
        found
            .iter()
            .copied()
            .find(|a| (0x20..=0x27).contains(a) || (0x38..=0x3f).contains(a))
    }

    /// The touch controller says it has a report (its line is active low).
    pub fn touch_pending(port: u8) -> bool {
        port & TP_INT == 0
    }

    /// The buttons held, one bit each, for `ButtonLevels::update`.
    pub fn buttons_held(port: u8) -> u8 {
        u8::from(port & KNOB_SW == 0) << CONFIRM
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_documented_address_wins() {
            assert_eq!(choose(&[0x15, 0x20, 0x21]), Some(0x21));
        }

        #[test]
        fn else_the_first_pcf8574_address_that_answered() {
            assert_eq!(choose(&[0x15, 0x3c]), Some(0x3c));
            assert_eq!(choose(&[0x15, 0x24, 0x3c]), Some(0x24));
        }

        #[test]
        fn the_touch_controller_alone_is_no_expander() {
            assert_eq!(choose(&[0x15]), None);
            assert_eq!(choose(&[]), None);
        }

        #[test]
        fn the_knob_press_is_low() {
            assert_eq!(buttons_held(RUNNING), 0);
            assert_eq!(buttons_held(RUNNING & !KNOB_SW), 1 << CONFIRM);
        }

        #[test]
        fn touch_is_pending_while_its_line_is_low() {
            assert!(!touch_pending(RUNNING));
            assert!(touch_pending(RUNNING & !TP_INT));
        }

        extern crate std;
        use std::vec::Vec;

        #[derive(Debug, PartialEq)]
        enum Step {
            Write(u8),
            Wait(Duration),
        }

        #[test]
        fn power_up_writes_each_step_and_waits_after_it() {
            // Both closures log, so the log is shared.
            let log = core::cell::RefCell::new(Vec::new());
            let done = power_up(
                |port| {
                    log.borrow_mut().push(Step::Write(port));
                    Ok::<(), ()>(())
                },
                |d| log.borrow_mut().push(Step::Wait(d)),
            );
            assert_eq!(done, Ok(()));
            let expected: Vec<_> = POWER_UP
                .iter()
                .flat_map(|&(port, d)| [Step::Write(port), Step::Wait(d)])
                .collect();
            assert_eq!(log.into_inner(), expected);
        }

        #[test]
        fn a_power_up_write_that_fails_once_is_tried_again() {
            let mut failures = 1;
            let mut writes = Vec::new();
            let done = power_up(
                |port| {
                    writes.push(port);
                    if port == INPUTS && failures > 0 {
                        failures -= 1;
                        return Err("nack");
                    }
                    Ok(())
                },
                |_| {},
            );
            assert_eq!(done, Ok(()));
            assert_eq!(writes, [POWER_UP[0].0, INPUTS, INPUTS, RUNNING]);
        }

        #[test]
        fn power_up_stops_at_a_write_that_never_takes() {
            let mut writes = Vec::new();
            let mut waits = 0;
            let done = power_up(
                |port| {
                    writes.push(port);
                    if port == INPUTS { Err("nack") } else { Ok(()) }
                },
                |_| waits += 1,
            );
            assert_eq!(
                done,
                Err(PowerUpFailed {
                    port: INPUTS,
                    error: "nack"
                })
            );
            // Tried WRITE_TRIES times, with no wait after it and no reset
            // released while the panel's power may be off.
            assert_eq!(writes, [POWER_UP[0].0, INPUTS, INPUTS, INPUTS]);
            assert_eq!(waits, 1);
        }

        #[test]
        fn power_up_ends_powered_with_both_resets_released() {
            assert_eq!(RUNNING & LCD_POWER_OFF, 0);
            assert_eq!(RUNNING & (TP_RST | LCD_RST), TP_RST | LCD_RST);
            assert_eq!(POWER_UP[0].0 & LCD_POWER_OFF, LCD_POWER_OFF);
            // Inputs stay written high in every step.
            assert!(POWER_UP.iter().all(|&(port, _)| port & INPUTS == INPUTS));
        }
    }
}

pub mod alarm {
    //! How far to set a one-shot SYSTIMER alarm for a deadline.
    //!
    //! The alarm counts 16 MHz ticks in a 52-bit comparator, set as "now
    //! plus a timeout", so a deadline further off than it holds is reached
    //! in legs: the alarm's interrupt asks again and sets the next leg.

    use core::time::Duration;

    use ljos_runtime::Time;

    /// Shorter than this, the deadline may pass while the alarm is set,
    /// and a comparator set behind the counter waits for it to wrap.
    pub const MIN_LEG: Duration = Duration::from_micros(50);

    /// Half the comparator's 2^52 ticks at 16 MHz (2^48 µs), so "now plus
    /// a leg" does not wrap in the board's first four and a half years.
    pub const MAX_LEG: Duration = Duration::from_micros(1 << 47);

    /// The timeout to set at `now` for `at`, or `None` when it is due
    /// already and nothing needs setting.
    pub fn next_leg(now: Time, at: Time) -> Option<Duration> {
        let left = at.saturating_since(now);
        (!left.is_zero()).then(|| left.clamp(MIN_LEG, MAX_LEG))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_deadline_ahead_is_its_distance() {
            let now = Time::from_millis(1_000);
            assert_eq!(
                next_leg(now, Time::from_millis(1_250)),
                Some(Duration::from_millis(250))
            );
        }

        #[test]
        fn a_due_deadline_sets_nothing() {
            let now = Time::from_millis(1_000);
            assert_eq!(next_leg(now, now), None);
            assert_eq!(next_leg(now, Time::from_millis(900)), None);
        }

        #[test]
        fn a_near_deadline_waits_the_shortest_leg() {
            let now = Time::from_micros(1_000);
            assert_eq!(next_leg(now, Time::from_micros(1_001)), Some(MIN_LEG));
        }

        #[test]
        fn a_far_deadline_is_reached_in_legs() {
            let now = Time::ZERO;
            let at = Time::ZERO + MAX_LEG + MAX_LEG + Duration::from_secs(1);
            let first = next_leg(now, at).expect("not due");
            assert_eq!(first, MAX_LEG);
            let then = Time::ZERO + first;
            assert_eq!(next_leg(then, at), Some(MAX_LEG));
            let last = then + MAX_LEG;
            assert_eq!(next_leg(last, at), Some(Duration::from_secs(1)));
            assert_eq!(next_leg(last + Duration::from_secs(1), at), None);
        }
    }
}
