//! What several values are where one of them is given: `a ?? b`, `a || b`,
//! `on ? a : b`, an array's elements, a function's returns and yields.
//!
//! It is the union of what each is, but for an object or array literal
//! written there that another of them takes in. TypeScript drops that one
//! from the union, as a value nothing else holds is as good as the wider
//! type: `said ?? {}` is `said`'s type, index signature and all, and
//! `part ?? { a: 1 }` has `part`'s `b`. A variable's value, or a literal
//! with a member the other type does not name, keeps its own type.

use ljos_front::TypeOracle;
use ljos_syntax::{
    GetSpan, Span,
    js::{ArrayExpressionElement, AssignmentOperator, Expression, LogicalOperator},
};

use super::expr::{is_const, written_in_place};
use super::ty::{Field, Kind, Ty};
use super::{Checker, Keep};
use crate::members::members;

/// What to write where an `[]` has no type.
pub(super) const EMPTY: &str = "write the array's type where it goes (`const xs: number[] = []`)";

/// An object or array literal written in place, by what it was read as.
#[derive(Clone)]
pub(super) struct Literal {
    /// Its type: a union where a spread makes it one of several.
    ty: Ty,
    /// Whether `as const` makes what it holds readonly.
    constant: bool,
    holds: Holds,
}

/// The literals written in a literal.
#[derive(Clone)]
enum Holds {
    /// By the key of the member each is written for, a symbol's where the
    /// flag is.
    Members(Vec<(String, bool, Vec<Literal>)>),
    Elements(Vec<Literal>),
}

/// Whether `e` is `[]`, written in place.
pub(super) fn is_empty_array(e: &Expression<'_>) -> bool {
    matches!(e.without_parentheses(), Expression::ArrayExpression(array) if array.elements.is_empty())
}

/// Whether `e` is a literal with an `[]` within it, or a choice of only such
/// and `[]`: a value beside it may say what the `[]` is an array of.
pub(super) fn is_open(e: &Expression<'_>) -> bool {
    let within = |e: &Expression<'_>| written_in_place(e) == Some(true) || is_open(e);
    match e.without_parentheses() {
        Expression::ConditionalExpression(e) => within(&e.consequent) && within(&e.alternate),
        Expression::ObjectExpression(object) => members(object).any(|member| {
            // A method, a getter or a setter gives a function.
            member.given.value().is_some_and(within)
        }),
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .filter_map(|element| element.as_expression())
            .any(within),
        _ => false,
    }
}

