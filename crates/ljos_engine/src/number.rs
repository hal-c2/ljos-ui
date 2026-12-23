//! ECMAScript number conversions (ECMA-262 §7.1.4, §7.1.6, §7.1.4.1.1 and
//! Number::toString, §6.1.6.1.20). Tier-1 bindings and the JS host both
//! follow the spec, so they format and parse numbers alike, or the debug
//! cross-check between tiers fails: QuickJS's own dtoa wrote one digit too
//! many for some powers of two, fixed in Ljós's fork (vendor/QUICKJS.md).

#[cfg(not(feature = "std"))]
use crate::float::FloatExt as _;

/// One formatter for the engine and the checker, so it lives in the crate
/// both may depend on.
pub use ljos_ir::number::number_to_string;
pub(crate) use ljos_ir::number::shortest_digits;

/// ECMAScript `StrWhiteSpaceChar`: WhiteSpace plus LineTerminator. Not
/// Rust's `char::is_whitespace`, which includes U+0085 and excludes U+FEFF.
fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'
            | '\u{000A}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `StringToNumber` (ECMA-262 §7.1.4.1.1). Empty or blank strings are 0;
/// anything that is not a complete `StringNumericLiteral` is NaN.
pub fn string_to_number(s: &str) -> f64 {
    let t = s.trim_matches(is_js_whitespace);
    if t.is_empty() {
        return 0.0;
    }
    let b = t.as_bytes();
    if b.len() > 2 && b[0] == b'0' {
        let radix = match b[1] {
            b'x' | b'X' => 16,
            b'o' | b'O' => 8,
            b'b' | b'B' => 2,
            _ => 0,
        };
        if radix != 0 {
            return parse_radix(&t[2..], radix);
        }
    }
    let (sign, body) = match b[0] {
        b'+' => (1.0, &t[1..]),
        b'-' => (-1.0, &t[1..]),
        _ => (1.0, t),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    if !is_decimal_literal(body.as_bytes()) {
        return f64::NAN;
    }
    // The grammar is checked above; Rust's parser accepts the same strings
    // and rounds correctly.
    body.parse::<f64>().map_or(f64::NAN, |v| sign * v)
}

/// `StrUnsignedDecimalLiteral` without `Infinity`: digits with an optional
/// fraction (either side of the dot may be empty, not both) and an optional
/// signed exponent. No numeric separators.
fn is_decimal_literal(b: &[u8]) -> bool {
    let mut i = 0;
    let int_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - int_start;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        digits += i - frac_start;
    }
    if digits == 0 {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let exp_start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            return false;
        }
    }
    i == b.len()
}

fn parse_radix(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() {
        return f64::NAN;
    }
    // u128 keeps every literal up to 128 bits exact before the single
    // rounding to f64; longer ones accumulate in f64 (rare, slightly off
    // from the spec's single rounding).
    let mut exact: u128 = 0;
    let mut approx: Option<f64> = None;
    for c in digits.chars() {
        let Some(d) = c.to_digit(radix) else {
            return f64::NAN;
        };
        match approx.as_mut() {
            Some(a) => *a = *a * f64::from(radix) + f64::from(d),
            None => match exact
                .checked_mul(u128::from(radix))
                .and_then(|v| v.checked_add(u128::from(d)))
            {
                Some(v) => exact = v,
                None => approx = Some(exact as f64 * f64::from(radix) + f64::from(d)),
            },
        }
    }
    approx.unwrap_or(exact as f64)
}

/// `ToInt32` (ECMA-262 §7.1.6): truncate, then wrap modulo 2^32. NaN and
/// infinities are 0. QML `int` properties store this.
pub fn to_int32(x: f64) -> i32 {
    // Nearly every number a script gives an int is one already: the
    // remainder below costs a call of `fmod`.
    #[allow(clippy::float_cmp)]
    if x == f64::from(x as i32) {
        return x as i32;
    }
    if !x.is_finite() {
        return 0;
    }
    let t = x.trunc();
    let m = t.rem_euclid(4_294_967_296.0);
    (m as u64 as u32) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_like_ecmascript() {
        let cases: &[(&str, f64)] = &[
            ("", 0.0),
            ("   ", 0.0),
            ("\u{FEFF}\n 42 \t", 42.0),
            ("0", 0.0),
            ("-0", -0.0),
            ("+1.5", 1.5),
            (".5", 0.5),
            ("5.", 5.0),
            ("1e3", 1000.0),
            ("1E-2", 0.01),
            ("0x1F", 31.0),
            ("0X1f", 31.0),
            ("0b101", 5.0),
            ("0o17", 15.0),
            ("Infinity", f64::INFINITY),
            ("-Infinity", f64::NEG_INFINITY),
            ("+Infinity", f64::INFINITY),
            ("007", 7.0),
        ];
        for (s, want) in cases {
            let got = string_to_number(s);
            assert!(
                got == *want && got.is_sign_negative() == want.is_sign_negative(),
                "{s:?}: {got:?}"
            );
        }
        for s in [
            "abc",
            "1a",
            "0x",
            "-0x10",
            "1e",
            "e5",
            ".",
            "+",
            "inf",
            "infinity",
            "NaN",
            "1_000",
            "1 2",
            "\u{0085}1",
            "0x1g",
        ] {
            assert!(string_to_number(s).is_nan(), "{s:?}");
        }
    }

    #[test]
    fn int32_wraps() {
        assert_eq!(to_int32(f64::NAN), 0);
        assert_eq!(to_int32(f64::INFINITY), 0);
        assert_eq!(to_int32(-0.0), 0);
        assert_eq!(to_int32(5.9), 5);
        assert_eq!(to_int32(-5.9), -5);
        assert_eq!(to_int32(2_147_483_648.0), i32::MIN);
        assert_eq!(to_int32(4_294_967_297.0), 1);
        assert_eq!(to_int32(-1.0), -1);
    }
}
