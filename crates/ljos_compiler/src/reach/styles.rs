//! The text styles a program writes: what a build that bakes glyphs for a
//! device without a shaper (`ljos glyphs`) draws at each size, weight and
//! family. Read from an object's `font` group (`font.size: 15`,
//! `font { weight: Font.DemiBold }`) and from a binding of one whose every
//! value is written out (`active ? Font.DemiBold : Font.Normal`).
//!
//! A style that a value computed while the program runs sets is recorded as
//! a [`DynamicKind::TextStyle`](super::DynamicKind::TextStyle), with the
//! place it is written: a bake cannot know it. A desktop build draws any
//! style, so the pass tells the author nothing of it; the baker does.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

use ljos_ir::Literal;
use ljos_syntax::JsText as _;
use oxc_allocator::Allocator;
use oxc_ast::ast::Expression;
use oxc_parser::Parser;
use oxc_span::SourceType;
use oxc_syntax::operator::{LogicalOperator, UnaryOperator};
use serde::{Deserialize, Serialize};

/// One text style a program writes. Each member a program leaves unset is
/// the default's: `None`, normal weight, upright.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TextStyle {
    /// The family named, none for the program's default.
    pub family: Option<String>,
    /// The pixel size (`font.size`, `font.pixelSize`) in whole pixels:
    /// the runtime keeps it as an int, so `19.999` draws at 19.
    pub pixel_size: Option<u32>,
    /// The point size (`font.pointSize`) as written, which a pixel size
    /// set beside it overrides, as in the runtime. It is turned into
    /// pixels, and rounded, only where the screen's dots an inch are
    /// known: rounding it before would round twice.
    pub point_size: Option<PointSize>,
    /// On the 1 to 1000 scale (400 normal, 700 bold).
    pub weight: u16,
    pub italic: bool,
}

/// A point size as written: a number above zero, ordered and hashed by
/// its value, so a style holding one is a key. Read back only through
/// [`PointSize::new`], so a reach written out holds no other.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(into = "f64", try_from = "f64")]
pub struct PointSize(f64);

impl TryFrom<f64> for PointSize {
    type Error = String;

    fn try_from(points: f64) -> Result<Self, Self::Error> {
        Self::new(points).ok_or_else(|| format!("a point size of {points} is not above zero"))
    }
}

impl From<PointSize> for f64 {
    fn from(size: PointSize) -> Self {
        size.0
    }
}

impl PointSize {
    /// None for a size the runtime takes as unset (zero or less) and for
    /// one that is no number.
    #[must_use]
    pub fn new(points: f64) -> Option<Self> {
        (points.is_finite() && points > 0.0).then_some(Self(points))
    }

    #[must_use]
    pub fn get(self) -> f64 {
        self.0
    }
}

