//! Monotonic time in whole microseconds, and the clocks that produce it.
//!
//! The runtime never calls `Instant::now()` directly. Everything asks a
//! [`Clock`], so tests and BDD `advance` steps drive time by hand
//! ([`VirtualClock`]) and the scheduler stays deterministic.
//!
//! Microseconds are enough: the finest thing scheduled is a 1 ms timer, and
//! JS interrupt slices are ~266 us. A `u64` of microseconds lasts half a
//! million years, so arithmetic saturates instead of checking overflow.

use alloc::format;
use alloc::sync::Arc;
use core::ops::{Add, AddAssign, Sub};
#[cfg(target_has_atomic = "64")]
use core::sync::atomic::{AtomicU64, Ordering};
use core::time::Duration;

/// A point on a [`Clock`]'s monotonic timeline, in microseconds since the
/// clock's epoch. Times from different clocks must not be mixed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(u64);

impl Time {
    pub const ZERO: Time = Time(0);
    pub const MAX: Time = Time(u64::MAX);

    pub const fn from_micros(us: u64) -> Time {
        Time(us)
    }

    pub const fn from_millis(ms: u64) -> Time {
        Time(ms.saturating_mul(1000))
    }

    pub const fn as_micros(self) -> u64 {
        self.0
    }

    pub fn saturating_add(self, d: Duration) -> Time {
        Time(self.0.saturating_add(duration_micros(d)))
    }

    pub fn saturating_sub(self, d: Duration) -> Time {
        Time(self.0.saturating_sub(duration_micros(d)))
    }

    /// Time elapsed since `earlier`; zero if `earlier` is in the future.
    pub fn saturating_since(self, earlier: Time) -> Duration {
        Duration::from_micros(self.0.saturating_sub(earlier.0))
    }

    /// Rounds up to a multiple of `granularity` (no-op for a zero granularity).
    pub fn round_up_to(self, granularity: Duration) -> Time {
        let g = duration_micros(granularity);
        if g == 0 {
            return self;
        }
        Time(self.0.div_ceil(g).saturating_mul(g))
    }
}

impl Add<Duration> for Time {
    type Output = Time;
    fn add(self, rhs: Duration) -> Time {
        self.saturating_add(rhs)
    }
}

impl AddAssign<Duration> for Time {
    fn add_assign(&mut self, rhs: Duration) {
        *self = self.saturating_add(rhs);
    }
}

impl Sub<Time> for Time {
    type Output = Duration;
    fn sub(self, rhs: Time) -> Duration {
        self.saturating_since(rhs)
    }
}

pub(crate) fn duration_micros(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
}

/// Source of monotonic time. `Send + Sync` because inbox senders and tests
/// read it from other threads.
pub trait Clock: Send + Sync {
    fn now(&self) -> Time;
}

impl<T: Clock + ?Sized> Clock for Arc<T> {
    fn now(&self) -> Time {
        (**self).now()
    }
}

/// The real monotonic clock. Its epoch is its construction instant. Only with
/// `std`: a host without an operating system reads its own timer.
#[cfg(feature = "std")]
#[derive(Clone, Copy, Debug)]
pub struct SystemClock {
    epoch: Instant,
}

#[cfg(feature = "std")]
impl SystemClock {
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
        }
    }
}

#[cfg(feature = "std")]
impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "std")]
impl Clock for SystemClock {
    fn now(&self) -> Time {
        Time(duration_micros(self.epoch.elapsed()))
    }
}

/// A point in time for measuring how long work took: std's `Instant` with
/// `std`. Code that measures (profiles, slow-turn warnings, deadlines on a
/// slice of work) names this one, so it builds for a host without one.
#[cfg(feature = "std")]
pub use std::time::Instant;

/// Without `std`, a point on the clock the host gave [`set_host_clock`]: the
/// same measurements std's `Instant` gives, from the device's own timer.
/// Before the host gives one, every `Instant` is the same point, so what is
/// measured takes no time and nothing measured warns or runs out.
#[cfg(not(feature = "std"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Instant(Time);

#[cfg(not(feature = "std"))]
static HOST_CLOCK: crate::sync::OnceLock<&'static dyn Clock> = crate::sync::OnceLock::new();

