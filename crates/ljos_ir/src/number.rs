//! `Number::toString` (ECMA-262 §6.1.6.1.20): the text JavaScript makes of
//! a number. The engine formats with it and the checker names an object's
//! number keys with it (`{ 0.5: … }`), so it lives where both may reach
//! without the runtime linking a parser or the checker the engine.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::string::ToString;

/// `Number::toString(x)` in radix 10.
///
/// Rust's `{:e}` already yields the shortest digit string that round-trips
/// (the same digits ECMAScript asks for, but for a tie: see
/// [`even_on_a_tie`]); only the layout differs, so we take the digits and
/// exponent from it and lay them out per the spec.
pub fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_owned();
    }
    if x == 0.0 {
        // Both +0 and -0.
        return "0".to_owned();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if x < 0.0 {
        return format!("-{}", number_to_string(-x));
    }
    let (digits, e) = shortest_digits(x);
    let k = digits.len() as i32;
    let n = e + 1;
    let mut out = String::with_capacity(24);
    if k <= n && n <= 21 {
        out.push_str(&digits);
        out.extend(core::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        out.push_str(&digits[..n as usize]);
        out.push('.');
        out.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(core::iter::repeat_n('0', (-n) as usize));
        out.push_str(&digits);
    } else {
        let e = n - 1;
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push(if e >= 0 { '+' } else { '-' });
        out.push_str(&e.unsigned_abs().to_string());
    }
    out
}

/// The fewest digits that give `x` (finite and above zero) back, and the
/// power of ten of the first.
pub fn shortest_digits(x: f64) -> (String, i32) {
    let sci = format!("{x:e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    (even_on_a_tie(x, digits), exp.parse().unwrap_or(0))
}

/// Text written into a buffer on the stack; one that does not fit is an
/// error, as the caller then has the digits it started with.
struct StackText {
    buf: [u8; 40],
    len: usize,
}

impl Default for StackText {
    fn default() -> Self {
        StackText {
            buf: [0; 40],
            len: 0,
        }
    }
}

impl core::fmt::Write for StackText {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len + s.len();
        let dest = self.buf.get_mut(self.len..end).ok_or(core::fmt::Error)?;
        dest.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

/// The shortest digits of `x`, the even of the two when `x` is exactly
/// halfway between two that are as short: ECMAScript asks for the one
/// nearest `x` and then the even one, where Rust's rounds the tie up
/// (0.50000762939453125 is 0.5000076293945312, not …313).
fn even_on_a_tie(x: f64, digits: String) -> String {
    let k = digits.len();
    // One digit more, rounded: halfway ends in 5 there, which most never do.
    // It is looked at on the stack first, so that every other number, an
    // index joined into a delegate's text among them, allocates nothing here.
    let mut w = StackText::default();
    if core::fmt::Write::write_fmt(&mut w, format_args!("{x:.k$e}")).is_err() {
        return digits;
    }
    let (buf, len) = (&w.buf, w.len);
    let e_at = buf[..len].iter().position(|&b| b == b'e').unwrap_or(len);
    if e_at == 0 || buf[e_at - 1] != b'5' {
        return digits;
    }
    let sci = format!("{x:.k$e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let longer: String = mantissa.chars().filter(|c| *c != '.').collect();
    let (base, last) = longer.split_at(k);
    if last != "5" || base.ends_with('9') || exact_digits(x) != longer {
        return digits;
    }
    let lower = base.as_bytes()[k - 1] - b'0';
    let even = if lower.is_multiple_of(2) {
        base.to_owned()
    } else {
        let mut upper = base.to_owned();
        upper.pop();
        upper.push(char::from(b'0' + lower + 1));
        upper
    };
    // Halfway is not always inside `x`'s interval: below a power of two
    // the doubles are twice as close, so the lower of the two can be
    // another double (2^-24 is 5.960464477539063e-8; …062e-8 is not it).
    let (lead, rest) = even.split_at(1);
    if format!("{lead}.{rest}e{exp}").parse::<f64>() == Ok(x) {
        even
    } else {
        digits
    }
}

/// Every significant digit of `x`'s exact value, which has as many places
/// after the point as its lowest set bit is below the units.
fn exact_digits(x: f64) -> String {
    let bits = x.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1 << 52) - 1);
    let (mantissa, exp) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | 1 << 52, biased - 1075)
    };
    let places = (-(exp + mantissa.trailing_zeros() as i32)).max(0) as usize;
    let fixed = format!("{x:.places$}");
    fixed
        .chars()
        .filter(|c| *c != '.')
        .collect::<String>()
        .trim_matches('0')
        .to_owned()
}

#[cfg(test)]
mod tests {
    // `f64::powi` is std's.
    extern crate std;

    use super::*;

    #[test]
    fn formats_like_ecmascript() {
        let cases: &[(f64, &str)] = &[
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (-1.5, "-1.5"),
            (0.1, "0.1"),
            (0.1 + 0.2, "0.30000000000000004"),
            (100.0, "100"),
            (1e21, "1e+21"),
            (1e20, "100000000000000000000"),
            (123456789012345680000.0, "123456789012345680000"),
            (1e-6, "0.000001"),
            (1e-7, "1e-7"),
            (1.5e-7, "1.5e-7"),
            (2.5e25, "2.5e+25"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"),
            (f64::NEG_INFINITY, "-Infinity"),
            (f64::MAX, "1.7976931348623157e+308"),
            (5e-324, "5e-324"),
            (12.5, "12.5"),
            // 0.50000762939453125 exactly: halfway between …312 and …313.
            (0.5 + 2f64.powi(-17), "0.5000076293945312"),
            (-0.5 - 2f64.powi(-17), "-0.5000076293945312"),
            (9007199254740993.0, "9007199254740992"),
            // 5.9604644775390625e-8 exactly, but …062 is another double:
            // below a power of two the doubles are twice as close.
            (2f64.powi(-24), "5.960464477539063e-8"),
            (2f64.powi(378), "6.156563468186638e+113"),
        ];
        for (x, want) in cases {
            assert_eq!(number_to_string(*x), *want, "{x:?}");
        }
    }
}
