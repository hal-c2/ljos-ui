//! `Clock` and `Instant` of `Ljos.Core` (docs/DIALECT.md §4.3, §4.15):
//! the time as a reactive value, and a point in time as a number of UTC
//! milliseconds with methods.
//!
//! `Clock.now(r)` is one signal per resolution. A binding that reads it
//! depends on that signal, and the read arms one timer for the next time
//! the value can change: the next second, minute, hour or local midnight.
//! When that timer fires the signal moves only if something still reads
//! it, and those readers arm the next. With no reader there is no timer
//! (ARCHITECTURE.md rule 6): nothing polls.
//!
//! The time and the calendar are the engine's own, with no `std` and no
//! zone database: a program compiled ahead of time keeps time with no JS
//! engine, and with one, its `Clock` and `Instant` call down to these.

use alloc::vec;
use alloc::vec::Vec;
use core::cell::Cell;
use core::time::Duration;

#[cfg(feature = "js")]
use ljos_js::{HostError, HostFn, JsValue};
use ljos_runtime::TimerId;

use crate::engine::Engine;
#[cfg(feature = "js")]
use crate::error::EngineError;
#[cfg(feature = "js")]
use crate::js::JsState;
use crate::value::Value;
use crate::{LjosObject, NodeId, WriteKind};

/// `Clock`, for its `Resolution` enum and its `now`; never made.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Core", name = "Clock", uncreatable, enums = clock_enums)]
pub struct ClockType {}

/// `Instant`, for `Instant.parseIso`, `Instant.parseRfc2822` and
/// `Instant.of`; an instant itself is a value, never an object of this
/// type.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Core", name = "Instant", uncreatable)]
pub struct InstantType {}

/// How often `Clock.now` changes. DECISION: `Hour` and `Day` join the
/// `Second` and `Minute` DIALECT.md names: a date picker's "today" moves at
/// local midnight, and waking it every minute for that would be waste.
fn clock_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![(
        "Resolution",
        vec![("Second", 0), ("Minute", 1), ("Hour", 2), ("Day", 3)],
    )]
}

const RESOLUTIONS: usize = 4;

/// One signal and one armed timer per resolution, kept as an
/// [`Engine::extension`].
#[derive(Default)]
struct ClockState {
    nodes: [Cell<Option<NodeId>>; RESOLUTIONS],
    armed: [Cell<Option<TimerId>>; RESOLUTIONS],
    /// The zone [`Engine::set_utc_offset`] pinned, seconds east of UTC.
    offset: Cell<Option<i32>>,
}

const SECOND_MS: f64 = 1_000.0;
const MINUTE_MS: f64 = 60_000.0;
const HOUR_MS: f64 = 3_600_000.0;
const DAY_MS: f64 = 86_400_000.0;
/// The furthest an instant reaches either side of the epoch, as ECMAScript
/// draws it: past it there is no calendar date, and every field is NaN.
const MAX_MS: f64 = 8.64e15;

/// An instant's fields on the local clock: what `instant.local` reads.
/// `month` counts from 0 and `day_of_week` from Sunday, as `Date`'s do, so a
/// program reads the same numbers with and without a JS engine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalTime {
    pub year: f64,
    pub month: f64,
    pub day: f64,
    pub hours: f64,
    pub minutes: f64,
    pub seconds: f64,
    pub day_of_week: f64,
}

impl LocalTime {
    /// The fields of `unix_ms` in a zone `offset_s` seconds east of UTC, by
    /// the proleptic Gregorian calendar. Every field is NaN for no finite
    /// instant or one past [`MAX_MS`], as an invalid `Date`'s are.
    pub fn at(unix_ms: f64, offset_s: i32) -> LocalTime {
        if !unix_ms.is_finite() || libm::fabs(unix_ms) > MAX_MS {
            return LocalTime {
                year: f64::NAN,
                month: f64::NAN,
                day: f64::NAN,
                hours: f64::NAN,
                minutes: f64::NAN,
                seconds: f64::NAN,
                day_of_week: f64::NAN,
            };
        }
        let local = unix_ms + f64::from(offset_s) * SECOND_MS;
        let days = libm::floor(local / DAY_MS);
        // Whole seconds of the day: what is below a second is never shown.
        let secs = libm::floor((local - days * DAY_MS) / SECOND_MS) as i64;
        let days = days as i64;
        // Days to a civil date, counted in 400-year eras from 0000-03-01
        // so that the leap day is the last of its year.
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        LocalTime {
            year: year as f64,
            month: (month - 1) as f64,
            day: day as f64,
            hours: (secs / 3600) as f64,
            minutes: (secs / 60 % 60) as f64,
            seconds: (secs % 60) as f64,
            // 1970-01-01 was a Thursday.
            day_of_week: (days + 4).rem_euclid(7) as f64,
        }
    }
}