/// Whether `e` may be a literal or function written in place, which what is
/// wanted of it types.
pub(super) fn is_typed_by_place(e: &Expression<'_>) -> bool {
    match e.without_parentheses() {
        Expression::ObjectExpression(_)
        | Expression::ArrayExpression(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_) => true,
        Expression::ConditionalExpression(e) => {
            is_typed_by_place(&e.consequent) || is_typed_by_place(&e.alternate)
        }
        Expression::LogicalExpression(e) => {
            is_typed_by_place(&e.left) || is_typed_by_place(&e.right)
        }
        _ => false,
    }
}

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    /// Keeps what the literal `e` was read as, for `literals`.
    pub(super) fn note_literal(&mut self, e: &Expression<'a>, ty: Ty) {
        let literal = match e {
            Expression::TSAsExpression(e) if is_const(&e.type_annotation) => {
                e.expression.without_parentheses()
            }
            _ => e,
        };
        if let Expression::ObjectExpression(_) | Expression::ArrayExpression(_) = literal {
            let start = literal.span().start;
            self.literal_types.insert((self.module, start), ty);
        }
    }

    /// The object and array literals that `e`, just read, may be, into
    /// `found`.
    pub(super) fn literals(&self, e: &Expression<'a>, found: &mut Vec<Literal>) {
        self.literals_in(e, false, found);
    }

    fn literals_in(&self, e: &Expression<'a>, constant: bool, found: &mut Vec<Literal>) {
        let holds = match e.without_parentheses() {
            Expression::TSSatisfiesExpression(e) => {
                return self.literals_in(&e.expression, constant, found);
            }
            Expression::TSAsExpression(e) if is_const(&e.type_annotation) => {
                return self.literals_in(&e.expression, true, found);
            }
            Expression::ConditionalExpression(e) => {
                self.literals_in(&e.consequent, constant, found);
                return self.literals_in(&e.alternate, constant, found);
            }
            Expression::LogicalExpression(e) => {
                // An object is never the falsy value `&&` gives of its left.
                if e.operator != LogicalOperator::And {
                    self.literals_in(&e.left, constant, found);
                }
                return self.literals_in(&e.right, constant, found);
            }
            // What is written is what the assignment gives.
            Expression::AssignmentExpression(e) => {
                if matches!(
                    e.operator,
                    AssignmentOperator::Assign
                        | AssignmentOperator::LogicalOr
                        | AssignmentOperator::LogicalNullish
                ) {
                    self.literals_in(&e.right, constant, found);
                }
                return;
            }
            Expression::SequenceExpression(e) => {
                if let Some(last) = e.expressions.last() {
                    self.literals_in(last, constant, found);
                }
                return;
            }
            Expression::ObjectExpression(object) => {
                let mut found = Vec::new();
                for member in members(object) {
                    // A method, a getter or a setter gives no literal.
                    if let Some(value) = member.given.value()
                        && let Some((name, symbol)) = self.literal_key(&member)
                    {
                        let mut within = Vec::new();
                        self.literals_in(value, constant, &mut within);
                        if !within.is_empty() {
                            found.push((name, symbol, within));
                        }
                    }
                }
                Holds::Members(found)
            }
            Expression::ArrayExpression(array) => {
                let mut within = Vec::new();
                for element in &array.elements {
                    match element {
                        ArrayExpressionElement::SpreadElement(_)
                        | ArrayExpressionElement::Elision(_) => {}
                        _ => self.literals_in(element.to_expression(), constant, &mut within),
                    }
                }
                Holds::Elements(within)
            }
            _ => return,
        };
        let start = e.without_parentheses().span().start;
        if let Some(&ty) = self.literal_types.get(&(self.module, start)) {
            found.push(Literal {
                ty,
                constant,
                holds,
            });
        }
    }

    /// The type of a value that is one of `types`, of which `literals` are
    /// written in place.
    pub(super) fn joined(&mut self, types: Vec<Ty>, literals: &[Literal]) -> Ty {
        let all = self.arena.union(types);
        if literals.is_empty() {
            return all;
        }
        let mut left = self.arena.members(all);
        let count = left.len();
        for literal in literals {
            for ty in self.arena.members(literal.ty) {
                let Some(at) = left.iter().position(|&part| part == ty) else {
                    continue;
                };
                let others: Vec<Ty> = left.iter().copied().filter(|&part| part != ty).collect();
                if others
                    .iter()
                    .any(|&of| self.takes_in_literal(of, ty, literal))
                {
                    left.remove(at);
                }
            }
        }
        if left.len() == count {
            return all;
        }
        self.arena.union(left)
    }

    /// `e`, one of several values that are joined, `beside` others where
    /// one of them is no `[]`: there nothing has to say what an `[]` is an
    /// array of, tsc's `never[]`, which another array takes in.
    pub(super) fn one_of(
        &mut self,
        e: &Expression<'a>,
        want: Option<Ty>,
        keep: Keep,
        beside: bool,
    ) -> Ty {
        if beside && want.is_none() && is_empty_array(e) {
            self.own_literal = Keep::Hint;
            return self.expr(e, Some(Ty::NEVER));
        }
        self.own_literal = keep;
        self.expr(e, want)
    }

    /// `e`, one of several values that are joined and `is_open`, `beside`
    /// others of the type `other`, never where there are none: what stands
    /// there in place of its `[]` says what that is an array of, and holds
    /// it to nothing, as TypeScript takes its `never[]` in.
    pub(super) fn beside(&mut self, e: &Expression<'a>, other: Ty, keep: Keep) -> Ty {
        let want = (other != Ty::NEVER).then_some(other);
        self.own_literal = match want {
            Some(_) => Keep::Hint,
            None => keep,
        };
        self.expr(e, want)
    }

    /// Whether `e`, what the function `at` of those being read returns, or
    /// yields where `yields`, is an `[]` nothing says the type of, which
    /// the end of its body then looks at (`given`).
    pub(super) fn empty_given(
        &mut self,
        e: &Expression<'a>,
        at: Option<usize>,
        yields: bool,
    ) -> bool {
        let Some(at) = at else {
            return false;
        };
        let Some(empties) = &mut self.fns[at].empties else {
            return false;
        };
        if !is_empty_array(e) {
            return false;
        }
        let empty = (e.without_parentheses().span(), yields);
        // A loop's body is read more than once.
        if !empties.contains(&empty) {
            empties.push(empty);
        }
        true
    }

    /// What the function being read returns, or yields where `yields`, at
    /// the end of its body: one of `types`. Where each of them is an `[]`,
    /// nothing says of what.
    pub(super) fn given(&mut self, types: Vec<Ty>, yields: bool) -> Ty {
        let Some(ctx) = self.fns.last() else {
            return self.arena.union(types);
        };
        let literals = ctx.literals.clone();
        let empties: Vec<Span> = ctx
            .empties
            .iter()
            .flatten()
            .filter(|empty| empty.1 == yields)
            .map(|empty| empty.0)
            .collect();
        let all = self.joined(types, &literals);
        if empties.is_empty()
            || self.arena.without_undefined(all) != self.arena.array(Ty::NEVER, false)
        {
            return all;
        }
        for span in empties {
            self.untyped("[]", EMPTY, span);
        }
        Ty::ERROR
    }

    /// Whether `of`, no union, takes in `literal`, read as `ty`: it goes
    /// there, has no member `of` does not know, and holds nothing that is
    /// less than what `of` says of it (`goes_in`).
    fn takes_in_literal(&mut self, of: Ty, ty: Ty, literal: &Literal) -> bool {
        if self.says_less(of, ty) || !self.takes_as(of, ty, false) {
            return false;
        }
        match &literal.holds {
            Holds::Members(members) => {
                let Some(object) = self.arena.object_part(of) else {
                    return false;
                };
                let Some((fields, ..)) = self.arena.kind(ty).shape() else {
                    return false;
                };
                let fields: Vec<Field> = fields.to_vec();
                fields.iter().all(|field| {
                    let Some((wanted, readonly)) = self.taken_member(object, field) else {
                        return false;
                    };
                    let within = members
                        .iter()
                        .rev()
                        .find(|(name, symbol, _)| *symbol == field.symbol && **name == *field.name)
                        .map(|(_, _, within)| within.as_slice())
                        .unwrap_or_default();
                    (readonly || !literal.constant) && self.goes_in(field.ty, wanted, within)
                })
            }
            Holds::Elements(within) => {
                let given: Vec<Ty> = match self.arena.kind(ty) {
                    Kind::Array { elem, .. } => vec![*elem],
                    Kind::Tuple(tuple) => tuple.elems.iter().map(|elem| elem.ty).collect(),
                    _ => return false,
                };
                let count = given.len();
                let (wanted, readonly): (Vec<Option<Ty>>, bool) = match self.arena.kind(of) {
                    Kind::Array { elem, readonly } => (vec![Some(*elem); count], *readonly),
                    Kind::Tuple(tuple) => (
                        (0..count)
                            .map(|at| tuple.place_of(at, count).map(|elem| elem.ty))
                            .collect(),
                        tuple.readonly,
                    ),
                    _ => return false,
                };
                (readonly || !literal.constant)
                    && given.into_iter().zip(wanted).all(|(given, wanted)| {
                        wanted.is_some_and(|wanted| self.goes_in(given, wanted, within))
                    })
            }
        }
    }

    /// Whether `of` is `{}`, or an array of it, where `ty` says more. Every
    /// value is a `{}`, but `{ p: {} }` beside a `{ p: part }` is the one
    /// that is taken in, not the one that takes in.
    fn says_less(&self, of: Ty, ty: Ty) -> bool {
        if let (Kind::Array { elem: of, .. }, Kind::Array { elem: ty, .. }) =
            (self.arena.kind(of), self.arena.kind(ty))
        {
            let of = self.arena.members(*of);
            return of.iter().any(|&of| self.is_bare(of))
                && (self.arena.members(*ty).into_iter())
                    .any(|part| !of.contains(&part) && !self.is_bare(part));
        }
        self.is_bare(of) && !self.is_bare(ty)
    }

    /// Whether `ty` is `{}`, which says nothing of a value.
    fn is_bare(&self, ty: Ty) -> bool {
        matches!(self.arena.kind(ty), Kind::Record(fields) if fields.is_empty())
    }

    /// What the object type `object` has as the member `field` names, and
    /// whether that is readonly: a member of its own, else what its index
    /// signatures give the key.
    fn taken_member(&mut self, object: Ty, field: &Field) -> Option<(Ty, bool)> {
        if let Some(own) = self.arena.same_field(object, field) {
            return Some((own.ty, own.readonly));
        }
        if field.symbol {
            let index = self.arena.kind(object).keyed()?.symbol?;
            return Some((index.value, index.readonly));
        }
        let index = self.index_read(object, &field.name)?;
        Some((index.value, index.readonly))
    }

    /// Whether each value of `ty` that a literal holds is one of `wanted`:
    /// a literal written there (`within`) by what takes it in, any other by
    /// what its type says of it, so that a `{ a: number }` held where `{ a?:
    /// number; b?: string }` is wanted is less than that.
    fn goes_in(&mut self, ty: Ty, wanted: Ty, within: &[Literal]) -> bool {
        if ty == wanted || ty == Ty::NEVER {
            return true;
        }
        let wanted = self.arena.members(wanted);
        self.arena.members(ty).into_iter().all(|part| {
            let mut written = within
                .iter()
                .filter(|literal| literal.ty == part)
                .peekable();
            if written.peek().is_none() {
                return wanted
                    .iter()
                    .any(|&of| !self.says_less(of, part) && self.is_within(part, of, false));
            }
            written.any(|literal| {
                wanted
                    .iter()
                    .any(|&of| part == of || self.takes_in_literal(of, part, literal))
            })
        })
    }
}
