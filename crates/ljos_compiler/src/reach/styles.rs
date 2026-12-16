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

use std::collections::BTreeSet;

use ljos_ir::Literal;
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
    /// The pixel size (`font.size`, `font.pixelSize`) in 64ths of a pixel.
    pub pixel_size_64: Option<u32>,
    /// The point size (`font.pointSize`) in 64ths of a point, which a
    /// pixel size set beside it overrides, as in the runtime.
    pub point_size_64: Option<u32>,
    /// On the 1 to 1000 scale (400 normal, 700 bold).
    pub weight: u16,
    pub italic: bool,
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
    points: BTreeSet<Option<u32>>,
    weight: BTreeSet<u16>,
    italic: BTreeSet<bool>,
}

impl Written {
    /// Adds what `values` say `member` may be; false where one of them is
    /// not a value the member takes, which the bake cannot know either.
    pub(super) fn add(&mut self, member: Member, values: &[Value]) -> bool {
        values.iter().all(|value| self.add_one(member, value))
    }

    fn add_one(&mut self, member: Member, value: &Value) -> bool {
        match (member, value) {
            (Member::Family, Value::Text(family)) => {
                self.family
                    .insert((!family.is_empty()).then(|| family.clone()));
            }
            (Member::Pixels, Value::Number(n)) => match sixty_fourths(*n) {
                Some(size) => {
                    self.pixels.insert(Some(size));
                }
                None => return false,
            },
            (Member::Points, Value::Number(n)) => match sixty_fourths(*n) {
                Some(size) => {
                    self.points.insert(Some(size));
                }
                None => return false,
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

    /// Every style the values make, one of each member's at a time.
    pub(super) fn styles(&self, into: &mut BTreeSet<TextStyle>) {
        fn or<T: Clone + Ord>(set: &BTreeSet<T>, default: T) -> BTreeSet<T> {
            if set.is_empty() {
                BTreeSet::from([default])
            } else {
                set.clone()
            }
        }
        let family = or(&self.family, None);
        let pixels = or(&self.pixels, None);
        let points = or(&self.points, None);
        let weight = or(&self.weight, 400);
        let italic = or(&self.italic, false);
        for family in &family {
            for &pixel_size_64 in &pixels {
                // A pixel size wins: the point size beside it draws nothing.
                let points = if pixel_size_64.is_some() {
                    BTreeSet::from([None])
                } else {
                    points.clone()
                };
                for &point_size_64 in &points {
                    for &weight in &weight {
                        for &italic in &italic {
                            into.insert(TextStyle {
                                family: family.clone(),
                                pixel_size_64,
                                point_size_64,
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

/// A positive size in 64ths, the steps a bake measures in.
fn sixty_fourths(n: f64) -> Option<u32> {
    (n.is_finite() && n > 0.0 && n < 65536.0).then(|| (n * 64.0).round() as u32)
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
        Expression::StringLiteral(text) => out.push(Value::Text(text.value.to_string())),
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
        assert!(written.add(Member::Pixels, &[Value::Number(15.0), Value::Number(20.5)]));
        assert!(written.add(Member::Weight, &[Value::Key("DemiBold".into(), None)]));
        assert!(!written.add(Member::Weight, &[Value::Key("Heavyish".into(), None)]));
        let mut styles = BTreeSet::new();
        written.styles(&mut styles);
        let sizes: Vec<_> = styles.iter().map(|s| (s.pixel_size_64, s.weight)).collect();
        assert_eq!(sizes, [(Some(960), 600), (Some(1312), 600)]);
    }
}