impl Engine {
    /// Pins the zone `Clock` and `Instant` read local time in, seconds east
    /// of UTC; `None` gives back the host's zone (the system's with `std`).
    /// Only theirs: a JS `Date`'s own local methods keep the process's zone.
    pub fn set_utc_offset(&self, offset_s: Option<i32>) {
        self.extension::<ClockState>().offset.set(offset_s);
        // Hours and days begin at other instants in another zone.
        self.clock_jumped();
    }

    /// The wall clock, milliseconds since the UNIX epoch: the one
    /// [`Engine::set_wall_clock_origin`] pinned, else the host's
    /// [`ljos_runtime::WallClock`], else the system's.
    pub fn wall_ms(&self) -> f64 {
        if let Some(ms) = self.wall_clock_ms() {
            return ms;
        }
        if let Some(host) = ljos_runtime::host_wall_clock() {
            return host.unix_ms();
        }
        system_ms()
    }

    /// Seconds east of UTC of the local zone at `unix_ms`: the pinned one,
    /// else the host's, else the system's. With `std` the system's is what
    /// QuickJS's `Date` reads too, so both paths show one time.
    pub fn utc_offset_at(&self, unix_ms: f64) -> i32 {
        if let Some(off) = self.extension::<ClockState>().offset.get() {
            return off;
        }
        if let Some(host) = ljos_runtime::host_wall_clock() {
            return host.utc_offset(unix_ms);
        }
        system_offset(unix_ms)
    }

    /// The fields of `unix_ms` on the local clock.
    pub fn local_time(&self, unix_ms: f64) -> LocalTime {
        let offset = if unix_ms.is_finite() {
            self.utc_offset_at(unix_ms)
        } else {
            0
        };
        LocalTime::at(unix_ms, offset)
    }

    /// `Clock.now(r)`: the time at the start of the step it is in, so every
    /// reader of one resolution sees one value until the next step. The
    /// running binding comes to depend on that step's end.
    pub(crate) fn clock_now(&self, r: usize) -> f64 {
        let ms = self.wall_ms();
        let (start, next) = self.clock_step(ms, r);
        self.clock_track(r, next - ms);
        start
    }

    /// The start of the step `ms` is in, and the start of the next: whole
    /// seconds and minutes in UTC, hours and days on the local clock.
    fn clock_step(&self, ms: f64, r: usize) -> (f64, f64) {
        let unit = match r {
            0 => SECOND_MS,
            1 => MINUTE_MS,
            2 => HOUR_MS,
            _ => DAY_MS,
        };
        if r < 2 {
            let start = libm::floor(ms / unit) * unit;
            return (start, start + unit);
        }
        let off = f64::from(self.utc_offset_at(ms)) * SECOND_MS;
        let step = libm::floor((ms + off) / unit) * unit;
        // A boundary on the local clock is in the offset in force there,
        // which daylight saving may make another than now's.
        let utc = |local: f64| local - f64::from(self.utc_offset_at(local - off)) * SECOND_MS;
        let mut start = utc(step);
        if start > ms {
            start = step - off;
        }
        let mut next = utc(step + unit);
        if next <= ms {
            next = step + unit - off;
        }
        (start, next)
    }

    /// The running binding reads the clock at resolution `r`, whose value
    /// next changes in `delay_ms`: it depends on that resolution's signal,
    /// and a timer is armed for the change unless one already is.
    fn clock_track(&self, r: usize, delay_ms: f64) {
        let st = self.extension::<ClockState>();
        let g = &self.inner.graph;
        let n = match st.nodes[r].get() {
            Some(n) => n,
            None => {
                let n = g
                    .property(g.root(), Value::Int(0))
                    .expect("the root scope is always alive");
                st.nodes[r].set(Some(n));
                n
            }
        };
        let _ = g.try_get(n);
        if st.armed[r].get().is_some() {
            return;
        }
        // Rounded up to the timers' microsecond, never down: a timer a hair
        // early would find the old step and wake once more for nothing.
        let delay = Duration::from_micros(libm::ceil(delay_ms.max(0.0) * 1000.0) as u64);
        let id = self.call_at(self.now() + delay, move |e| e.clock_tick(r));
        st.armed[r].set(Some(id));
    }

