//! What an object literal writes twice, as TypeScript says it.
//!
//! TypeScript says it from two sides, and each has rules of its own. Its
//! grammar compares each member with the first of its name (TS1117 for two
//! plain members, TS1118 for two accessors of a kind, TS1119 for an accessor
//! or a method beside a member of another kind), and goes no further into a
//! literal once it refuses an accessor or a method. Its binder declares each
//! member, and says TS2300 at each declaration of a name that one of them
//! does not go with. The names a key's type gives (`[key]`,
//! `[Symbol.dispose]`) are declared after the others, on their own, and then
//! held against them.
//!
//! The rules here were fitted to TypeScript 7.0.2 over every sequence of up
//! to four members and three spellings of a name.
//!
//! What a key's type is may hang on what the members before it assigned
//! (`{ a: (k = "b"), [k]: 1 }`), so each is read where it is written.

use std::collections::{BTreeMap, HashMap};

use ljos_front::TypeOracle;
use ljos_syntax::{
    GetSpan, JsText as _, Span,
    js::{Expression, ObjectExpression, ObjectPropertyKind, PropertyKey, TSType},
};

use super::constants::Constant;
use super::expr::{is_const, signed_literal};
use super::ty::{Kind, number_key};
use super::{Checker, Code, Keep};
use crate::members::{Given, Member};

pub(super) const PLAIN: u8 = 1;
pub(super) const METHOD: u8 = 2;
pub(super) const GETTER: u8 = 4;
pub(super) const SETTER: u8 = 8;
pub(super) const ACCESSOR: u8 = GETTER | SETTER;

const TWICE: &str = "An object literal cannot have multiple properties with the same name.";
const ACCESSOR_TWICE: &str =
    "An object literal cannot have multiple get/set accessors with the same name.";
const BESIDE_ACCESSOR: &str =
    "An object literal cannot have property and accessor with the same name.";

/// When TypeScript's binder declares a key.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Declared {
    /// With the literal: a name, a string, a number.
    Early,
    /// Once types are known: a symbol, or a name of a literal type.
    Late,
    /// Never: only the grammar reads what it stands for (`[("a")]`).
    Never,
}

/// The members of one name whose keys are declared at the same time: what
/// they are, and the places among the literal's properties of those
/// declared and of those refused, each in the order written.
#[derive(Default)]
pub(super) struct Group {
    forms: u8,
    declared: Vec<usize>,
    refused: Vec<usize>,
}

impl Group {
    /// Declares the member at `at`, or refuses it.
    pub(super) fn declare(&mut self, at: usize, form: u8, late: bool) {
        if self.forms & excluded(form, late) == 0 {
            self.forms |= form;
            self.declared.push(at);
            return;
        }
        self.refused.push(at);
        // An accessor refused once leaves room for neither.
        let accessors = self.forms & ACCESSOR;
        if accessors != 0 && accessors != form & ACCESSOR {
            self.forms |= ACCESSOR;
        }
    }
}

/// The members of one name so far.
#[derive(Default)]
pub(super) struct Name {
    /// What the first of them is; 0 before it.
    first: u8,
    forms: u8,
    early: Group,
    late: Group,
}

impl Name {
    /// The members whose keys are declared when this one is.
    pub(super) fn group(&mut self, late: bool) -> &mut Group {
        match late {
            true => &mut self.late,
            false => &mut self.early,
        }
    }

    /// The members declared first, those a constant's key names only where
    /// no other does, and, where both are, those declared after them.
    pub(super) fn declared(&self) -> (Vec<usize>, Option<Vec<usize>>) {
        let (early, late) = (&self.early.declared, &self.late.declared);
        match (early.is_empty(), late.is_empty()) {
            (true, _) => (late.clone(), None),
            (false, true) => (early.clone(), None),
            (false, false) => (early.clone(), Some(late.clone())),
        }
    }

    /// Whether what is declared late goes with what is declared before it.
    pub(super) fn goes_together(&self) -> bool {
        let refused = [PLAIN, METHOD, GETTER, SETTER]
            .into_iter()
            .filter(|form| self.late.forms & form != 0)
            .fold(0, |refused, form| refused | excluded(form, true));
        self.early.forms & refused == 0
    }

