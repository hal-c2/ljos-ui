//! What a `date` property takes: a Date of a script's, and text that is one
//! ([`parse`]). The value is the script's own Date or one made here for the
//! first script that reads it, so an engine without a JS host has no dates
//! and its `date` properties hold what they are given
//! ([`crate::TypeTag::parse`]).

use ljos_js::{DateAt, JsRef};

use crate::value::{JsHandle, Value};

const DAY_MS: f64 = 86_400_000.0;

/// What a `date` holds before it is given anything, and where it is given
/// what is no date without being refused: the Invalid Date.
pub(crate) fn invalid() -> Value {
    made(DateAt::Utc(f64::NAN))
}

/// `v` as a `date` holds it; `None` for what it refuses.
pub(crate) fn from_value(v: &Value) -> Option<Value> {
    match v {
        Value::Js(h) if h.0.is_date() => Some(v.clone()),
        Value::String(s) => parse(s).map(made),
        _ => None,
    }
}

fn made(at: DateAt) -> Value {
    Value::Js(JsHandle(JsRef::date(at)))
}

/// The date a text is: a day (`2020-06-01`), or a day and a time (after a
/// `T` or a space) where the program runs or, with a zone, anywhere.
// Qt 6.11: narrower than JavaScript's `new Date(text)` in the day, whose
// every digit is written, and wider in the time: the last part written may
// have a fraction (`T10.5` is half past ten), a comma for its point, and
// `24:00` is the next day's start.
fn parse(text: &str) -> Option<DateAt> {
    let (day_text, rest) = text.split_at_checked(10)?;
    let b = day_text.as_bytes();
    if !between_parts(b[4]) || !between_parts(b[7]) {
        return None;
    }
    let year = digits(&b[..4])?;
    let month = digits(&b[5..7])?;
    let day = digits(&b[8..])?;
    if year == 0 || !(1..=12).contains(&month) || !(1..=days_in(year, month)).contains(&day) {
        return None;
    }
    let local = |ms| DateAt::Local {
        year: year as i32,
        month,
        day,
        ms,
    };
    if rest.is_empty() {
        return Some(local(0));
    }
    let time = rest.strip_prefix(['T', 't', ' '])?;
    let (time, east) = match time.find(['+', '-']) {
        Some(at) => (&time[..at], Some(minutes_east(&time[at..])?)),
        None => match time.strip_suffix(['Z', 'z']) {
            Some(time) => (time, Some(0)),
            None => (time, None),
        },
    };
    let ms = time_of_day(time)?;
    Some(match east {
        None => local(ms),
        Some(east) => DateAt::Utc(
            days_since_1970(year, month, day) * DAY_MS + f64::from(ms) - f64::from(east) * 60_000.0,
        ),
    })
}

/// What may stand between the year, the month and the day: any ASCII
/// punctuation that is no mathematical sign or other symbol.
fn between_parts(b: u8) -> bool {
    b.is_ascii_punctuation() && !b"$+<=>^`|~".contains(&b)
}

/// The number `b` writes, every byte of it a digit and at least one.
fn digits(b: &[u8]) -> Option<u32> {
    if b.is_empty() || b.len() > 9 {
        return None;
    }
    b.iter().try_fold(0, |n, d| {
        d.is_ascii_digit().then(|| n * 10 + u32::from(d - b'0'))
    })
}

/// The milliseconds into the day `HH`, `HH:MM` or `HH:MM:SS` is, the last
/// of its parts with a fraction or not.
fn time_of_day(text: &str) -> Option<u32> {
    let (whole, fraction) = match text.split_once(['.', ',']) {
        Some((whole, f)) => (whole, Some(f)),
        None => (text, None),
    };
    let mut parts = [0; 3];
    let mut unit_ms = 3_600_000 * 60;
    for (i, part) in whole.split(':').enumerate() {
        let n = digits(part.as_bytes()).filter(|_| part.len() == 2)?;
        *parts.get_mut(i)? = n;
        unit_ms /= 60;
    }
    let part_of = match fraction {
        None => 0.0,
        Some(f) if !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()) => {
            alloc::format!("0.{f}").parse::<f64>().ok()?
        }
        Some(_) => return None,
    };
    let [h, m, s] = parts;
    let next_day = h == 24 && m == 0 && s == 0 && part_of == 0.0;
    if (h > 23 && !next_day) || m > 59 || s > 59 {
        return None;
    }
    let past = (part_of * f64::from(unit_ms)).round() as u32;
    Some(((h * 60 + m) * 60 + s) * 1000 + past)
}

/// How many minutes east of UTC a zone written `+HH:MM`, `+HHMM` or `+HH`
/// is, a digit alone for either part, 16 hours at most.
// Qt 6.11: a space may stand for either part's other digit (`+ 2`, `+2 :00`),
// and `+02:` has no minutes.
fn minutes_east(text: &str) -> Option<i32> {
    let (sign, zone) = text.split_at_checked(1)?;
    let (h, m) = match zone.split_once(':') {
        Some((h, m)) => (h, Some(m).filter(|m| !m.is_empty())),
        None if zone.len() > 2 => {
            let (h, m) = zone.split_at_checked(2)?;
            (h, Some(m))
        }
        None => (zone, None),
    };
    let part = |t: &str| digits(t.trim_ascii().as_bytes()).filter(|_| t.len() <= 2);
    let (h, m) = (part(h)?, m.map_or(Some(0), part)?);
    let all = i32::try_from(h * 60 + m).ok()?;
    (m < 60 && all <= 16 * 60).then_some(if sign == "-" { -all } else { all })
}

