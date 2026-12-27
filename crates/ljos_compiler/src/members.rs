//! The members of an object literal, whichever way each is written.
//!
//! The tree has one node for `a: b` and another for `a() {}`, `get a() {}`
//! and `set a(v) {}`, whose function is no expression. What asks an object
//! for the names it has, or for what each is given, asks for both, so it
//! asks here: code that matches the first node alone passes a method by
//! without a word.

use ljos_syntax::js::{
    Expression, Function, ObjectExpression, ObjectMethodKind, ObjectPropertyKind, PropertyKey,
};
use ljos_syntax::{GetSpan, Span};

/// One member of an object literal. A spread is not one: it has no name.
#[derive(Clone, Copy)]
pub(crate) struct Member<'b, 'a> {
    pub(crate) key: &'b PropertyKey<'a>,
    /// All of it, `get` or the function's body too.
    pub(crate) span: Span,
    /// It is a name alone, `{ a }`, so its key is its value too.
    pub(crate) shorthand: bool,
    pub(crate) given: Given<'b, 'a>,
}

/// What a member is given.
#[derive(Clone, Copy)]
pub(crate) enum Given<'b, 'a> {
    Value(&'b Expression<'a>),
    Method(&'b Function<'a>),
    Getter(&'b Function<'a>),
    Setter(&'b Function<'a>),
}

impl<'b, 'a> Member<'b, 'a> {
    pub(crate) fn of(property: &'b ObjectPropertyKind<'a>) -> Option<Self> {
        Some(match property {
            ObjectPropertyKind::ObjectProperty(p) => Self {
                key: &p.key,
                span: p.span,
                shorthand: p.shorthand,
                given: Given::Value(&p.value),
            },
            ObjectPropertyKind::MethodProperty(p) => Self {
                key: &p.key,
                span: p.span,
                shorthand: false,
                given: match p.kind {
                    ObjectMethodKind::Method => Given::Method(&p.value),
                    ObjectMethodKind::Get => Given::Getter(&p.value),
                    ObjectMethodKind::Set => Given::Setter(&p.value),
                },
            },
            ObjectPropertyKind::SpreadProperty(_) => return None,
        })
    }

    /// It is a getter or a setter: a function that runs when the member is
    /// read or written, not what the member holds.
    pub(crate) fn is_accessor(&self) -> bool {
        matches!(self.given, Given::Getter(_) | Given::Setter(_))
    }
}

impl<'b, 'a> Given<'b, 'a> {
    /// The expression written after the `:`, or the name alone.
    pub(crate) fn value(self) -> Option<&'b Expression<'a>> {
        match self {
            Self::Value(value) => Some(value),
            _ => None,
        }
    }

    /// The function a method, a getter or a setter is.
    pub(crate) fn function(self) -> Option<&'b Function<'a>> {
        match self {
            Self::Value(_) => None,
            Self::Method(f) | Self::Getter(f) | Self::Setter(f) => Some(f),
        }
    }
}

impl GetSpan for Given<'_, '_> {
    fn span(&self) -> Span {
        match self {
            Self::Value(value) => value.span(),
            Self::Method(f) | Self::Getter(f) | Self::Setter(f) => f.span,
        }
    }
}

/// The members of `object` in the order they are written, spreads left out.
pub(crate) fn members<'b, 'a>(
    object: &'b ObjectExpression<'a>,
) -> impl Iterator<Item = Member<'b, 'a>> {
    object.properties.iter().filter_map(Member::of)
}

#[cfg(test)]
mod tests {
    use ljos_syntax::js::{Expression, Statement};
    use ljos_syntax::{Allocator, GetSpan as _, SourceType, key_name};
    use oxc_parser::Parser;

    use super::{Given, members};

    #[test]
    fn every_way_to_write_a_member_is_one() {
        let source = "({ a, b: 1, \"c\"() { return 2; }, get d() { return 3; }, set d(v) {}, ...e, [f]: 4, async 5() {} })";
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let [Statement::ExpressionStatement(it)] = &parsed.program.body[..] else {
            panic!("one statement");
        };
        let Expression::ObjectExpression(object) = it.expression.without_parentheses() else {
            panic!("an object");
        };
        let found: Vec<(Option<String>, &str, bool, &str)> = members(object)
            .map(|m| {
                let given = match m.given {
                    Given::Value(_) => "value",
                    Given::Method(_) => "method",
                    Given::Getter(_) => "getter",
                    Given::Setter(_) => "setter",
                };
                assert_eq!(m.is_accessor(), given.ends_with("etter"), "{given}");
                assert_eq!(m.given.value().is_some(), given == "value");
                assert_eq!(m.given.function().is_none(), given == "value");
                let span = m.given.span();
                (
                    key_name(m.key).map(std::borrow::Cow::into_owned),
                    given,
                    m.shorthand,
                    &source[span.start as usize..span.end as usize],
                )
            })
            .collect();
        let name = |name: &str| Some(name.to_owned());
        assert_eq!(
            found,
            [
                (name("a"), "value", true, "a"),
                (name("b"), "value", false, "1"),
                (name("c"), "method", false, "() { return 2; }"),
                (name("d"), "getter", false, "() { return 3; }"),
                (name("d"), "setter", false, "(v) {}"),
                (None, "value", false, "4"),
                (name("5"), "method", false, "() {}"),
            ]
        );
    }
}
