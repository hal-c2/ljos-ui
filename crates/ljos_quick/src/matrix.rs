//! `matrix4x4`, the value type of `QtQuick` that `Matrix4x4.matrix`,
//! `ShapePath.fillTransform` and Quick3D's projections take.
//!
//! Its members are the sixteen numbers, row by row, each kept as a `float`:
//! `m12` is the first row's second. What a property makes of another value,
//! what each method answers and the words of its errors are those of Qt
//! 6.11.

use std::sync::Arc;

use ljos_engine::{
    Atom, ConvertError, CustomMember, CustomType, CustomValue, LjosValue, TypeTag, Value, Vector4d,
    number_to_shortest,
};

const M: &[CustomMember] = &[
    CustomMember::stored("m11", "real"),
    CustomMember::stored("m12", "real"),
    CustomMember::stored("m13", "real"),
    CustomMember::stored("m14", "real"),
    CustomMember::stored("m21", "real"),
    CustomMember::stored("m22", "real"),
    CustomMember::stored("m23", "real"),
    CustomMember::stored("m24", "real"),
    CustomMember::stored("m31", "real"),
    CustomMember::stored("m32", "real"),
    CustomMember::stored("m33", "real"),
    CustomMember::stored("m34", "real"),
    CustomMember::stored("m41", "real"),
    CustomMember::stored("m42", "real"),
    CustomMember::stored("m43", "real"),
    CustomMember::stored("m44", "real"),
];

/// The name `Qt.matrix4x4` writes all sixteen members by
/// ([`CustomType::with`]). It is none of the type's members, so that no
/// file can write it.
pub(crate) const ROWS: &str = "__ljos_rows";

/// The words Qt has for an argument that is no such value.
const INCOMPATIBLE: &str =
    "Passing incompatible arguments to C++ functions from JavaScript is not allowed.";
const INSUFFICIENT: &str = "Insufficient arguments";

const IDENTITY: [f64; 16] = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 1.0,
];

/// The `matrix4x4` type.
#[derive(Debug)]
pub struct Matrix4x4Type;

/// The one [`Matrix4x4Type`], as the engine registers it.
pub static MATRIX: Matrix4x4Type = Matrix4x4Type;

/// `n` as a member keeps it: a `float`, and no zero is negative, since
/// scripts are given one object for equal values.
fn float(n: f64) -> f64 {
    f64::from(n as f32) + 0.0
}

fn custom(rows: [f64; 16]) -> CustomValue {
    CustomValue::new(
        &MATRIX,
        rows.iter().map(|n| Value::Real(float(*n))).collect(),
    )
}

fn rows_of(v: &CustomValue) -> [f64; 16] {
    let mut rows = IDENTITY;
    for (to, field) in rows.iter_mut().zip(v.fields()) {
        *to = field.to_number();
    }
    rows
}

/// The `matrix4x4` of the sixteen numbers `rows`, row by row.
pub fn matrix_value(rows: [f64; 16]) -> Value {
    Value::from(custom(rows))
}

/// The sixteen numbers of a `matrix4x4`, row by row; `None` for any other
/// value.
pub fn matrix_of(v: &Value) -> Option<[f64; 16]> {
    match v {
        Value::Custom(c) if c.is(&MATRIX) => Some(rows_of(c)),
        _ => None,
    }
}

/// The value of a native property that is a `matrix4x4`; the identity at
/// first.
#[derive(Clone, Debug)]
pub struct Matrix(Arc<CustomValue>);

impl Matrix {
    /// The matrix of `rows`, row by row.
    pub fn new(rows: [f64; 16]) -> Self {
        Self(Arc::new(custom(rows)))
    }

    /// The sixteen numbers, row by row.
    pub fn rows(&self) -> [f64; 16] {
        rows_of(&self.0)
    }
}

impl Default for Matrix {
    fn default() -> Self {
        thread_local! {
            // Every ShapePath and every node has one, and few are written.
            static SHARED: Matrix = Matrix::new(IDENTITY);
        }
        SHARED.with(Clone::clone)
    }
}

impl LjosValue for Matrix {
    fn type_tag() -> TypeTag {
        TypeTag::Custom(Atom::intern(MATRIX.name()))
    }

    fn to_value(&self) -> Value {
        Value::Custom(self.0.clone())
    }

    fn from_value(v: &Value) -> Result<Self, ConvertError> {
        match v {
            Value::Undefined => Ok(Self::default()),
            Value::Custom(c) if c.is(&MATRIX) => Ok(Self(c.clone())),
            _ => match MATRIX.coerce(v) {
                Some(Value::Custom(c)) => Ok(Self(c)),
                _ => Err(ConvertError::new(format!("{v:?}"), MATRIX.name())),
            },
        }
    }
}

