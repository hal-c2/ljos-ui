//! What the names of a pattern take from the value it takes apart.
//!
//! `const { a, "b": c, [key]: d, ...rest } = value` reads `value.a`,
//! `value["b"]` and `value[key]`, so each name has the type that read has, and
//! one the value has no member for is said at the name, as TypeScript says it.

use ljos_front::TypeOracle;
use ljos_syntax::{
    JsText as _, Span,
    js::{
        ArrayExpressionElement, AssignmentPattern, BindingPattern, Expression, ObjectExpression,
        ObjectPropertyKind, PropertyKey,
    },
};

use super::ty::{Field, Indexed, Kind, Ty, is_number_name, number_key};
use super::{Binding, Checker};
use crate::Code;
use crate::members::{Member, members};

/// Where the value a pattern takes apart comes from.
#[derive(Clone, Default)]
pub(super) struct Source<'e, 'a> {
    /// The literals written in place that the value may be. A member one of
    /// them leaves out is `undefined`, not one the value cannot have, so
    /// `const { a = 1 } = options ?? {}` is right.
    written: Vec<&'e Expression<'a>>,
    /// Whether the pattern has its type written, which its defaults go into
    /// and do not add to.
    annotated: bool,
}

impl<'e, 'a> Source<'e, 'a> {
    /// The value `e`.
    pub(super) fn of(e: &'e Expression<'a>) -> Self {
        let mut source = Source::default();
        source.add(e);
        source
    }

    /// A value of the type written on the pattern.
    pub(super) fn annotated() -> Self {
        Source {
            written: Vec::new(),
            annotated: true,
        }
    }

    pub(super) fn is_annotated(&self) -> bool {
        self.annotated
    }

    /// Adds the literals `e` may give.
    fn add(&mut self, e: &'e Expression<'a>) {
        match e.without_parentheses() {
            e @ (Expression::ObjectExpression(_) | Expression::ArrayExpression(_)) => {
                self.written.push(e);
            }
            Expression::ConditionalExpression(c) => {
                self.add(&c.consequent);
                self.add(&c.alternate);
            }
            Expression::LogicalExpression(l) => {
                self.add(&l.left);
                self.add(&l.right);
            }
            _ => {}
        }
    }

    /// This, or the default `e` where there is none.
    pub(super) fn or(mut self, e: &'e Expression<'a>) -> Self {
        self.add(e);
        self
    }

    /// The parts of the value `take` reads of each literal.
    fn parts(
        &self,
        take: impl Fn(&'e Expression<'a>, &mut Vec<&'e Expression<'a>>),
    ) -> Source<'e, 'a> {
        let mut read = Vec::new();
        for &literal in &self.written {
            take(literal, &mut read);
        }
        let mut parts = Source {
            written: Vec::new(),
            annotated: self.annotated,
        };
        for e in read {
            parts.add(e);
        }
        parts
    }

    /// What a rest takes of the value, which no literal gives as it is.
    pub(super) fn rest(&self) -> Source<'e, 'a> {
        Source {
            written: Vec::new(),
            annotated: self.annotated,
        }
    }

    /// The member `name` of the value.
    pub(super) fn member(&self, name: Option<&str>) -> Source<'e, 'a> {
        self.parts(|literal, read| {
            if let (Expression::ObjectExpression(object), Some(name)) = (literal, name) {
                read.extend(
                    object
                        .properties
                        .iter()
                        .filter_map(|property| match property {
                            ObjectPropertyKind::ObjectProperty(property)
                                if written_name(&property.key).as_deref() == Some(name) =>
                            {
                                Some(&property.value)
                            }
                            _ => None,
                        }),
                );
            }
        })
    }

