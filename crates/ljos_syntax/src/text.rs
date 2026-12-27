//! The strings of the JavaScript tree, as Rust text.
//!
//! A JavaScript string is UTF-16 and may hold one half of a surrogate pair
//! alone (`"\ud83d"`), which no Rust string can. So the tree keeps a
//! [`JSStr`], and whoever needs text says which of two readings it wants:
//! what a person or the running program is to see ([`JsText::text`]), or a
//! spelling two different strings never share ([`JsText::exact`]).

use std::borrow::Cow;
use std::fmt::Write as _;

use oxc_ast::StaticPropertyName;
use oxc_ast::ast::PropertyKey;
pub use oxc_str::JSStr;

/// A JavaScript string as Rust text. Both readings are the string itself,
/// borrowed, unless it holds half a surrogate pair.
pub trait JsText<'a> {
    /// The string to show or to run with: a half alone is U+FFFD, which is
    /// what a string turned into UTF-8 has there (`TextEncoder`,
    /// `toWellFormed`).
    fn text(self) -> Cow<'a, str>;

    /// The string to compare or to key by: `"\ud83d"` and `"\ud83e"` are two
    /// names, and stay two. A half alone is U+FFFD and its four hexadecimal
    /// digits, and beside one, a U+FFFD that was written is spelled the same
    /// way.
    fn exact(self) -> Cow<'a, str>;

    /// The string as the path of a file or a module. One with half a pair in
    /// it is U+FFFD alone, which names nothing, so it is said to be missing
    /// as any wrong path is.
    fn path(self) -> &'a str;
}

impl<'a> JsText<'a> for JSStr<'a> {
    fn text(self) -> Cow<'a, str> {
        match self.as_str() {
            Some(text) => Cow::Borrowed(text),
            None => Cow::Owned(
                self.chars()
                    .map(|c| c.to_char().unwrap_or(char::REPLACEMENT_CHARACTER))
                    .collect(),
            ),
        }
    }

    fn exact(self) -> Cow<'a, str> {
        if let Some(text) = self.as_str() {
            return Cow::Borrowed(text);
        }
        let mut out = String::with_capacity(self.len() + 4);
        for c in self.chars() {
            match c.to_char() {
                Some(c) if c != char::REPLACEMENT_CHARACTER => out.push(c),
                _ => {
                    out.push(char::REPLACEMENT_CHARACTER);
                    let _ = write!(out, "{:04x}", c.to_u32());
                }
            }
        }
        Cow::Owned(out)
    }

    fn path(self) -> &'a str {
        self.as_str().unwrap_or("\u{FFFD}")
    }
}

/// The name a property key gives, where the source says it: `a`, `"a"`, `0`,
/// and in brackets a string, a number or a template with nothing in it. It is
/// [exact](JsText::exact).
pub fn key_name<'a>(key: &PropertyKey<'a>) -> Option<Cow<'a, str>> {
    Some(match key.static_name()? {
        StaticPropertyName::Borrowed(name) => name.exact(),
        StaticPropertyName::Owned(name) => Cow::Owned(name.into_string()),
    })
}

#[cfg(test)]
mod tests {
    use oxc_allocator::Allocator;
    use oxc_ast::ast::{Expression, ObjectPropertyKind, Statement};
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    use super::{JsText as _, key_name};

    /// What each property of `source`, an object, is named, and what its
    /// value says when it is a string.
    fn read(source: &str) -> Vec<(Option<String>, String, String)> {
        let allocator = Allocator::default();
        let source = format!("({source})");
        let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let [Statement::ExpressionStatement(it)] = &parsed.program.body[..] else {
            panic!("one statement");
        };
        let Expression::ObjectExpression(object) = it.expression.without_parentheses() else {
            panic!("an object");
        };
        object
            .properties
            .iter()
            .filter_map(ObjectPropertyKind::as_property)
            .map(|property| {
                let name = key_name(&property.key).map(std::borrow::Cow::into_owned);
                let Expression::StringLiteral(s) = &property.value else {
                    return (name, String::new(), String::new());
                };
                (name, s.value.text().into(), s.value.exact().into())
            })
            .collect()
    }

    #[test]
    fn half_a_pair_is_shown_as_one_character_and_told_from_another_half() {
        let said: Vec<(String, String)> = read(
            r#"{ a: "plain \u{fffd}", b: "\ud83d", c: "\ud83e", d: "\ud83d\ude00", e: "\u{fffd}\ud83d" }"#,
        )
        .into_iter()
        .map(|(_, text, exact)| (text, exact))
        .collect();
        assert_eq!(
            said,
            [
                ("plain \u{fffd}", "plain \u{fffd}"),
                ("\u{fffd}", "\u{fffd}d83d"),
                ("\u{fffd}", "\u{fffd}d83e"),
                ("😀", "😀"),
                ("\u{fffd}\u{fffd}", "\u{fffd}fffd\u{fffd}d83d"),
            ]
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
        );
    }

    #[test]
    fn a_key_is_named_however_it_is_written() {
        let names: Vec<Option<String>> =
            read(r#"{ a: 1, "b c": 1, 0x10: 1, ["d"]: 1, [`e`]: 1, [2]: 1, [f]: 1, "\ud83d": 1 }"#)
                .into_iter()
                .map(|(name, ..)| name)
                .collect();
        assert_eq!(
            names,
            [
                Some("a"),
                Some("b c"),
                Some("16"),
                Some("d"),
                Some("e"),
                Some("2"),
                None,
                Some("\u{fffd}d83d"),
            ]
            .map(|name| name.map(str::to_owned))
        );
    }
}
