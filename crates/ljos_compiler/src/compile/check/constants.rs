//! The strings and numbers TypeScript works out where it checks: what an
//! untyped `const` given one is worth, and what is made of such with
//! operators and templates. A key written as a template names a member only
//! by them (`` { a: 1, [`${key}`]: 2 } ``), whatever its holes' types are.

use ljos_front::{TypeOracle, names::Target, project::Source};
use ljos_syntax::JsText as _;
use ljos_syntax::js::{BinaryOperator, Expression, UnaryOperator};

use super::Checker;
use super::ty::number_key;

/// The longest text worked out: each `const` may double the one before it.
const LONGEST: usize = 4096;

/// The string or number an expression always is.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Value {
    Text(String),
    Number(f64),
}

impl Value {
    /// The value as JavaScript writes it in a string.
    pub(super) fn text(&self) -> String {
        match self {
            Value::Text(text) => text.clone(),
            Value::Number(value) => number_key(*value),
        }
    }
}

/// What a `const` is worth.
#[derive(Clone, Debug)]
pub(super) struct Constant {
    pub(super) value: Value,
    /// Whether that is its type too: it is given a literal or a template,
    /// and not, say, a sum, which is a `string`.
    pub(super) literal: bool,
}

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    /// Keeps what the `const` of the local `id` is worth, given `init`.
    pub(super) fn keep_constant(&mut self, id: u32, constant: Option<Constant>) {
        if let Some(constant) = constant {
            self.constants.insert(id, constant);
        }
    }

    /// What an untyped `const` given `init` is worth.
    pub(super) fn constant_of(&self, init: &Expression<'a>) -> Option<Constant> {
        let value = self.constant(init)?;
        let literal = match init.without_parentheses() {
            Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::TemplateLiteral(_) => true,
            named => self
                .constant_name(named)
                .is_some_and(|constant| constant.literal),
        };
        Some(Constant { value, literal })
    }

    /// What the `const` that `e` names is worth: one of the script, one it
    /// imports by name, or one of a module it imports as a namespace.
    pub(super) fn constant_name(&self, e: &Expression<'a>) -> Option<Constant> {
        match e.without_parentheses() {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if let Some(local) = self.local(name) {
                    return self.constants.get(&local.id).cloned();
                }
                match self.imported(name, id.span.start)? {
                    Target::Imported { specifier, name } => {
                        self.exported_constant(self.script_read(&specifier)?, &name)
                    }
                    _ => None,
                }
            }
            Expression::StaticMemberExpression(member) => {
                let Expression::Identifier(id) = member.object.without_parentheses() else {
                    return None;
                };
                let name = id.name.as_str();
                let module = match self.local(name) {
                    Some(local) => self.module_of(local.ty)?,
                    None => match self.imported(name, id.span.start)? {
                        Target::Namespace(Source::Path(path)) => self.script_read(&path)?,
                        _ => return None,
                    },
                };
                self.exported_constant(module, member.property.name.as_str())
            }
            _ => None,
        }
    }

    /// What `name` is in the file whose script is walked. A module's script
    /// sees none of a file's names.
    fn imported(&self, name: &str, at: u32) -> Option<Target<O::Type>> {
        if self.module.is_some() {
            return None;
        }
        self.c.lookup(name, at)?.target
    }

    /// The string or number `e` is worth, as TypeScript works it out.
    pub(super) fn constant(&self, e: &Expression<'a>) -> Option<Value> {
        let value = match e {
            Expression::StringLiteral(s) if s.value.len() <= LONGEST => {
                Value::Text(s.value.exact().into_owned())
            }
            Expression::NumericLiteral(n) => Value::Number(n.value),
            Expression::ParenthesizedExpression(inner) => return self.constant(&inner.expression),
            Expression::StaticMemberExpression(_) => self.constant_name(e)?.value,
            Expression::Identifier(id) => match self.constant_name(e) {
                Some(constant) => constant.value,
                None if self.local(id.name.as_str()).is_some() => return None,
                None => match id.name.as_str() {
                    "NaN" => Value::Number(f64::NAN),
                    "Infinity" => Value::Number(f64::INFINITY),
                    _ => return None,
                },
            },
            Expression::TemplateLiteral(template) => {
                let mut text = String::new();
                for (at, quasi) in template.quasis.iter().enumerate() {
                    text.push_str(&quasi.value.cooked?.exact());
                    if let Some(hole) = template.expressions.get(at) {
                        text.push_str(&self.constant(hole)?.text());
                    }
                    if text.len() > LONGEST {
                        return None;
                    }
                }
                Value::Text(text)
            }
            Expression::UnaryExpression(unary) => {
                let Value::Number(value) = self.constant(&unary.argument)? else {
                    return None;
                };
                Value::Number(match unary.operator {
                    UnaryOperator::UnaryPlus => value,
                    UnaryOperator::UnaryNegation => -value,
                    UnaryOperator::BitwiseNot => f64::from(!int32(value)),
                    _ => return None,
                })
            }
            Expression::BinaryExpression(binary) => {
                match (self.constant(&binary.left)?, self.constant(&binary.right)?) {
                    (Value::Number(left), Value::Number(right)) => {
                        Value::Number(arithmetic(binary.operator, left, right)?)
                    }
                    (left, right) if binary.operator == BinaryOperator::Addition => {
                        let mut text = left.text();
                        text.push_str(&right.text());
                        if text.len() > LONGEST {
                            return None;
                        }
                        Value::Text(text)
                    }
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some(value)
    }
}

/// `left operator right`, as JavaScript's numbers.
fn arithmetic(operator: BinaryOperator, left: f64, right: f64) -> Option<f64> {
    let shift = int32(right) as u32 & 31;
    Some(match operator {
        BinaryOperator::Addition => left + right,
        BinaryOperator::Subtraction => left - right,
        BinaryOperator::Multiplication => left * right,
        BinaryOperator::Division => left / right,
        BinaryOperator::Remainder => left % right,
        // Unlike C's `pow`, 1 to no number, or to infinity, is no number.
        BinaryOperator::Exponential if right.is_nan() => f64::NAN,
        BinaryOperator::Exponential if left.abs() == 1.0 && right.is_infinite() => f64::NAN,
        BinaryOperator::Exponential => left.powf(right),
        BinaryOperator::BitwiseAnd => f64::from(int32(left) & int32(right)),
        BinaryOperator::BitwiseOR => f64::from(int32(left) | int32(right)),
        BinaryOperator::BitwiseXOR => f64::from(int32(left) ^ int32(right)),
        BinaryOperator::ShiftLeft => f64::from(int32(left) << shift),
        BinaryOperator::ShiftRight => f64::from(int32(left) >> shift),
        BinaryOperator::ShiftRightZeroFill => f64::from(int32(left) as u32 >> shift),
        _ => return None,
    })
}

/// JavaScript's `value | 0`.
fn int32(value: f64) -> i32 {
    match value.is_finite() {
        true => value.trunc().rem_euclid(4_294_967_296.0) as u32 as i32,
        false => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_worked_out_as_javascript_does() {
        let of = |operator, left, right| arithmetic(operator, left, right).map(number_key);
        for (operator, left, right, text) in [
            (BinaryOperator::Addition, 0.1, 0.2, "0.30000000000000004"),
            (BinaryOperator::Remainder, -5.0, 3.0, "-2"),
            (BinaryOperator::Exponential, 1.0, f64::INFINITY, "NaN"),
            (BinaryOperator::Exponential, 2.0, 10.0, "1024"),
            (BinaryOperator::ShiftLeft, 1.0, 33.0, "2"),
            (BinaryOperator::ShiftRightZeroFill, -1.0, 0.0, "4294967295"),
            (BinaryOperator::ShiftRight, -8.0, 1.0, "-4"),
            (BinaryOperator::BitwiseOR, 4_294_967_297.0, 0.0, "1"),
            (BinaryOperator::BitwiseOR, f64::NAN, 0.0, "0"),
            (BinaryOperator::Division, 1.0, 0.0, "Infinity"),
        ] {
            assert_eq!(of(operator, left, right).as_deref(), Some(text));
        }
    }
}