/// Sixteen numbers between commas, row by row; any other text has none.
fn rows_in(text: &str) -> Option<[f64; 16]> {
    let mut rows = IDENTITY;
    let mut parts = text.split(',');
    for to in &mut rows {
        *to = parts.next()?.trim().parse().ok()?;
    }
    parts.next().is_none().then_some(rows)
}

/// `rows` without the row `r` and the column `c`: its determinant, with
/// the sign that place has.
fn cofactor(rows: &[f64; 16], r: usize, c: usize) -> f64 {
    let mut a = [0.0; 9];
    let rest = (0..16).filter(|i| i / 4 != r && i % 4 != c);
    for (to, i) in a.iter_mut().zip(rest) {
        *to = rows[i];
    }
    let minor = a[0] * (a[4] * a[8] - a[5] * a[7]) - a[1] * (a[3] * a[8] - a[5] * a[6])
        + a[2] * (a[3] * a[7] - a[4] * a[6]);
    if (r + c) % 2 == 1 { -minor } else { minor }
}

fn determinant(rows: &[f64; 16]) -> f64 {
    (0..4).map(|c| rows[c] * cofactor(rows, 0, c)).sum()
}

/// The identity where `rows` has no inverse.
fn inverted(rows: &[f64; 16]) -> [f64; 16] {
    let d = determinant(rows);
    if d == 0.0 {
        return IDENTITY;
    }
    std::array::from_fn(|i| cofactor(rows, i % 4, i / 4) / d)
}

fn product(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    std::array::from_fn(|i| (0..4).map(|k| a[i / 4 * 4 + k] * b[k * 4 + i % 4]).sum())
}

fn transform(rows: &[f64; 16], v: [f64; 4]) -> [f64; 4] {
    std::array::from_fn(|r| (0..4).map(|c| rows[r * 4 + c] * v[c]).sum())
}

fn vector4d(v: [f64; 4]) -> Value {
    Value::vector4d(v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32)
}

fn times(rows: &[f64; 16], by: &Value) -> Value {
    match by {
        Value::Custom(c) if c.is(&MATRIX) => matrix_value(product(rows, &rows_of(c))),
        Value::Vector3d(v) => {
            let [x, y, z, w] = transform(rows, [v.x.into(), v.y.into(), v.z.into(), 1.0]);
            Value::vector3d((x / w) as f32, (y / w) as f32, (z / w) as f32)
        }
        Value::Vector4d(v) => {
            let Vector4d { x, y, z, w } = **v;
            vector4d(transform(rows, [x.into(), y.into(), z.into(), w.into()]))
        }
        // Qt 6.11: an array is a vector4d there, one that is all zeros.
        Value::List(_) => vector4d([0.0; 4]),
        // Qt 6.11: whatever is none of these is a number, NaN if need be.
        _ => {
            let by = by.to_number();
            matrix_value(rows.map(|n| n * by))
        }
    }
}

/// The point (`x`, `y`, 0) goes to, in perspective.
fn mapped(rows: &[f64; 16], x: f64, y: f64) -> (f64, f64) {
    let [px, py, _, w] = transform(rows, [x, y, 0.0, 1.0]);
    (px / w, py / w)
}

/// The rectangle around where the corners of the given one go.
fn mapped_rect(rows: &[f64; 16], r: &ljos_engine::Rect) -> Value {
    let corners = [
        mapped(rows, r.x, r.y),
        mapped(rows, r.x + r.width, r.y),
        mapped(rows, r.x, r.y + r.height),
        mapped(rows, r.x + r.width, r.y + r.height),
    ];
    let least = |of: fn(&(f64, f64)) -> f64| corners.iter().map(of).fold(f64::INFINITY, f64::min);
    let most =
        |of: fn(&(f64, f64)) -> f64| corners.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
    let (x, y) = (least(|c| c.0), least(|c| c.1));
    Value::rect(x, y, most(|c| c.0) - x, most(|c| c.1) - y)
}

/// The first argument, as a method that needs one asks for it.
fn first(args: &[Value]) -> Result<&Value, String> {
    args.first().ok_or_else(|| INSUFFICIENT.into())
}

/// The matrix a method makes of the argument: what a property would, and the
/// identity of more.
// Qt 6.11: `undefined`, a function, a date and a RegExp are the identity to
// a method, where a property refuses them.
fn matrix_argument(v: &Value) -> Result<[f64; 16], String> {
    if matches!(v, Value::Undefined | Value::Js(_)) {
        return Ok(IDENTITY);
    }
    let made = matrix_of(v).or_else(|| matrix_of(&MATRIX.coerce(v)?));
    made.ok_or_else(|| INCOMPATIBLE.into())
}

