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

use std::collections::{BTreeMap, HashMap};

use ljos_front::TypeOracle;
use ljos_syntax::{
    GetSpan, Span,
    js::{Expression, ObjectExpression, ObjectPropertyKind, PropertyKey, PropertyKind},
};

use super::expr::{is_const, signed_literal};
use super::ty::{Kind, number_key};
use super::{Checker, Code};

const PLAIN: u8 = 1;
const METHOD: u8 = 2;
const GETTER: u8 = 4;
const SETTER: u8 = 8;
const ACCESSOR: u8 = GETTER | SETTER;

const TWICE: &str = "An object literal cannot have multiple properties with the same name.";
const ACCESSOR_TWICE: &str =
    "An object literal cannot have multiple get/set accessors with the same name.";
const BESIDE_ACCESSOR: &str =
    "An object literal cannot have property and accessor with the same name.";

/// When TypeScript's binder declares a key.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Declared {
    /// With the literal: a name, a string, a number.
    Early,
    /// Once types are known: a symbol, or a name of a literal type.
    Late,
    /// Never: only the grammar reads what it stands for (`[("a")]`).
    Never,
}

/// A member as written: its place among the literal's properties, what it
/// is, and when its key is declared.
struct Member {
    at: usize,
    form: u8,
    declared: Declared,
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
    /// Says each member `object` writes twice, once a place: the grammar's
    /// sentence where TypeScript says both that and TS2300 there. Gives,
    /// for each of its properties, where the member it declares was first
    /// declared, which is where TypeScript says a spread overwrites it, and
    /// whether one before it has its name.
    pub(super) fn duplicates(&mut self, object: &ObjectExpression<'a>) -> Vec<(Span, bool)> {
        let mut keys: Vec<Span> = Vec::with_capacity(object.properties.len());
        let mut named: HashMap<(String, bool), Vec<Member>> = HashMap::new();
        let mut said: BTreeMap<usize, String> = BTreeMap::new();
        let mut grammar = true;
        for (at, property) in object.properties.iter().enumerate() {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                keys.push(property.span());
                continue;
            };
            keys.push(self.key_span(property));
            let Some((name, symbol, declared)) = self.key_text(&property.key) else {
                continue;
            };
            let form = match property.kind {
                PropertyKind::Get => GETTER,
                PropertyKind::Set => SETTER,
                PropertyKind::Init if property.method => METHOD,
                PropertyKind::Init => PLAIN,
            };
            let before = named.entry((name, symbol)).or_default();
            if grammar && let Some(first) = before.first() {
                let forms = before.iter().fold(0, |forms, member| forms | member.form);
                let message = match form {
                    PLAIN if first.form == PLAIN => Some(TWICE.to_string()),
                    METHOD if first.form == METHOD => Some(self.duplicate(keys[at])),
                    // A getter and its setter are one member.
                    GETTER | SETTER if forms & !ACCESSOR == 0 && forms & form == 0 => None,
                    GETTER | SETTER if forms & !ACCESSOR == 0 => {
                        grammar = false;
                        Some(ACCESSOR_TWICE.to_string())
                    }
                    _ => {
                        grammar = false;
                        Some(BESIDE_ACCESSOR.to_string())
                    }
                };
                if let Some(message) = message {
                    said.insert(at, message);
                }
            }
            before.push(Member { at, form, declared });
        }
        let mut firsts: Vec<(Span, bool)> = keys.iter().map(|key| (*key, false)).collect();
        for members in named.values().filter(|members| members.len() > 1) {
            for member in &members[1..] {
                firsts[member.at].1 = true;
            }
            let mut declare = |when: Declared, earlier: &[usize]| {
                let late = when == Declared::Late;
                let mut declared: Vec<usize> = Vec::new();
                let mut forms = 0;
                for member in members.iter().filter(|member| member.declared == when) {
                    if forms & excluded(member.form, late) == 0 {
                        forms |= member.form;
                        declared.push(member.at);
                        firsts[member.at].0 = keys[declared[0]];
                        continue;
                    }
                    for &at in earlier.iter().chain(&declared).chain([&member.at]) {
                        let shown = if late { member.at } else { at };
                        said.entry(at)
                            .or_insert_with(|| self.duplicate(keys[shown]));
                    }
                    // An accessor refused once leaves room for neither.
                    let accessors = forms & ACCESSOR;
                    if accessors != 0 && accessors != member.form & ACCESSOR {
                        forms |= ACCESSOR;
                    }
                }
                (declared, forms)
            };
            let (early, early_forms) = declare(Declared::Early, &[]);
            let (late, late_forms) = declare(Declared::Late, &early);
            let refused = [PLAIN, METHOD, GETTER, SETTER]
                .into_iter()
                .filter(|form| late_forms & form != 0)
                .fold(0, |refused, form| refused | excluded(form, true));
            if early_forms & refused != 0
                && let Some(&shown) = late.first()
            {
                for &at in early.iter().chain(&late) {
                    said.entry(at)
                        .or_insert_with(|| self.duplicate(keys[shown]));
                }
            }
        }
        for (at, message) in said {
            self.report(Code::TsDuplicateMember, message, keys[at]);
        }
        firsts
    }

    /// TypeScript's TS2300 of the key at `key`, which it names as written.
    fn duplicate(&self, key: Span) -> String {
        format!("Duplicate identifier '{}'.", self.as_written(key))
    }

    /// Where `property`'s key is: with its brackets where it has them, as
    /// TypeScript places what it says of one, and without the `get` or
    /// `async` before it.
    pub(super) fn key_span(&self, property: &oxc_ast::ast::ObjectProperty<'a>) -> Span {
        let key = property.key.span();
        if !property.computed {
            return key;
        }
        let before = self.text(Span::new(property.span.start, key.start));
        let after = self.text(Span::new(key.end, property.span.end));
        match (bracket(before, '['), bracket(after, ']')) {
            (Some(open), Some(close)) => Span::new(
                property.span.start + open as u32,
                key.end + close as u32 + 1,
            ),
            _ => key,
        }
    }

    /// The text `key` stands for, whether it is a symbol's name, and when
    /// it is declared; None where only running it would tell.
    fn key_text(&mut self, key: &PropertyKey<'a>) -> Option<(String, bool, Declared)> {
        if let PropertyKey::StaticIdentifier(id) = key {
            return Some((id.name.to_string(), false, Declared::Early));
        }
        let key = key.as_expression()?;
        if let Expression::StaticMemberExpression(m) = key
            && let Some(name) = self.symbol_member(&m.object, &m.property)
        {
            return Some((name.to_string(), true, Declared::Late));
        }
        let (text, declared) = self.constant_text(key)?;
        Some((text, false, declared))
    }

    /// The string or number `e` always is, as the key it names.
    fn constant_text(&mut self, e: &Expression<'a>) -> Option<(String, Declared)> {
        let mut unread = |e: &Expression<'a>| {
            self.constant_text(e)
                .map(|(text, _)| (text, Declared::Never))
        };
        match e {
            Expression::StringLiteral(s) => Some((s.value.to_string(), Declared::Early)),
            Expression::NumericLiteral(n) => Some((number_key(n.value), Declared::Early)),
            Expression::UnaryExpression(unary) => {
                let value = signed_literal(unary.operator, &unary.argument)?;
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
                let mut text = String::new();
                for (at, quasi) in template.quasis.iter().enumerate() {
                    text.push_str(quasi.value.cooked.as_ref()?.as_str());
                    if let Some(e) = template.expressions.get(at) {
                        text.push_str(&self.constant_text(e)?.0);
                    }
                }
                let declared = match template.expressions.is_empty() {
                    true => Declared::Early,
                    false => Declared::Never,
                };
                Some((text, declared))
            }
            Expression::ParenthesizedExpression(inner) => unread(&inner.expression),
            Expression::TSNonNullExpression(inner) => unread(&inner.expression),
            Expression::TSSatisfiesExpression(inner) => unread(&inner.expression),
            Expression::TSAsExpression(cast) if is_const(&cast.type_annotation) => {
                unread(&cast.expression)
            }
            _ => {
                let declared = match e {
                    Expression::Identifier(_) | Expression::StaticMemberExpression(_) => {
                        Declared::Late
                    }
                    _ => Declared::Never,
                };
                // What is wrong with the key is said where it is refused.
                self.quiet += 1;
                self.own_literal = true;
                let ty = self.expr(e, None);
                self.quiet -= 1;
                match self.arena.kind(ty) {
                    Kind::Str(text) => Some((text.to_string(), declared)),
                    Kind::Num(bits) => Some((number_key(f64::from_bits(*bits)), declared)),
                    _ => None,
                }
            }
        }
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