fn days_in(year: u32, month: u32) -> u32 {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_since_1970(year: u32, month: u32, day: u32) -> f64 {
    // The year from March, so that a leap day is the last of its year.
    let y = if month > 2 { year } else { year - 1 };
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    f64::from(y * 365 + y / 4 - y / 100 + y / 400 + day_of_year) - 719_468.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_1_june(ms: u32) -> Option<DateAt> {
        Some(DateAt::Local {
            year: 2020,
            month: 6,
            day: 1,
            ms,
        })
    }

    // Every text here was given to a `property date` of Qt 6.11.2 and of
    // 6.12.1, which agree.
    #[test]
    fn a_day_is_four_two_and_two_digits() {
        for text in [
            "2020-06-01",
            "2020/06/01",
            "2020.06.01",
            "2020-06/01",
            "2020:06:01",
            "2020_06_01",
            "2020,06,01",
        ] {
            assert_eq!(parse(text), on_1_june(0), "{text}");
        }
        assert!(parse("2020-02-29").is_some());
        assert_eq!(
            parse("0001-01-01"),
            Some(DateAt::Local {
                year: 1,
                month: 1,
                day: 1,
                ms: 0
            })
        );
        for text in [
            "",
            "5",
            "hello",
            "2020-06",
            "2020-6-1",
            "20200601",
            " 2020-06-01",
            "2020-06-01 ",
            "2020x06x01",
            "2020+06+01",
            "2020|06|01",
            "0000-01-01",
            "2019-02-29",
            "2020-06-31",
            "2020-13-01",
            "+2020-06-01",
            "12020-06-01",
            "Mon Jun 1 2020",
            "10:20:30",
            "２０２０-06-01",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_time_may_be_short_and_its_last_part_a_fraction() {
        const H: u32 = 3_600_000;
        const M: u32 = 60_000;
        for (time, ms) in [
            ("T10", 10 * H),
            ("T10:20", 10 * H + 20 * M),
            (" 10:20:30", 10 * H + 20 * M + 30_000),
            ("t10:20:30", 10 * H + 20 * M + 30_000),
            ("T10:20:30.2509", 10 * H + 20 * M + 30_251),
            ("T10:20:30.0005", 10 * H + 20 * M + 30_001),
            ("T10:20:30.0004", 10 * H + 20 * M + 30_000),
            ("T10:20:30,25", 10 * H + 20 * M + 30_250),
            ("T10:20.5", 10 * H + 20 * M + 30_000),
            ("T10.5", 10 * H + 30 * M),
            ("T10,5", 10 * H + 30 * M),
            ("T10.99999999", 11 * H),
            ("T23:59:59.9999", 24 * H),
            ("T24", 24 * H),
            ("T24:00:00", 24 * H),
        ] {
            let text = alloc::format!("2020-06-01{time}");
            assert_eq!(parse(&text), on_1_june(ms), "{text}");
        }
        for time in [
            "T",
            "Z",
            "T1:2:3",
            "T25:00",
            "T24:01",
            "T24:00:00.5",
            "T10:60",
            "T10:20:60",
            "T10:",
            "T10:20:3",
            "T10:20:30.",
            "T10:20:30.25x",
            "T10-20-30",
            "T10.20.30",
            "T1020",
            "  10:20:30",
            "_10:20:30",
            "T10:20:30UTC",
            "T10:20:30ZZ",
        ] {
            let text = alloc::format!("2020-06-01{time}");
            assert_eq!(parse(&text), None, "{text}");
        }
    }

    #[test]
    fn a_zone_says_when_it_was() {
        // 2020-06-01T10:20:30Z.
        const AT: f64 = 1_591_006_830_000.0;
        const M: f64 = 60_000.0;
        for (zone, at) in [
            ("Z", AT),
            ("z", AT),
            ("+00:00", AT),
            ("-00:00", AT),
            ("+02:00", AT - 120.0 * M),
            ("+0200", AT - 120.0 * M),
            ("+02", AT - 120.0 * M),
            ("+2", AT - 120.0 * M),
            ("+2:00", AT - 120.0 * M),
            ("+020", AT - 120.0 * M),
            ("+002", AT - 2.0 * M),
            ("-2:5", AT + 125.0 * M),
            ("-14:30", AT + 870.0 * M),
            ("+16:00", AT - 960.0 * M),
            ("-16", AT + 960.0 * M),
            ("+ 2", AT - 120.0 * M),
            ("- 2:30", AT + 150.0 * M),
            ("+ 200", AT - 120.0 * M),
            ("+2 ", AT - 120.0 * M),
            ("+2 :00", AT - 120.0 * M),
            ("+2 30", AT - 150.0 * M),
            ("+02: 5", AT - 125.0 * M),
            ("+025 ", AT - 125.0 * M),
            ("+02:", AT - 120.0 * M),
        ] {
            let text = alloc::format!("2020-06-01T10:20:30{zone}");
            assert_eq!(parse(&text), Some(DateAt::Utc(at)), "{text}");
        }
        for zone in [
            "+", "-", "+16:01", "+17", "+200", "+20000", "+02:60", " +02:00", "+02:00 ", "+ ",
            "+  2", "+ 02:00", "+02 ", "+02 :00", "+02: ", "+02: 00", "+:30", "+ :30", "++2",
            "+02:-5",
        ] {
            let text = alloc::format!("2020-06-01T10:20:30{zone}");
            assert_eq!(parse(&text), None, "{text}");
        }
        assert_eq!(
            parse("2020-06-01T24:00:00Z"),
            Some(DateAt::Utc(1_591_056_000_000.0))
        );
    }
}