    /// The members TypeScript says are duplicates, each with the one whose
    /// key it names there. Of two of one place the first counts.
    pub(super) fn refused(&self) -> Vec<(usize, usize)> {
        let Name { early, late, .. } = self;
        let mut said = Vec::new();
        // Each declared before one refused is said beside it.
        if let Some(&last) = early.refused.last() {
            let before = early.declared.iter().filter(|&&at| at < last);
            said.extend(before.chain(&early.refused).map(|&at| (at, at)));
        }
        // A late one refused names all those before it by its own key, and
        // those declared early are all before it.
        if let Some(&first) = late.refused.first() {
            said.extend(early.declared.iter().map(|&at| (at, first)));
            let mut refused = late.refused.iter().copied().peekable();
            for &at in &late.declared {
                while refused.next_if(|&refused| refused < at).is_some() {}
                let Some(&next) = refused.peek() else { break };
                said.push((at, next));
            }
            said.extend(late.refused.iter().map(|&at| (at, at)));
        }
        if !self.goes_together()
            && let Some(&shown) = late.declared.first()
        {
            let both = early.declared.iter().chain(&late.declared);
            said.extend(both.map(|&at| (at, shown)));
        }
        said
    }
}

/// The members an object literal has written so far, by name.
#[derive(Default)]
pub(super) struct Twice {
    /// Where each of its properties is said.
    keys: Vec<Span>,
    named: HashMap<(String, bool), Name>,
    /// What is said, by the place of the property it is said at.
    said: BTreeMap<usize, String>,
    /// The grammar refused an accessor or a method, and reads no further.
    stopped: bool,
}