/// Gives [`Instant`] the host's monotonic clock. Only the first call counts:
/// a clock that changed under measurements already taken would make them
/// mean nothing. The clock is the device's own timer, never [`HostClock`],
/// which reads the clock given here and so would call itself.
///
/// # Errors
///
/// When a clock was already given; the one given stays.
#[cfg(not(feature = "std"))]
pub fn set_host_clock(clock: &'static dyn Clock) -> Result<(), &'static dyn Clock> {
    HOST_CLOCK.set(clock).map_err(|_| clock)
}

/// Without `std`, the clock the host gave [`set_host_clock`], as a [`Clock`]:
/// what [`SystemClock`] is on a desktop, for timers and animations. Before
/// the host gives one it stands at [`Time::ZERO`], so nothing comes due.
#[cfg(not(feature = "std"))]
#[derive(Clone, Copy, Debug, Default)]
pub struct HostClock;

#[cfg(not(feature = "std"))]
impl Clock for HostClock {
    fn now(&self) -> Time {
        Instant::now().0
    }
}

#[cfg(not(feature = "std"))]
impl Instant {
    pub fn now() -> Instant {
        Instant(HOST_CLOCK.get().map_or(Time::ZERO, |c| c.now()))
    }

    pub fn elapsed(&self) -> Duration {
        Instant::now().saturating_duration_since(*self)
    }

    pub fn duration_since(&self, earlier: Instant) -> Duration {
        self.saturating_duration_since(earlier)
    }

    pub fn saturating_duration_since(&self, earlier: Instant) -> Duration {
        self.0.saturating_since(earlier.0)
    }

    pub fn checked_duration_since(&self, earlier: Instant) -> Option<Duration> {
        (self.0 >= earlier.0).then(|| self.0.saturating_since(earlier.0))
    }

    pub fn checked_add(&self, d: Duration) -> Option<Instant> {
        self.0
            .0
            .checked_add(u64::try_from(d.as_micros()).ok()?)
            .map(|us| Instant(Time(us)))
    }

    pub fn checked_sub(&self, d: Duration) -> Option<Instant> {
        self.0
            .0
            .checked_sub(u64::try_from(d.as_micros()).ok()?)
            .map(|us| Instant(Time(us)))
    }
}

#[cfg(not(feature = "std"))]
impl Add<Duration> for Instant {
    type Output = Instant;
    fn add(self, rhs: Duration) -> Instant {
        Instant(self.0.saturating_add(rhs))
    }
}

#[cfg(not(feature = "std"))]
impl Sub<Duration> for Instant {
    type Output = Instant;
    fn sub(self, rhs: Duration) -> Instant {
        Instant(self.0.saturating_sub(rhs))
    }
}

#[cfg(not(feature = "std"))]
impl Sub<Instant> for Instant {
    type Output = Duration;
    fn sub(self, rhs: Instant) -> Duration {
        self.saturating_duration_since(rhs)
    }
}

/// A clock that only moves when told to. Clones share one timeline, so a test
/// can hand a clone to the code under test and keep one to `advance`. Only
/// where 64-bit atomics are native: the 32-bit microcontrollers have none.
#[cfg(target_has_atomic = "64")]
#[derive(Clone, Debug, Default)]
pub struct VirtualClock {
    now: Arc<AtomicU64>,
}

#[cfg(target_has_atomic = "64")]
impl VirtualClock {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn starting_at(t: Time) -> Self {
        Self {
            now: Arc::new(AtomicU64::new(t.0)),
        }
    }

    pub fn advance(&self, d: Duration) {
        let us = duration_micros(d);
        // A saturating add keeps the clock monotonic even on absurd input.
        self.now.update(Ordering::AcqRel, Ordering::Acquire, |v| {
            v.saturating_add(us)
        });
    }

    pub fn advance_ms(&self, ms: u64) {
        self.advance(Duration::from_millis(ms));
    }

    /// Whether `other` is a clone of this clock, on the same timeline.
    pub fn same_timeline(&self, other: &VirtualClock) -> bool {
        Arc::ptr_eq(&self.now, &other.now)
    }

    /// Jumps forward to `t`. Time never runs backwards: an earlier `t` is ignored.
    pub fn set(&self, t: Time) {
        self.now.fetch_max(t.0, Ordering::AcqRel);
    }
}

#[cfg(target_has_atomic = "64")]
impl Clock for VirtualClock {
    fn now(&self) -> Time {
        Time(self.now.load(Ordering::Acquire))
    }
}

/// Milliseconds since the UNIX epoch of an RFC 3339 timestamp
/// (`2026-10-11T17:57:09Z`, `2026-10-11T19:57:09.250+02:00`). `None` for
/// anything else. Hand-rolled so that pinning a wall clock needs no date
/// crate in a runtime.
pub fn parse_rfc3339_ms(text: &str) -> Option<f64> {
    let b = text.trim().as_bytes();
    let num = |from: usize, len: usize| -> Option<i64> {
        let d = b.get(from..from + len)?;
        d.iter()
            .all(u8::is_ascii_digit)
            .then(|| d.iter().fold(0i64, |n, c| n * 10 + i64::from(c - b'0')))
    };
    let sep = |at: usize, ok: &[u8]| b.get(at).is_some_and(|c| ok.contains(c));
    if !(sep(4, b"-") && sep(7, b"-") && sep(10, b"Tt ") && sep(13, b":") && sep(16, b":")) {
        return None;
    }
    let (y, mo, d) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    let (h, mi, s) = (num(11, 2)?, num(14, 2)?, num(17, 2)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 60 {
        return None;
    }
    let mut at = 19;
    let mut frac_ms = 0.0;
    if sep(at, b".") {
        let start = at + 1;
        let mut end = start;
        while b.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        if end == start {
            return None;
        }
        let digits = core::str::from_utf8(&b[start..end]).ok()?;
        frac_ms = format!("0.{digits}").parse::<f64>().ok()? * 1000.0;
        at = end;
    }
    let offset_min = match b.get(at)? {
        b'Z' | b'z' if at + 1 == b.len() => 0,
        sign @ (b'+' | b'-') if at + 6 == b.len() && sep(at + 3, b":") => {
            let m = num(at + 1, 2)? * 60 + num(at + 4, 2)?;
            if *sign == b'-' { -m } else { m }
        }
        _ => return None,
    };
    // Days from civil (proleptic Gregorian), valid for any year.
    let y = if mo <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86_400 + h * 3600 + mi * 60 + s - offset_min * 60;
    Some(secs as f64 * 1000.0 + frac_ms)
}

/// The calendar's clock: what time it is on the wall, and the offset of the
/// zone the device is in. A different clock from [`Clock`], which only ever
/// moves forward: a wall clock is set, synced and moved across zones, and
/// what a program shows as the time of day follows it.
///
/// A host without `std` gives one to [`set_host_wall_clock`] (its RTC and the
/// zone its user picked); a `std` host needs none, the system's clock and
/// zone are read instead.
pub trait WallClock: Send + Sync {
    /// Milliseconds since the UNIX epoch, UTC.
    fn unix_ms(&self) -> f64;
    /// Seconds east of UTC of the zone at `unix_ms`, daylight saving
    /// included: the offset can change through the year, so it is asked of
    /// the instant being shown, not once.
    fn utc_offset(&self, unix_ms: f64) -> i32;
}

static HOST_WALL_CLOCK: crate::sync::OnceLock<&'static dyn WallClock> =
    crate::sync::OnceLock::new();

/// Gives the runtime the host's [`WallClock`]. Only the first call counts,
/// like [`Clock`]'s: the clock itself is free to move, it is the source that
/// stays.
///
/// # Errors
///
/// When a wall clock was already given; the one given stays.
pub fn set_host_wall_clock(clock: &'static dyn WallClock) -> Result<(), &'static dyn WallClock> {
    HOST_WALL_CLOCK.set(clock).map_err(|_| clock)
}

/// The wall clock the host gave [`set_host_wall_clock`], if it gave one.
pub fn host_wall_clock() -> Option<&'static dyn WallClock> {
    HOST_WALL_CLOCK.get().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_arithmetic_saturates() {
        let t = Time::from_millis(5);
        assert_eq!(t.as_micros(), 5000);
        assert_eq!(t + Duration::from_millis(1), Time::from_micros(6000));
        assert_eq!(Time::from_millis(1) - Time::from_millis(5), Duration::ZERO);
        assert_eq!(Time::MAX + Duration::from_secs(1), Time::MAX);
        assert_eq!(t.saturating_sub(Duration::from_secs(1)), Time::ZERO);
    }

    #[test]
    fn rounds_up_to_granularity() {
        let ms = Duration::from_millis(1);
        assert_eq!(
            Time::from_micros(1).round_up_to(ms),
            Time::from_micros(1000)
        );
        assert_eq!(
            Time::from_micros(1000).round_up_to(ms),
            Time::from_micros(1000)
        );
        assert_eq!(
            Time::from_micros(1001).round_up_to(ms),
            Time::from_micros(2000)
        );
        assert_eq!(
            Time::from_micros(7).round_up_to(Duration::ZERO),
            Time::from_micros(7)
        );
    }

    #[test]
    fn virtual_clock_is_shared_and_monotonic() {
        let a = VirtualClock::new();
        let b = a.clone();
        assert_eq!(b.now(), Time::ZERO);
        a.advance_ms(3);
        assert_eq!(b.now(), Time::from_millis(3));
        b.set(Time::from_millis(1));
        assert_eq!(a.now(), Time::from_millis(3));
        b.set(Time::from_millis(10));
        assert_eq!(a.now(), Time::from_millis(10));
    }

    #[test]
    fn system_clock_moves_forward() {
        let c = SystemClock::new();
        let t0 = c.now();
        std::thread::sleep(Duration::from_millis(2));
        assert!(c.now() - t0 >= Duration::from_millis(1));
    }

    #[test]
    fn rfc3339_gives_unix_milliseconds() {
        assert_eq!(parse_rfc3339_ms("1970-01-01T00:00:00Z"), Some(0.0));
        assert_eq!(
            parse_rfc3339_ms("2026-10-11T17:57:09Z"),
            Some(1_791_741_429_000.0)
        );
        assert_eq!(
            parse_rfc3339_ms("2026-10-11T19:57:09.250+02:00"),
            Some(1_791_741_429_250.0)
        );
        assert_eq!(
            parse_rfc3339_ms("2000-02-29T00:00:00Z"),
            Some(951_782_400_000.0)
        );
        assert_eq!(parse_rfc3339_ms("yesterday"), None);
        assert_eq!(parse_rfc3339_ms("2026-10-11T17:57:09"), None);
        assert_eq!(parse_rfc3339_ms("2026-13-11T17:57:09Z"), None);
    }
}