/// Which row or column an argument names. Qt reads past the matrix for one
/// it has not; here that row is all zeros.
fn index(args: &[Value]) -> Result<Option<usize>, String> {
    let i = first(args)?.to_number() as i32;
    Ok(usize::try_from(i).ok().filter(|i| *i < 4))
}

impl CustomType for Matrix4x4Type {
    fn name(&self) -> &'static str {
        "matrix4x4"
    }

    fn class_name(&self) -> &'static str {
        "QMatrix4x4"
    }

    fn module(&self) -> &'static str {
        "QtQuick"
    }

    fn members(&self) -> &'static [CustomMember] {
        M
    }

    fn methods(&self) -> &'static [&'static str] {
        &[
            "times",
            "plus",
            "minus",
            "row",
            "column",
            "determinant",
            "inverted",
            "transposed",
            "map",
            "mapRect",
            "fuzzyEquals",
        ]
    }

    fn argument_type(&self, method: &str, i: usize) -> Option<&'static str> {
        match (method, i) {
            ("plus" | "minus" | "fuzzyEquals", 0) => Some("matrix4x4"),
            ("fuzzyEquals", 1) => Some("real"),
            _ => None,
        }
    }

    fn default_fields(&self) -> Vec<Value> {
        IDENTITY.map(Value::Real).to_vec()
    }

    fn text(&self, v: &CustomValue) -> String {
        let numbers = rows_of(v).map(number_to_shortest);
        format!("QMatrix4x4({})", numbers.join(", "))
    }

    /// A member takes whatever a script gives it, as a number: a word is
    /// NaN.
    fn with(&self, v: &CustomValue, name: &str, to: &Value) -> Option<CustomValue> {
        let mut rows = rows_of(v);
        if name == ROWS {
            let Value::List(given) = to else { return None };
            if given.len() != rows.len() {
                return None;
            }
            for (to, n) in rows.iter_mut().zip(given.iter()) {
                *to = n.to_number();
            }
        } else {
            rows[M.iter().position(|m| m.name == name)?] = to.to_number();
        }
        Some(custom(rows))
    }

    fn call(&self, v: &CustomValue, method: &str, args: &[Value]) -> Result<Value, String> {
        let rows = rows_of(v);
        Ok(match method {
            "times" => match args.first() {
                Some(by) => times(&rows, by),
                None => {
                    return Err(
                        "Unable to determine callable overload.  Candidates are:\n    \
                         times(double)\n    times(QVector3D)\n    times(QVector4D)\n    \
                         times(QMatrix4x4)"
                            .into(),
                    );
                }
            },
            "plus" | "minus" => {
                let by = matrix_argument(first(args)?)?;
                let sign = if method == "plus" { 1.0 } else { -1.0 };
                matrix_value(std::array::from_fn(|i| rows[i] + sign * by[i]))
            }
            "row" => vector4d(match index(args)? {
                Some(r) => std::array::from_fn(|c| rows[r * 4 + c]),
                None => [0.0; 4],
            }),
            "column" => vector4d(match index(args)? {
                Some(c) => std::array::from_fn(|r| rows[r * 4 + c]),
                None => [0.0; 4],
            }),
            "determinant" => Value::Real(determinant(&rows)),
            "inverted" => matrix_value(inverted(&rows)),
            "transposed" => matrix_value(std::array::from_fn(|i| rows[i % 4 * 4 + i / 4])),
            "map" => {
                let (x, y) = match first(args)? {
                    Value::Vector3d(v) => (v.x.into(), v.y.into()),
                    Value::String(_) => return Err(INCOMPATIBLE.into()),
                    v => match TypeTag::Point.coerce(v) {
                        Ok(Value::Point(p)) => (p.x, p.y),
                        _ => return Err(INCOMPATIBLE.into()),
                    },
                };
                let (x, y) = mapped(&rows, x, y);
                Value::point(x, y)
            }
            "mapRect" => match first(args)? {
                Value::String(_) => return Err(INCOMPATIBLE.into()),
                v => match TypeTag::Rect.coerce(v) {
                    Ok(Value::Rect(r)) => mapped_rect(&rows, &r),
                    _ => return Err(INCOMPATIBLE.into()),
                },
            },
            "fuzzyEquals" => {
                let Some(other) = args.first() else {
                    return Err(
                        "Unable to determine callable overload.  Candidates are:\n    \
                         fuzzyEquals(QMatrix4x4)\n    fuzzyEquals(QMatrix4x4,double)"
                            .into(),
                    );
                };
                let other = matrix_argument(other)?;
                let within = match args.get(1) {
                    None | Some(Value::Undefined) => 0.00001,
                    Some(n) => n.to_number().abs(),
                };
                // Qt 6.11: within NaN, all are equal.
                Value::Bool(
                    within.is_nan()
                        || rows
                            .iter()
                            .zip(&other)
                            .all(|(a, b)| (a - b).abs() <= within),
                )
            }
            _ => return Err(format!("{method} is not a function")),
        })
    }

    // Qt 6.11: a value or an object that is no matrix makes the identity,
    // while a number, a bool, a url, a date and a function are refused.
    fn coerce(&self, v: &Value) -> Option<Value> {
        match v {
            Value::String(text) => Some(matrix_value(rows_in(text.as_str()).unwrap_or(IDENTITY))),
            Value::Undefined
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Real(_)
            | Value::Enum(_)
            | Value::Url(_)
            | Value::Js(_) => None,
            Value::Custom(c) if c.is(self) => Some(v.clone()),
            Value::Null
            | Value::Color(_)
            | Value::Point(_)
            | Value::IntPoint(_)
            | Value::Size(_)
            | Value::IntSize(_)
            | Value::Rect(_)
            | Value::Font(_)
            | Value::Vector2d(_)
            | Value::Vector3d(_)
            | Value::Vector4d(_)
            | Value::Quaternion(_)
            | Value::Object(_)
            | Value::List(_)
            | Value::Map(_)
            | Value::Custom(_) => Some(matrix_value(IDENTITY)),
        }
    }

    // Qt 6.11: a member that is not there, or is a url, stays the
    // identity's; any other is its number, NaN if need be.
    fn from_fields(&self, field: &dyn Fn(&str) -> Value) -> Option<Value> {
        let mut rows = IDENTITY;
        for (to, member) in rows.iter_mut().zip(M) {
            match field(member.name) {
                Value::Undefined | Value::Url(_) => {}
                n => *to = n.to_number(),
            }
        }
        Some(matrix_value(rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 to 15 and 17.5, row by row.
    fn counted() -> CustomValue {
        custom(std::array::from_fn(|i| {
            if i == 15 { 17.5 } else { i as f64 + 1.0 }
        }))
    }

    fn call(v: &CustomValue, method: &str, args: &[Value]) -> Value {
        MATRIX.call(v, method, args).expect("the method answers")
    }

    fn text(v: &Value) -> String {
        match v {
            Value::Custom(c) => MATRIX.text(c),
            v => panic!("not a matrix: {v:?}"),
        }
    }

    #[test]
    fn a_matrix_inverts_and_a_singular_one_to_the_identity() {
        let m = custom([
            2.0, 0.0, 0.0, 1.0, 0.0, 4.0, 0.0, 2.0, 0.0, 0.0, 8.0, 3.0, 0.0, 0.0, 0.0, 1.0,
        ]);
        assert_eq!(call(&m, "determinant", &[]), Value::Real(64.0));
        assert_eq!(
            text(&call(&m, "inverted", &[])),
            "QMatrix4x4(0.5, 0, 0, -0.5, 0, 0.25, 0, -0.5, 0, 0, 0.125, -0.375, 0, 0, 0, 1)"
        );
        assert_eq!(call(&counted(), "inverted", &[]), matrix_value(IDENTITY));
    }

    #[test]
    fn a_product_is_of_its_arguments_kind() {
        let m = counted();
        assert_eq!(
            call(&m, "times", &[Value::vector4d(1.0, 2.0, 3.0, 4.0)]),
            Value::vector4d(30.0, 70.0, 110.0, 156.0)
        );
        let identity = matrix_value(IDENTITY);
        assert_eq!(call(&m, "times", &[identity]), Value::from(m.clone()));
        let halved = call(&m, "times", &[Value::Real(0.5)]);
        assert_eq!(matrix_of(&halved).map(|r| r[15]), Some(8.75));
        assert!(MATRIX.call(&m, "times", &[]).is_err());
    }

    #[test]
    fn a_rectangle_maps_to_the_one_around_its_corners() {
        let mapped = call(&counted(), "mapRect", &[Value::rect(1.0, 2.0, 3.0, 4.0)]);
        let Value::Rect(r) = mapped else {
            panic!("not a rectangle: {mapped:?}")
        };
        for (is, qt) in [
            (r.x, 0.123077),
            (r.y, 0.410256),
            (r.width, 0.0307692),
            (r.height, 0.0176912),
        ] {
            assert!((is - qt).abs() < 1e-6, "{is} is not Qt's {qt}");
        }
    }

    #[test]
    fn text_is_a_matrix_only_with_sixteen_numbers() {
        let of = |t: &str| MATRIX.coerce(&Value::String(t.into()));
        let sixteen = "1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 17.5";
        assert_eq!(of(sixteen), Some(Value::from(counted())));
        for t in ["", "1", "1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,x"] {
            assert_eq!(of(t), Some(matrix_value(IDENTITY)), "{t:?}");
        }
        assert_eq!(of(&format!("{sixteen},")), Some(matrix_value(IDENTITY)));
    }
}