/// What a member of `form` is not declared beside. Two methods declared late
/// are taken for overloads.
fn excluded(form: u8, late: bool) -> u8 {
    match form {
        PLAIN => METHOD,
        METHOD if late => PLAIN | ACCESSOR,
        METHOD => PLAIN | METHOD | ACCESSOR,
        accessor => METHOD | accessor,
    }
}

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    /// Says each member `object` writes twice (`say_twice`), where nothing
    /// else reads its members.
    pub(super) fn duplicates(&mut self, object: &ObjectExpression<'a>) {
        let mut twice = Twice::default();
        for property in &object.properties {
            self.key_written(&mut twice, property);
        }
        self.say_twice(twice);
    }

    /// Adds the next of an object literal's properties, whose key is read
    /// here, as it is before its value. Gives where the member it declares
    /// was first declared, which is where TypeScript says a spread
    /// overwrites it, and the member's name, and whether it is a symbol's,
    /// where a key in brackets has one.
    pub(super) fn key_written(
        &mut self,
        twice: &mut Twice,
        property: &ObjectPropertyKind<'a>,
    ) -> (Span, Option<(String, bool)>) {
        let at = twice.keys.len();
        let Some(member) = Member::of(property) else {
            twice.keys.push(property.span());
            return (property.span(), None);
        };
        let key = self.key_span(&member);
        twice.keys.push(key);
        let form = match member.given {
            Given::Getter(_) => GETTER,
            Given::Setter(_) => SETTER,
            Given::Method(_) => METHOD,
            Given::Value(_) => PLAIN,
        };
        let text = match form {
            PLAIN => self.key_text(member.key),
            _ => self.key_text_inside(member.key),
        };
        let Some((name, symbol, declared)) = text else {
            return (key, None);
        };
        let bracketed = member.key.is_computed().then(|| (name.clone(), symbol));
        let name = twice.named.entry((name, symbol)).or_default();
        if !twice.stopped && name.first != 0 {
            let message = match form {
                PLAIN if name.first == PLAIN => Some(TWICE.to_string()),
                METHOD if name.first == METHOD => Some(self.duplicate(key)),
                // A getter and its setter are one member.
                GETTER | SETTER if name.forms & !ACCESSOR == 0 && name.forms & form == 0 => None,
                GETTER | SETTER if name.forms & !ACCESSOR == 0 => {
                    twice.stopped = true;
                    Some(ACCESSOR_TWICE.to_string())
                }
                _ => {
                    twice.stopped = true;
                    Some(BESIDE_ACCESSOR.to_string())
                }
            };
            if let Some(message) = message {
                twice.said.insert(at, message);
            }
        }
        if name.first == 0 {
            name.first = form;
        }
        name.forms |= form;
        let group = match declared {
            Declared::Early => &mut name.early,
            Declared::Late => &mut name.late,
            Declared::Never => return (key, bracketed),
        };
        group.declare(at, form, declared == Declared::Late);
        let first = match (group.declared.first(), group.declared.last()) {
            (Some(&first), Some(&last)) if last == at => twice.keys[first],
            _ => key,
        };
        (first, bracketed)
    }

    /// Says each member written twice, once a place: the grammar's sentence
    /// where TypeScript says both that and TS2300 there.
    pub(super) fn say_twice(&mut self, twice: Twice) {
        let Twice {
            keys,
            named,
            mut said,
            ..
        } = twice;
        for name in named.values() {
            for (at, shown) in name.refused() {
                said.entry(at)
                    .or_insert_with(|| self.duplicate(keys[shown]));
            }
        }
        for (at, message) in said {
            self.report(Code::TsDuplicateMember, message, keys[at]);
        }
    }

    /// TypeScript's TS2300 of the key at `key`, which it names as written.
    pub(super) fn duplicate(&self, key: Span) -> String {
        format!("Duplicate identifier '{}'.", self.as_written(key))
    }

    /// Where `member`'s key is: with its brackets where it has them, as
    /// TypeScript places what it says of one, and without the `get` or
    /// `async` before it.
    pub(super) fn key_span(&self, member: &Member<'_, 'a>) -> Span {
        self.bracketed_key(member.key.span(), member.span, member.key.is_computed())
    }

    /// Where the key at `key` of the member at `whole` is, with its brackets
    /// where it is `computed`.
    pub(super) fn bracketed_key(&self, key: Span, whole: Span, computed: bool) -> Span {
        if !computed {
            return key;
        }
        let before = self.text(Span::new(whole.start, key.start));
        let after = self.text(Span::new(key.end, whole.end));
        match (bracket(before, '['), bracket(after, ']')) {
            (Some(open), Some(close)) => {
                Span::new(whole.start + open as u32, key.end + close as u32 + 1)
            }
            _ => key,
        }
    }

    /// The text `key` stands for, whether it is a symbol's name, and when
    /// it is declared; None where only running it would tell.
    pub(super) fn key_text(&mut self, key: &PropertyKey<'a>) -> Option<(String, bool, Declared)> {
        let early = match key {
            PropertyKey::StaticIdentifier(id) => Some(id.name.to_string()),
            PropertyKey::StaticStringLiteral(s) => Some(s.value.exact().into_owned()),
            PropertyKey::StaticNumericLiteral(n) => Some(number_key(n.value)),
            _ => None,
        };
        if let Some(name) = early {
            return Some((name, false, Declared::Early));
        }
        let key = key.as_expression()?;
        if let Expression::StaticMemberExpression(m) = key
            && let Some(name) = self.symbol_member(&m.object, &m.property)
        {
            return Some((name.to_string(), true, Declared::Late));
        }
        let (text, declared) = self.constant_text(key, false)?;
        Some((text, false, declared))
    }

    /// `key_text` of a method or an accessor, whose key TypeScript reads as
    /// from inside it: only a name nothing assigns from there on is still
    /// what a test before the literal made it, and no member of an object
    /// is.
    fn key_text_inside(&mut self, key: &PropertyKey<'a>) -> Option<(String, bool, Declared)> {
        let floor = std::mem::replace(&mut self.floor, self.facts.len());
        let inside = std::mem::replace(&mut self.inside, key.span().start);
        let text = self.key_text(key);
        self.floor = floor;
        self.inside = inside;
        text
    }

    /// The string or number `e` always is, as the key it names. `typed` is
    /// set in a template TypeScript gives a literal type (`as const`), whose
    /// holes then go by their types.
    fn constant_text(&mut self, e: &Expression<'a>, typed: bool) -> Option<(String, Declared)> {
        let mut unread = |e: &Expression<'a>, typed: bool| {
            self.constant_text(e, typed)
                .map(|(text, _)| (text, Declared::Never))
        };
        match e {
            Expression::StringLiteral(s) => Some((s.value.exact().into_owned(), Declared::Early)),
            Expression::NumericLiteral(n) => Some((number_key(n.value), Declared::Early)),
            Expression::UnaryExpression(unary)
                if let Some(value) = signed_literal(unary.operator, &unary.argument) =>
            {
                // TypeScript's name for `-0`, which JavaScript has as "0".
                if value == 0.0 && value.is_sign_negative() {
                    return Some(("-0".to_string(), Declared::Early));
                }
                let declared = match value.is_sign_negative() {
                    true => Declared::Early,
                    false => Declared::Never,
                };
                Some((number_key(value), declared))
            }
            Expression::TemplateLiteral(template) => {
                // Every hole is read, as what it assigns holds after it.
                let mut holes = Vec::with_capacity(template.expressions.len());
                for hole in &template.expressions {
                    holes.push(match typed {
                        true => self.constant_text(hole, true).map(|(text, _)| text),
                        false => {
                            self.key_type(hole);
                            self.constant(hole).map(|value| value.text())
                        }
                    });
                }
                let mut holes = holes.into_iter();
                let mut text = String::new();
                for quasi in &template.quasis {
                    text.push_str(&quasi.value.cooked?.exact());
                    if let Some(hole) = holes.next() {
                        text.push_str(&hole?);
                    }
                }
                let declared = match template.expressions.is_empty() {
                    true => Declared::Early,
                    false => Declared::Never,
                };
                Some((text, declared))
            }
            Expression::ParenthesizedExpression(inner) => unread(&inner.expression, typed),
            Expression::TSNonNullExpression(inner) => unread(&inner.expression, false),
            Expression::TSSatisfiesExpression(inner) => {
                unread(&inner.expression, holds_text(&inner.type_annotation))
            }
            Expression::TSAsExpression(cast) if is_const(&cast.type_annotation) => {
                unread(&cast.expression, true)
            }
            _ => {
                let declared = match e {
                    Expression::Identifier(_) | Expression::StaticMemberExpression(_) => {
                        Declared::Late
                    }
                    _ => Declared::Never,
                };
                let ty = self.key_type(e);
                match self.arena.kind(ty) {
                    Kind::Str(text) => Some((text.to_string(), declared)),
                    Kind::Num(bits) => Some((number_key(f64::from_bits(*bits)), declared)),
                    // A `const` given a template is of its text's type.
                    _ => match self.constant_name(e) {
                        Some(Constant {
                            value,
                            literal: true,
                        }) => Some((value.text(), declared)),
                        _ => None,
                    },
                }
            }
        }
    }

    /// The type of `e`, part of a key: what is wrong with it is said where
    /// the key is refused.
    fn key_type(&mut self, e: &Expression<'a>) -> super::ty::Ty {
        self.quiet += 1;
        self.own_literal = Keep::Satisfies;
        let ty = self.expr(e, None);
        self.quiet -= 1;
        ty
    }
}

/// Whether a template that is to satisfy `ty` has a literal type.
fn holds_text(ty: &TSType<'_>) -> bool {
    match ty {
        TSType::TSLiteralType(literal) => matches!(
            literal.literal,
            ljos_syntax::js::TSLiteral::StringLiteral(_)
                | ljos_syntax::js::TSLiteral::TemplateLiteral(_)
        ),
        TSType::TSTemplateLiteralType(_) => true,
        TSType::TSUnionType(union) => union.types.iter().any(holds_text),
        TSType::TSParenthesizedType(inner) => holds_text(&inner.type_annotation),
        _ => false,
    }
}

/// Where the first `wanted` of `text` is that no comment holds.
fn bracket(text: &str, wanted: char) -> Option<usize> {
    let mut at = 0;
    while let Some(next) = text[at..].chars().next() {
        let rest = &text[at..];
        at += if next == wanted {
            return Some(at);
        } else if rest.starts_with("/*") {
            rest.find("*/")? + 2
        } else if rest.starts_with("//") {
            rest.find('\n')?
        } else {
            next.len_utf8()
        };
    }
    None
}