    /// The clock at resolution `r` reached its next value. Only a signal
    /// something still reads moves: its readers then arm the next timer.
    fn clock_tick(&self, r: usize) {
        let st = self.extension::<ClockState>();
        st.armed[r].set(None);
        let Some(n) = st.nodes[r].get() else {
            return;
        };
        let g = &self.inner.graph;
        if !g.has_observers(n) {
            return;
        }
        let next = match g.untrack(|| g.try_get(n)) {
            Some(Value::Int(i)) => i.wrapping_add(1),
            _ => 1,
        };
        let _ = g.write(n, Value::Int(next), WriteKind::Initial);
    }

    /// The wall clock jumped (a host pinned it, or let it go): every
    /// armed timer was for a time that may no longer be next, so each is
    /// dropped and its readers asked again.
    pub(crate) fn clock_jumped(&self) {
        let st = self.extension::<ClockState>();
        for r in 0..RESOLUTIONS {
            if let Some(id) = st.armed[r].take() {
                self.cancel_call(id);
                self.clock_tick(r);
            }
        }
    }

    #[cfg(feature = "js")]
    /// Puts `Clock` and `Instant` behind `__ljos_typeStatics` into a new JS
    /// host. The time and the calendar are the engine's, so a script reads
    /// what a program compiled ahead of time reads.
    pub(crate) fn install_clock_globals(&self, js: &JsState) -> Result<(), EngineError> {
        let weak = alloc::rc::Rc::downgrade(&self.inner);
        let now: HostFn = alloc::rc::Rc::new(move |_scope, args| {
            let Some(inner) = weak.upgrade() else {
                return Ok::<_, HostError>(JsValue::Undefined);
            };
            // The prelude checked the resolution.
            let r = match args.first() {
                Some(JsValue::Number(r)) if (0.0..RESOLUTIONS as f64).contains(r) => *r as usize,
                _ => return Ok(JsValue::Undefined),
            };
            Ok(JsValue::Number(Engine::from_inner(inner).clock_now(r)))
        });
        let weak = alloc::rc::Rc::downgrade(&self.inner);
        let local: HostFn = alloc::rc::Rc::new(move |_scope, args| {
            let Some(inner) = weak.upgrade() else {
                return Ok::<_, HostError>(JsValue::Undefined);
            };
            let ms = match args.first() {
                Some(JsValue::Number(ms)) => *ms,
                _ => f64::NAN,
            };
            let t = Engine::from_inner(inner).local_time(ms);
            Ok(JsValue::Array(vec![
                JsValue::Number(t.year),
                JsValue::Number(t.month),
                JsValue::Number(t.day),
                JsValue::Number(t.hours),
                JsValue::Number(t.minutes),
                JsValue::Number(t.seconds),
                JsValue::Number(t.day_of_week),
            ]))
        });
        js.host
            .set_global_function("__ljos_clockNow", now)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_clockLocal", local)
            .map_err(EngineError::js)?;
        js.host
            .eval_script("clock", PRELUDE)
            .map_err(EngineError::js)?;
        Ok(())
    }
}

/// The system's wall clock; with no `std`, a host that gave no
/// [`ljos_runtime::WallClock`] stands at the epoch.
#[cfg(feature = "std")]
fn system_ms() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs_f64() * SECOND_MS,
        Err(e) => -e.duration().as_secs_f64() * SECOND_MS,
    }
}

#[cfg(not(feature = "std"))]
fn system_ms() -> f64 {
    0.0
}

/// The system's zone at `unix_ms`, read as QuickJS's `Date` reads it; with
/// no `std`, UTC.
#[cfg(feature = "std")]
fn system_offset(unix_ms: f64) -> i32 {
    ljos_i18n::zone::LocalZone::at(unix_ms as i64).offset
}

#[cfg(not(feature = "std"))]
fn system_offset(_unix_ms: f64) -> i32 {
    0
}