impl PartialEq for PointSize {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for PointSize {}

impl PartialOrd for PointSize {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for PointSize {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl Hash for PointSize {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

/// The largest size, in pixels or points, a style is recorded at: a
/// glyph bake draws masks at most 65535 pixels a side.
const LARGEST_SIZE: f64 = 65535.0;

/// A size written out that does not draw at what is written: the pass
/// tells the author of it where it is written, since it is no value
/// computed while the program runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum OddSize {
    /// Under one pixel, not above zero points, or no finite number of
    /// pixels: the runtime takes it as unset, and draws at the point size
    /// or the default size.
    Unset { member: Member, written: f64 },
    /// Larger than a style is recorded at, an infinite point size too.
    TooLarge { member: Member, written: f64 },
}

impl OddSize {
    pub(super) fn message(self) -> String {
        match self {
            Self::Unset {
                member: Member::Points,
                written,
            } if written.is_nan() => format!(
                "a font size of {written} pt is no number, so the runtime takes it as unset and \
                 draws in the default size: write the size meant, or leave it out"
            ),
            Self::Unset {
                member: Member::Points,
                written,
            } => format!(
                "a font size of {written} pt is not above zero, so the runtime takes it as \
                 unset and draws in the default size: write the size meant, or leave it out"
            ),
            // The runtime keeps a pixel size as an int, and no finite
            // number is 0 there.
            Self::Unset { written, .. } if !written.is_finite() => format!(
                "a font size of {written} px is no finite number, so the runtime takes it as \
                 unset and draws at the point size, or in the default size: write the size \
                 meant, or leave it out"
            ),
            Self::Unset { written, .. } => format!(
                "a font size of {written} px is under one pixel, so the runtime takes it as \
                 unset and draws at the point size, or in the default size: write the size \
                 meant, or leave it out"
            ),
            Self::TooLarge { member, written } => {
                let unit = if member == Member::Points { "pt" } else { "px" };
                format!(
                    "a font size of {written} {unit} is larger than a glyph bake draws \
                     ({LARGEST_SIZE} at most), so a build that bakes glyphs leaves it out"
                )
            }
        }
    }
}

/// A member of a `font` group that changes which glyphs are drawn: the
/// others (`letterSpacing`, `underline`) only place or decorate them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Member {
    Family,
    Pixels,
    Points,
    Weight,
    Bold,
    Italic,
}

impl Member {
    pub(super) fn of(name: &str) -> Option<Self> {
        Some(match name {
            "family" => Self::Family,
            // `size` is Ljós's name for the pixel size.
            "size" | "pixelSize" => Self::Pixels,
            "pointSize" => Self::Points,
            "weight" => Self::Weight,
            "bold" => Self::Bold,
            "italic" => Self::Italic,
            _ => return None,
        })
    }
}

/// A value written out for a member.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Value {
    Number(f64),
    Bool(bool),
    Text(String),
    /// `Font.DemiBold`: an enum's key, with its number where the compiler
    /// knows it.
    Key(String, Option<i64>),
}

/// The values each member of one object's `font` may have.
#[derive(Debug, Default)]
pub(super) struct Written {
    family: BTreeSet<Option<String>>,
    pixels: BTreeSet<Option<u32>>,
    points: BTreeSet<Option<PointSize>>,
    weight: BTreeSet<u16>,
    italic: BTreeSet<bool>,
    /// A size larger than a bake draws may be written: one the runtime
    /// draws, so not the default's in its place, but left out.
    pixels_too_large: bool,
    points_too_large: bool,
}

impl Written {
    /// Adds what `values` say `member` may be; false where one of them is
    /// not a value the member takes, which the bake cannot know either. A
    /// size that does not draw at what is written goes to `odd`.
    pub(super) fn add(&mut self, member: Member, values: &[Value], odd: &mut Vec<OddSize>) -> bool {
        values.iter().all(|value| self.add_one(member, value, odd))
    }

    fn add_one(&mut self, member: Member, value: &Value, odd: &mut Vec<OddSize>) -> bool {
        match (member, value) {
            (Member::Family, Value::Text(family)) => {
                self.family
                    .insert((!family.is_empty()).then(|| family.clone()));
            }
            // As the runtime stores `font.pixelSize`: an int, which only
            // above zero is a size.
            (Member::Pixels, &Value::Number(written)) => match to_int32(written) {
                whole if whole <= 0 => {
                    self.pixels.insert(None);
                    odd.push(OddSize::Unset { member, written });
                }
                whole if f64::from(whole) > LARGEST_SIZE => {
                    self.pixels_too_large = true;
                    odd.push(OddSize::TooLarge { member, written });
                }
                whole => {
                    self.pixels.insert(Some(whole.unsigned_abs()));
                }
            },
            // As the runtime stores `font.pointSize`: a double, which only
            // above zero is a size; an infinite one is a size too large.
            (Member::Points, &Value::Number(written)) => match PointSize::new(written) {
                _ if written > LARGEST_SIZE => {
                    self.points_too_large = true;
                    odd.push(OddSize::TooLarge { member, written });
                }
                None => {
                    self.points.insert(None);
                    odd.push(OddSize::Unset { member, written });
                }
                size => {
                    self.points.insert(size);
                }
            },
            (Member::Weight, Value::Number(n)) if n.is_finite() => {
                self.weight.insert(n.clamp(1.0, 1000.0) as u16);
            }
            (Member::Weight, Value::Key(key, number)) => match weight_named(key, *number) {
                Some(weight) => {
                    self.weight.insert(weight);
                }
                None => return false,
            },
            (Member::Bold, Value::Bool(bold)) => {
                self.weight.insert(if *bold { 700 } else { 400 });
            }
            (Member::Italic, Value::Bool(italic)) => {
                self.italic.insert(*italic);
            }
            _ => return false,
        }
        true
    }

