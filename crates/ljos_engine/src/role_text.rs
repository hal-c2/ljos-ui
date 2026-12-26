//! What a row of a model reads as where its value becomes text with no
//! binding between: a ComboBox's `textAt` and `currentText`, a list's
//! `section.property`. It is not JavaScript's `String(value)`: Qt reads a
//! role as a C++ value, so a Date is an ISO date, a double is written the
//! short way and what has no text is empty.

use alloc::format;
use alloc::string::String;

use crate::atom::Atom;
use crate::clock_global::{LocalTime, system_offset};
use crate::engine::Engine;
use crate::model::ItemModel;
use crate::number::shortest_digits;
use crate::value::Value;

/// The name a delegate reads its row by, and a role of every row that has
/// such a value.
const MODEL_DATA: &str = "modelData";

impl Engine {
    /// The text a view shows for role `role` of row `row`
    /// ([`Engine::row_role`]): none for a value that has no text, which is
    /// an object, a list, and a point and its like.
    pub fn role_text(&self, model: &dyn ItemModel, row: usize, role: &str) -> Atom {
        self.value_text(&self.row_role(model, row, role))
    }

    /// The text of row `row` by the role a control was given for it
    /// ([`Engine::row_value`]).
    pub fn row_text(&self, model: &dyn ItemModel, row: usize, role: &str) -> Atom {
        self.value_text(&self.row_value(model, row, role))
    }

    /// The value of row `row` by the role a control was given for it, or
    /// the row itself for no role. A row that is a script's object of one
    /// field reads as that field.
    pub fn row_value(&self, model: &dyn ItemModel, row: usize, role: &str) -> Value {
        if !role.is_empty() && role != MODEL_DATA {
            return self.row_role(model, row, role);
        }
        let v = self.row_role(model, row, MODEL_DATA);
        // Qt 6.11: `[{ name: "a" }]` shows "a" with no textRole, and
        // `[["a"]]` nothing. A Date has no field and is its own text.
        let fields = if self.is_js_array(&v) {
            None
        } else {
            self.fields(&v)
        };
        match fields.as_deref() {
            Some([(_, only)]) => only.clone(),
            _ => v,
        }
    }

    /// The text of a role's value; empty for one that has none.
    pub(crate) fn value_text(&self, v: &Value) -> Atom {
        match v {
            Value::Undefined
            | Value::Null
            | Value::Object(_)
            | Value::List(_)
            | Value::Map(_)
            | Value::Point(_)
            | Value::IntPoint(_)
            | Value::Size(_)
            | Value::IntSize(_)
            | Value::Rect(_)
            | Value::Vector2d(_)
            | Value::Vector3d(_)
            | Value::Vector4d(_)
            | Value::Quaternion(_)
            | Value::Custom(_) => Atom::EMPTY,
            Value::Font(f) => Atom::from(crate::value_types::font_string(f)),
            Value::Js(_) => match self.js_date(v) {
                Some(ms) => Atom::from(date_text(ms)),
                None => Atom::EMPTY,
            },
            Value::Bool(_)
            | Value::Int(_)
            | Value::Enum(_)
            | Value::String(_)
            | Value::Url(_)
            | Value::Color(_) => v.to_js_string(),
            Value::Real(_) => property_text(v),
        }
    }
}

/// A Date's time on the system's clock, which is the one the Date itself
/// reads, to the millisecond. Empty for no date and for a year four digits
/// cannot say.
pub(crate) fn date_text(ms: f64) -> String {
    if !ms.is_finite() {
        return String::new();
    }
    let t = LocalTime::at(ms, system_offset(ms));
    if !(1.0..=9999.0).contains(&t.year) {
        return String::new();
    }
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}",
        t.year,
        t.month + 1.0,
        t.day,
        t.hours,
        t.minutes,
        t.seconds,
        // A Date is whole milliseconds.
        (ms as i64).rem_euclid(1000),
    )
}

/// The text of `v` in a string property, for a value that has one.
fn property_text(v: &Value) -> Atom {
    match v {
        Value::Real(n) => Atom::from(double_text(*n)),
        _ => v.to_js_string(),
    }
}

/// A double in the fewest digits that give it back, as `1e+06` or as
/// `1000000`: whichever is shorter, and the second when they are as long.
pub(crate) fn double_text(n: f64) -> String {
    if n.is_nan() {
        return "nan".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "inf" } else { "-inf" }.into();
    }
    if n == 0.0 {
        return "0".into();
    }
    let (digits, exp) = shortest_digits(n.abs());
    let sign = if n < 0.0 { "-" } else { "" };
    let (first, rest) = digits.split_at(1);
    let point = if rest.is_empty() { "" } else { "." };
    let e_sign = if exp < 0 { '-' } else { '+' };
    let short = format!("{first}{point}{rest}e{e_sign}{:02}", exp.unsigned_abs());
    let places = digits.len() as i32;
    let plain = if exp < 0 {
        // "0." and the zeros before the first digit.
        2 + (-exp - 1) + places
    } else if places > exp + 1 {
        places + 1
    } else {
        exp + 1
    };
    if (short.len() as i32) < plain {
        return format!("{sign}{short}");
    }
    // Shorter than an exponent, so never one of the numbers Rust would
    // write hundreds of digits of.
    format!("{n}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_is_written_the_shorter_way() {
        // Qt 6.12.1, `textAt` of a ComboBox.
        let cases: &[(f64, &str)] = &[
            (1e-4, "1e-04"),
            (0.00015, "0.00015"),
            (0.00012345, "0.00012345"),
            (1e-5, "1e-05"),
            (1.5e-5, "1.5e-05"),
            (1.23e-5, "1.23e-05"),
            (1e-7, "1e-07"),
            (0.5, "0.5"),
            (-2.25, "-2.25"),
            (10000.0, "10000"),
            (1e5, "1e+05"),
            (-1e6, "-1e+06"),
            (1e17, "1e+17"),
            (1.5e19, "1.5e+19"),
            (123456789012345680.0, "123456789012345680"),
            (12345678901234567000.0, "12345678901234567000"),
            (9007199254740992.0, "9007199254740992"),
            (123456789.125, "123456789.125"),
            (1.2e21, "1.2e+21"),
            (5e-324, "5e-324"),
            (f64::MAX, "1.7976931348623157e+308"),
            (-0.0, "0"),
            (f64::NAN, "nan"),
            (f64::INFINITY, "inf"),
            (f64::NEG_INFINITY, "-inf"),
        ];
        for (n, text) in cases {
            assert_eq!(double_text(*n), *text, "{n:e}");
        }
    }
}