#[cfg(feature = "js")]
/// `Instant`, `Duration` and `Clock.now`. An instant's own fields are
/// frozen; `valueOf` is its milliseconds, so `<`, `-`, `new Date(i)` and
/// `Locale.current.formatDate(i, …)` take it as they take a number.
const PRELUDE: &str = r#"
(() => {
  const g = globalThis;
  const clockNow = g.__ljos_clockNow;
  const clockLocal = g.__ljos_clockLocal;
  delete g.__ljos_clockNow;
  delete g.__ljos_clockLocal;
  const duration = (ms) => Object.freeze({
    ms,
    seconds: Math.trunc(ms / 1000),
    minutes: Math.trunc(ms / 60000),
    hours: Math.trunc(ms / 3600000),
    days: Math.trunc(ms / 86400000),
  });
  const proto = Object.freeze({
    valueOf() { return this.ms; },
    toString() { return new Date(this.ms).toISOString(); },
    toJSON() { return new Date(this.ms).toISOString(); },
    since(other) { return duration(this.ms - Number(other)); },
    get local() {
      const [year, month, day, hours, minutes, seconds, dayOfWeek] = clockLocal(this.ms);
      return Object.freeze({ year, month, day, hours, minutes, seconds, dayOfWeek });
    },
  });
  const instant = (ms) => Object.freeze(Object.create(proto, {
    ms: { value: ms, enumerable: true },
  }));
  const valid = (ms) => Number.isFinite(ms) ? instant(ms) : undefined;
  g.__ljos_clockStatics = Object.freeze({
    // The time at the start of the step it is in: every reader of one
    // resolution sees one value until the next step.
    now(resolution) {
      const r = resolution ?? 0;
      if (r !== 0 && r !== 1 && r !== 2 && r !== 3)
        throw new TypeError("Clock.now: the resolution is not a Clock.Resolution");
      return instant(clockNow(r));
    },
  });
  g.__ljos_instantStatics = Object.freeze({
    // An instant of milliseconds is always one, as the checker types it:
    // what is no finite number is a mistake in the file, not an answer.
    of: (ms) => {
      const n = Number(ms);
      if (!Number.isFinite(n))
        throw new RangeError("Instant.of: the milliseconds are not a finite number");
      return instant(n);
    },
    parseIso: (text) => typeof text === "string" && /^\d{4}-\d\d-\d\d/.test(text)
      ? valid(Date.parse(text)) : undefined,
    // `Date.parse` reads RFC 2822's form, a day name, a zone name or an
    // offset; anything else is no instant.
    parseRfc2822: (text) => typeof text === "string"
      && /^\s*(?:[A-Za-z]{3},\s*)?\d{1,2}\s+[A-Za-z]{3}\s+\d{2,4}\s+\d\d:\d\d(?::\d\d)?\s*(?:[+-]\d{4}|[A-Za-z]{1,5})?\s*$/.test(text)
      ? valid(Date.parse(text)) : undefined,
  });
})();
"#;

#[cfg(test)]
mod tests {
    use super::LocalTime;

    fn fields(ms: f64, offset_s: i32) -> [f64; 7] {
        let t = LocalTime::at(ms, offset_s);
        [
            t.year,
            t.month,
            t.day,
            t.hours,
            t.minutes,
            t.seconds,
            t.day_of_week,
        ]
    }

    #[test]
    fn the_epoch_is_a_thursday_in_january_1970() {
        assert_eq!(fields(0.0, 0), [1970.0, 0.0, 1.0, 0.0, 0.0, 0.0, 4.0]);
    }

    #[test]
    fn a_millisecond_before_the_epoch_is_the_last_second_of_1969() {
        assert_eq!(fields(-1.0, 0), [1969.0, 11.0, 31.0, 23.0, 59.0, 59.0, 3.0]);
    }

    #[test]
    fn a_leap_day_is_the_twenty_ninth_of_february() {
        // 2000-02-29T00:00:00Z, a Tuesday.
        assert_eq!(
            fields(951_782_400_000.0, 0),
            [2000.0, 1.0, 29.0, 0.0, 0.0, 0.0, 2.0]
        );
    }

    #[test]
    fn an_offset_west_of_utc_moves_the_date_back() {
        // 2026-01-01T03:00:00Z is 22:00 on New Year's Eve at UTC-05:00.
        assert_eq!(
            fields(1_767_236_400_000.0, -5 * 3600),
            [2025.0, 11.0, 31.0, 22.0, 0.0, 0.0, 3.0]
        );
    }

    #[test]
    fn past_the_furthest_instant_every_field_is_nan() {
        for ms in [8.64e15 + 1.0, f64::NAN, f64::INFINITY] {
            assert!(fields(ms, 0).iter().all(|f| f.is_nan()), "{ms}");
        }
        assert_eq!(fields(8.64e15, 0)[0], 275_760.0);
    }
}