    /// Forgets what `member` may be, for a state or an instance that sets
    /// it. A point size set leaves the pixel size be: where the runtime
    /// has one above zero, that one is kept and still wins.
    pub(super) fn clear(&mut self, member: Member) {
        match member {
            Member::Family => self.family.clear(),
            Member::Pixels => {
                self.pixels.clear();
                self.pixels_too_large = false;
            }
            Member::Points => {
                self.points.clear();
                self.points_too_large = false;
            }
            Member::Weight | Member::Bold => self.weight.clear(),
            Member::Italic => self.italic.clear(),
        }
    }

    /// Every style the values make, one of each member's at a time.
    pub(super) fn styles(&self, into: &mut BTreeSet<TextStyle>) {
        fn or<T: Clone + Ord>(set: &BTreeSet<T>, default: T) -> BTreeSet<T> {
            if set.is_empty() {
                BTreeSet::from([default])
            } else {
                set.clone()
            }
        }
        // A size too large is no size the bake draws, and not unset.
        fn sizes<T: Clone + Ord>(
            set: &BTreeSet<Option<T>>,
            too_large: bool,
        ) -> BTreeSet<Option<T>> {
            if too_large {
                set.clone()
            } else {
                or(set, None)
            }
        }
        let family = or(&self.family, None);
        let pixels = sizes(&self.pixels, self.pixels_too_large);
        let points = sizes(&self.points, self.points_too_large);
        let weight = or(&self.weight, 400);
        let italic = or(&self.italic, false);
        for family in &family {
            for &pixel_size in &pixels {
                // A pixel size wins: the point size beside it draws nothing.
                let points = if pixel_size.is_some() {
                    BTreeSet::from([None])
                } else {
                    points.clone()
                };
                for &point_size in &points {
                    for &weight in &weight {
                        for &italic in &italic {
                            into.insert(TextStyle {
                                family: family.clone(),
                                pixel_size,
                                point_size,
                                weight,
                                italic,
                            });
                        }
                    }
                }
            }
        }
    }
}

/// A number as the runtime stores it in an int (ECMAScript's ToInt32):
/// cut towards zero and wrapped to 32 bits, none for no number.
fn to_int32(n: f64) -> i32 {
    if !n.is_finite() {
        return 0;
    }
    let wrapped = n.trunc().rem_euclid(4_294_967_296.0);
    let wrapped = if wrapped >= 2_147_483_648.0 {
        wrapped - 4_294_967_296.0
    } else {
        wrapped
    };
    wrapped as i32
}

/// The weight a `Font` key names. The number the compiler read is taken
/// where it has one; under a type table without it (`LJOS_QT_TYPES=none`)
/// the key says it.
fn weight_named(key: &str, number: Option<i64>) -> Option<u16> {
    if let Some(number) = number {
        return Some(number.clamp(1, 1000) as u16);
    }
    Some(match key {
        "Thin" => 100,
        "ExtraLight" => 200,
        "Light" => 300,
        "Normal" => 400,
        "Medium" => 500,
        "DemiBold" => 600,
        "Bold" => 700,
        "ExtraBold" => 800,
        "Black" => 900,
        _ => return None,
    })
}

/// What a literal written for a member is; none for one that is no value
/// a member takes.
pub(super) fn literal(literal: &Literal) -> Option<Vec<Value>> {
    Some(vec![match literal {
        Literal::Number(n) => Value::Number(*n),
        Literal::Bool(b) => Value::Bool(*b),
        Literal::String(text) => Value::Text(text.clone()),
        Literal::Enum(value) => Value::Key(value.key.clone(), value.value),
        _ => return None,
    }])
}

/// The values a binding's text may have, where each is written out: a
/// number, a string, `Font.Bold`, a choice between such. None where any
/// is computed.
pub(super) fn binding(text: &str) -> Option<Vec<Value>> {
    // Wrapped as the compiler wraps a binding that is an expression.
    let prefix = "function $h() { return (";
    let wrapped = format!("{prefix}{text}\n); }}");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &wrapped, SourceType::ts()).parse_qml_script();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let mut values = Vec::new();
    written(super::returned(&parsed.program)?, &mut values).then_some(values)
}