    /// The element of the value at `at`, any of them for none.
    pub(super) fn element(&self, at: Option<usize>) -> Source<'e, 'a> {
        self.parts(|literal, read| {
            let Expression::ArrayExpression(array) = literal else {
                return;
            };
            let elements = array.elements.iter().enumerate();
            read.extend(
                elements
                    .filter(|(index, _)| at.is_none_or(|at| at == *index))
                    .filter_map(|(_, element)| ArrayExpressionElement::as_expression(element)),
            );
        })
    }

    /// Whether an object type of the members `fields` is that of a literal
    /// written in place, which leaves `name` out: one that spreads another
    /// value too where the pattern `defaults` the name, as TypeScript has it.
    fn leaves_out(&self, fields: &[Field], name: &str, defaults: bool) -> bool {
        self.written.iter().any(|literal| match literal {
            Expression::ObjectExpression(object) => match written_names(object) {
                Some(names) => {
                    fields
                        .iter()
                        .all(|field| names.iter().any(|name| field.named(name)))
                        && names
                            .iter()
                            .all(|name| fields.iter().any(|field| field.named(name)))
                }
                None => defaults,
            },
            _ => false,
        }) && !fields.iter().any(|field| field.named(name))
    }
}

/// The name `key` writes, None for one worked out where it runs.
fn written_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(id) => Some(id.name.to_string()),
        PropertyKey::StaticStringLiteral(s) | PropertyKey::StringLiteral(s) => {
            Some(s.value.exact().into_owned())
        }
        PropertyKey::StaticNumericLiteral(n) | PropertyKey::NumericLiteral(n) => {
            Some(number_key(n.value))
        }
        _ => None,
    }
}

/// The names of the members `object` writes, None where it has others.
fn written_names(object: &ObjectExpression<'_>) -> Option<Vec<String>> {
    object
        .properties
        .iter()
        .map(|property| written_name(Member::of(property)?.key))
        .collect()
}

/// Adds where each array starts that is written in `e` in place and that
/// `pattern` takes apart by an array's pattern. The right of a `??` or a
/// `||` is none: TypeScript reads it as what the left gives.
fn find_apart(pattern: &BindingPattern<'_>, e: &Expression<'_>, found: &mut Vec<u32>) {
    match (pattern, e.without_parentheses()) {
        (BindingPattern::BindingIdentifier(_), _) => {}
        (BindingPattern::AssignmentPattern(assignment), e) => {
            find_apart(&assignment.left, e, found);
        }
        (_, Expression::ConditionalExpression(c)) => {
            find_apart(pattern, &c.consequent, found);
            find_apart(pattern, &c.alternate, found);
        }
        (BindingPattern::ArrayPattern(taken), Expression::ArrayExpression(array)) => {
            found.push(array.span.start);
            // A spread leaves the places past it unknown.
            let places = array
                .elements
                .iter()
                .take_while(|e| !matches!(e, ArrayExpressionElement::SpreadElement(_)));
            for (place, part) in places.zip(&taken.elements) {
                if let (Some(e), Some(part)) = (place.as_expression(), part.as_binding_pattern()) {
                    find_apart(part, e, found);
                }
            }
        }
        (BindingPattern::ObjectPattern(taken), Expression::ObjectExpression(object)) => {
            for part in &taken.properties {
                let Some(name) = written_name(&part.key) else {
                    continue;
                };
                for member in members(object) {
                    if let Some(value) = member.given.value()
                        && written_name(member.key).as_deref() == Some(name.as_str())
                    {
                        find_apart(&part.value, value, found);
                    }
                }
            }
        }
        _ => {}
    }
}

/// The key of a pattern's name, as the value is read by it.
pub(super) enum Taken {
    /// `a`, `"a"` or `["a"]`, or `[key]` of a constant.
    Name(String),
    /// Any other, of this type.
    Key(Ty),
}