fn written(expression: &Expression<'_>, out: &mut Vec<Value>) -> bool {
    match expression {
        Expression::NumericLiteral(number) => out.push(Value::Number(number.value)),
        Expression::BooleanLiteral(b) => out.push(Value::Bool(b.value)),
        Expression::StringLiteral(text) => out.push(Value::Text(text.value.text().into_owned())),
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::UnaryNegation => {
            let mut inner = Vec::new();
            if !written(&unary.argument, &mut inner) {
                return false;
            }
            for value in inner {
                match value {
                    Value::Number(n) => out.push(Value::Number(-n)),
                    _ => return false,
                }
            }
        }
        // `Font.DemiBold`; DECISION: only `Font`'s keys, as any other
        // name may be a program's own property.
        Expression::StaticMemberExpression(member) => match &member.object {
            Expression::Identifier(object) if object.name.as_str() == "Font" => {
                out.push(Value::Key(member.property.name.to_string(), None));
            }
            _ => return false,
        },
        Expression::ConditionalExpression(conditional) => {
            return written(&conditional.consequent, out) && written(&conditional.alternate, out);
        }
        // DECISION: `a || b` and `a ?? b` may be either side, whatever
        // `a` is: what is written of it is all the bake knows.
        Expression::LogicalExpression(logical)
            if matches!(
                logical.operator,
                LogicalOperator::Or | LogicalOperator::Coalesce
            ) =>
        {
            return written(&logical.left, out) && written(&logical.right, out);
        }
        Expression::ParenthesizedExpression(inner) => return written(&inner.expression, out),
        Expression::TSAsExpression(inner) => return written(&inner.expression, out),
        Expression::TSSatisfiesExpression(inner) => return written(&inner.expression, out),
        Expression::TSNonNullExpression(inner) => return written(&inner.expression, out),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_between_written_values_is_each_of_them() {
        assert_eq!(
            binding("on || active ? Font.DemiBold : Font.Normal"),
            Some(vec![
                Value::Key("DemiBold".into(), None),
                Value::Key("Normal".into(), None)
            ])
        );
        assert_eq!(
            binding("state === \"set\" ? 58 : 66"),
            Some(vec![Value::Number(58.0), Value::Number(66.0)])
        );
        assert_eq!(binding("theme.size"), None);
        assert_eq!(binding("big ? 30 : theme.size"), None);
    }

    #[test]
    fn each_member_s_values_make_a_style_with_every_other_s() {
        let mut written = Written::default();
        let odd = &mut Vec::new();
        assert!(written.add(
            Member::Pixels,
            &[Value::Number(15.0), Value::Number(20.5)],
            odd
        ));
        assert!(written.add(Member::Weight, &[Value::Key("DemiBold".into(), None)], odd));
        assert!(!written.add(Member::Weight, &[Value::Key("Heavyish".into(), None)], odd));
        assert!(odd.is_empty());
        let mut styles = BTreeSet::new();
        written.styles(&mut styles);
        let sizes: Vec<_> = styles.iter().map(|s| (s.pixel_size, s.weight)).collect();
        assert_eq!(sizes, [(Some(15), 600), (Some(20), 600)]);
    }

    #[test]
    fn a_point_size_read_back_is_one_above_zero() {
        // What a reach written out (`Reach::from_json`) gives back holds
        // only what `PointSize::new` takes.
        for refused in ["0", "-1", "-0.5"] {
            assert!(
                serde_json::from_str::<PointSize>(refused).is_err(),
                "{refused}"
            );
        }
        let read: PointSize = serde_json::from_str("9.5").expect("a point size");
        assert_eq!(read.get(), 9.5);
        assert_eq!(
            serde_json::to_string(&PointSize::new(9.5).expect("above zero")).expect("written"),
            "9.5"
        );
    }
}