impl Taken {
    pub(super) fn name(&self) -> Option<&str> {
        match self {
            Taken::Name(name) => Some(name),
            Taken::Key(_) => None,
        }
    }
}

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    /// The key `key` of a pattern, whose expression is read here.
    pub(super) fn taken(&mut self, key: &PropertyKey<'a>) -> Taken {
        if let Some(name) = written_name(key) {
            return Taken::Name(name);
        }
        let ty = match key.as_expression() {
            Some(e) => self.expr(e, None),
            None => Ty::ERROR,
        };
        if let Kind::Num(bits) = self.arena.kind(self.arena.base(ty)) {
            return Taken::Name(number_key(f64::from_bits(*bits)));
        }
        let keys = self.key_names(ty);
        match (keys.names.as_slice(), keys.only) {
            ([name], true) => Taken::Name(name.to_string()),
            _ => Taken::Key(ty),
        }
    }

    /// What a pattern takes of a value of type `ty` by the key `taken`,
    /// written at `at`: what `value.name` or `value[key]` reads, with what is
    /// wrong said at the key. `defaults` says whether the pattern has a
    /// default for it.
    pub(super) fn part_of(
        &mut self,
        ty: Ty,
        taken: &Taken,
        at: Span,
        defaults: bool,
        source: &Source<'_, 'a>,
    ) -> Ty {
        // Taken apart, a file with no declarations is as untyped as read by
        // `.`.
        let text = match taken {
            Taken::Name(name) => name.clone(),
            Taken::Key(_) => format!("[{}]", self.text(at)),
        };
        if self.script_member(ty, &text, at) || ty == Ty::ERROR {
            return Ty::ERROR;
        }
        // tsc lets each name of a `never` by, which no value is taken apart
        // as. The names the API leaves out are none of any type's.
        let never = self.arena.is_never(ty);
        let ty = if never { Ty::NEVER } else { ty };
        let refused = match taken {
            Taken::Name(name) => self.refuse_member(ty, name, at),
            Taken::Key(key) => self.refuse_key(ty, *key, at),
        };
        if refused {
            return Ty::ERROR;
        }
        if never {
            return Ty::NEVER;
        }
        if let Some(fix) = self.takes_nothing_of(ty) {
            return self.untyped(&text, &fix, at);
        }
        let name = match taken {
            Taken::Name(name) => name,
            Taken::Key(key) => return self.index_at(ty, *key, at),
        };
        let mut left = Vec::new();
        let mut held = Vec::new();
        for part in self.arena.members(ty) {
            let lacks = self
                .arena
                .kind(part)
                .shape()
                .is_some_and(|(fields, ..)| source.leaves_out(fields, name, defaults));
            match lacks {
                true => left.push(part),
                false => held.push(part),
            }
        }
        if defaults && held.is_empty() {
            return Ty::UNDEFINED;
        }
        // What each literal leaves out, with no default, no value has.
        let leaves = !left.is_empty() && !held.is_empty();
        let ty = match leaves {
            true => self.arena.union(held),
            false => ty,
        };
        let part = match is_number_name(name) {
            true => {
                let key = self.arena.str(name);
                self.index_at(ty, key, at)
            }
            false => self.member_named(ty, name, at, None),
        };
        match leaves && part != Ty::ERROR {
            true => self.arena.or(part, Ty::UNDEFINED),
            false => part,
        }
    }

    /// Why nothing is taken of a value of type `ty`: it may be `undefined` or
    /// `null`, or is unknown.
    fn takes_nothing_of(&self, ty: Ty) -> Option<String> {
        let parts = self.arena.members(ty);
        let lacks = if parts.contains(&Ty::NULL) {
            "null"
        } else if self.arena.has_undefined(ty) {
            "undefined"
        } else if parts.contains(&Ty::UNKNOWN) {
            return Some(
                "the value taken apart is unknown: decode it with a type guard first".into(),
            );
        } else {
            return None;
        };
        Some(format!(
            "the value taken apart may be {lacks}: compare it with `{lacks}` first"
        ))
    }

    /// Says that `{}`, a pattern of no names at `at`, takes apart a value of
    /// type `ty` that may be `undefined` or `null`, which throws all the same
    /// (tsc's TS2532).
    pub(super) fn takes_no_name(&mut self, ty: Ty, at: Span) {
        if let Some(fix) = self.takes_nothing_of(ty) {
            self.report(Code::TsAssignType, fix, at);
        }
    }

    /// What `...rest`, whose name is at `at`, holds of a value of type `ty`: the members no
    /// name of the pattern took, which may be written.
    ///
    /// DECISION: only the members of object types are listed. The rest of what
    /// a type parameter stands for (tsc's `Omit<T, "a">`), of a value of the
    /// library's and of an object is let by, and so is one after a key that is
    /// known only where it runs.
    pub(super) fn rest_of(&mut self, ty: Ty, names: &[Taken], at: Span) -> Ty {
        let text = self.text(at).to_owned();
        if self.script_member(ty, &text, at) || ty == Ty::ERROR {
            return Ty::ERROR;
        }
        if self.arena.is_never(ty) {
            let fix = "only an object has a rest, and this is never";
            return self.untyped(&text, fix, at);
        }
        let mut parts = self.arena.members(ty);
        parts.retain(|part| !matches!(*part, Ty::UNDEFINED | Ty::VOID | Ty::NULL));
        let mut rests = Vec::with_capacity(parts.len());
        for part in parts {
            match self.arena.kind(part) {
                Kind::String
                | Kind::Str(_)
                | Kind::Template(_)
                | Kind::Number
                | Kind::Num(_)
                | Kind::Boolean
                | Kind::Bool(_)
                | Kind::Symbol
                | Kind::Unknown => {
                    let word = self.word(part);
                    let fix = format!("only an object has a rest, and this is {word}");
                    return self.untyped(&text, &fix, at);
                }
                _ => {}
            }
            let Some(members) = self.arena.indexed(part) else {
                return Ty::ERROR;
            };
            let mut fields = Vec::with_capacity(members.fields.len());
            for field in &members.fields {
                let mut took = false;
                for name in names {
                    let Taken::Name(name) = name else {
                        return Ty::ERROR;
                    };
                    took |= field.named(name);
                }
                if !took {
                    let mut field = field.clone();
                    field.readonly = false;
                    fields.push(field);
                }
            }
            rests.push(self.arena.object(Indexed {
                fields: fields.into_boxed_slice(),
                ..members
            }));
        }
        self.arena.union(rests)
    }

    /// What `read` gives of `e`, the value `pattern` takes apart: each array
    /// written in it where the pattern has an array's is read as a tuple, as
    /// TypeScript reads it, so that `const [x, s] = [1, "a"]` has a number
    /// and a string.
    pub(super) fn taken_apart<T>(
        &mut self,
        pattern: &BindingPattern<'a>,
        e: &Expression<'a>,
        read: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let before = self.apart.len();
        find_apart(pattern, e, &mut self.apart);
        let value = read(self);
        self.apart.truncate(before);
        value
    }

    /// The type of the name `assignment` binds, of a part of type `ty` or
    /// its default.
    pub(super) fn part_or_default(
        &mut self,
        assignment: &AssignmentPattern<'a>,
        ty: Ty,
        binding: Binding,
    ) -> Ty {
        let inner = self.arena.without_undefined(ty);
        let wanted = (inner != Ty::NEVER).then_some(inner);
        let fallback = self.taken_apart(&assignment.left, &assignment.right, |this| {
            this.default_value(&assignment.right, ty, wanted)
        });
        if ty == Ty::ERROR {
            return self.arena.widen(fallback);
        }
        if fallback == Ty::ERROR {
            return inner;
        }
        if inner != Ty::NEVER && self.fits(inner, fallback) {
            return inner;
        }
        let fallback = match binding {
            Binding::Const => fallback,
            _ => {
                let mut written = Vec::new();
                self.fresh(&assignment.right, &mut written);
                self.arena.widen_parts(fallback, &written)
            }
        };
        self.arena.or(inner, fallback)
    }
}
