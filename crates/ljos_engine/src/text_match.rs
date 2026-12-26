//! Texts compared the way a `Qt.MatchFlags` says: what a ComboBox's
//! `find` and a model's `match` look for.

use alloc::borrow::ToOwned;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::engine::Engine;
use crate::value::Value;

/// `Qt.MatchFlag`. The first four bits are one number, how to compare;
/// the others are flags.
pub(crate) mod flag {
    pub const CONTAINS: i32 = 1;
    pub const STARTS_WITH: i32 = 2;
    pub const ENDS_WITH: i32 = 3;
    pub const REGULAR_EXPRESSION: i32 = 4;
    pub const WILDCARD: i32 = 5;
    pub const HOW: i32 = 0x0f;
    pub const CASE_SENSITIVE: i32 = 16;
    pub const WRAP: i32 = 32;
}

/// What a text is compared with, and how.
#[derive(Debug)]
pub struct TextMatch {
    how: How,
    /// Both texts are compared in lower case.
    fold: bool,
}

#[derive(Debug)]
enum How {
    Whole(String),
    Contains(String),
    Starts(String),
    Ends(String),
    Wildcard(Vec<Glob>),
    /// A script's function of the text.
    Regex(Value),
}

/// One part of a wildcard pattern.
#[derive(Debug, PartialEq)]
enum Glob {
    /// `*`
    Any,
    /// `?`
    One,
    Char(char),
    /// `[a-c]`, or `[!a-c]` for any other character.
    Set {
        not: bool,
        ranges: Vec<(char, char)>,
    },
}

/// Makes the test of a regular expression, for a `RegExp` its own.
const REGEX: &str = r#"(function (pattern, whole, fold) {
  const given = pattern instanceof RegExp;
  const source = given ? pattern.source : typeof pattern === "string" ? pattern : "";
  const flags = given ? pattern.flags.replace(/[gy]/g, "") : fold ? "i" : "";
  const re = new RegExp(whole ? "^(?:" + source + ")$" : source, flags);
  return function (text) { return re.test(text) };
})"#;

#[derive(Default)]
struct RegexMaker(RefCell<Option<Value>>);

impl TextMatch {
    /// What finds `wanted` the way `flags` says. `whole`: a regular
    /// expression has to match a whole text, not a part of it.
    ///
    /// Looking exactly (0) compares the texts as they are, whatever the
    /// flag for the case says; any other way folds the case without it.
    ///
    /// # Errors
    ///
    /// Why a pattern is none, for a wildcard or a regular expression.
    pub fn new(
        engine: &Engine,
        flags: i32,
        wanted: &Value,
        whole: bool,
    ) -> Result<TextMatch, String> {
        let how = flags & flag::HOW;
        let fold = how != 0 && flags & flag::CASE_SENSITIVE == 0;
        if how == flag::REGULAR_EXPRESSION {
            return Ok(TextMatch {
                how: How::Regex(regex(engine, wanted, whole, fold)?),
                // The expression itself was told.
                fold: false,
            });
        }
        let text = engine.value_text(wanted);
        let text = if fold {
            text.as_str().to_lowercase()
        } else {
            text.as_str().to_owned()
        };
        let how = match how {
            flag::CONTAINS => How::Contains(text),
            flag::STARTS_WITH => How::Starts(text),
            flag::ENDS_WITH => How::Ends(text),
            flag::WILDCARD => How::Wildcard(globs(&text)?),
            // Exactly (0), as a fixed string (8), and the numbers Qt has
            // no name for.
            _ => How::Whole(text),
        };
        Ok(TextMatch { how, fold })
    }

    pub fn fits(&self, engine: &Engine, text: &str) -> bool {
        let folded;
        let text = if self.fold {
            folded = text.to_lowercase();
            folded.as_str()
        } else {
            text
        };
        match &self.how {
            How::Whole(w) => text == w,
            How::Contains(w) => text.contains(w.as_str()),
            How::Starts(w) => text.starts_with(w.as_str()),
            How::Ends(w) => text.ends_with(w.as_str()),
            How::Wildcard(p) => glob_fits(p, &text.chars().collect::<Vec<_>>()),
            How::Regex(test) => engine
                .call_js(test, &[Value::String(text.into())])
                .is_some_and(|v| v.to_boolean()),
        }
    }
}

fn regex(engine: &Engine, wanted: &Value, whole: bool, fold: bool) -> Result<Value, String> {
    let cache = engine.extension::<RegexMaker>();
    let known = cache.0.borrow().clone();
    let make = match known {
        Some(m) => m,
        None => {
            let m = engine.eval_js(REGEX).map_err(|e| e.to_string())?;
            *cache.0.borrow_mut() = Some(m.clone());
            m
        }
    };
    let pattern = match wanted {
        Value::Js(_) => wanted.clone(),
        v => Value::String(engine.value_text(v)),
    };
    engine
        .try_call_js(&make, &[pattern, Value::Bool(whole), Value::Bool(fold)])
        .map_err(|e| e.message(engine))
}

/// The parts of a wildcard pattern. In a set a `]` right after the `[`
/// (or the `!` or `^` that turns the set round) is one of its
/// characters.
fn globs(pattern: &str) -> Result<Vec<Glob>, String> {
    let mut out = Vec::new();
    let mut rest = pattern.chars().peekable();
    while let Some(c) = rest.next() {
        out.push(match c {
            // Two in a row say no more than one.
            '*' if out.last() == Some(&Glob::Any) => continue,
            '*' => Glob::Any,
            '?' => Glob::One,
            '[' => {
                let not = rest.next_if(|c| matches!(c, '!' | '^')).is_some();
                let mut ranges = Vec::new();
                loop {
                    let Some(from) = rest.next() else {
                        return Err("a [ is not closed".to_owned());
                    };
                    if from == ']' && !ranges.is_empty() {
                        break;
                    }
                    // `a-c`, but a `-` before the `]` is one itself.
                    let mut ahead = rest.clone();
                    let to = match (ahead.next(), ahead.next()) {
                        (Some('-'), Some(to)) if to != ']' => {
                            rest = ahead;
                            to
                        }
                        _ => from,
                    };
                    ranges.push((from, to));
                }
                Glob::Set { not, ranges }
            }
            c => Glob::Char(c),
        });
    }
    Ok(out)
}

fn glob_fits(pattern: &[Glob], text: &[char]) -> bool {
    let (mut p, mut t) = (0, 0);
    // The last `*` and where the text it stands for ends: when what
    // follows does not fit, it takes one character more.
    let mut star = None;
    while t < text.len() {
        let one = match pattern.get(p) {
            Some(Glob::Any) => {
                star = Some((p, t));
                p += 1;
                continue;
            }
            Some(Glob::One) => true,
            Some(Glob::Char(c)) => *c == text[t],
            Some(Glob::Set { not, ranges }) => {
                ranges
                    .iter()
                    .any(|(from, to)| (*from..=*to).contains(&text[t]))
                    != *not
            }
            None => false,
        };
        if one {
            p += 1;
            t += 1;
        } else if let Some((at, until)) = star {
            star = Some((at, until + 1));
            p = at + 1;
            t = until + 1;
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|g| *g == Glob::Any)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wildcard_pattern_fits_whole_texts() {
        // Qt 6.11.2, `ComboBox.find` and a ListModel's `match`.
        let cases: &[(&str, &str, bool)] = &[
            ("", "", true),
            ("", "a", false),
            ("*", "", true),
            ("a*", "a/b\nc", true),
            ("*b", "abab", true),
            ("*ab?", "aababc", true),
            ("a?", "a", false),
            ("[xy]b", "xb", true),
            ("[!a]b", "xb", true),
            ("[^a]b", "ab", false),
            ("[a-c]", "b", true),
            ("[a-c]", "d", false),
            ("[a-]", "-", true),
            ("[]]*", "]x", true),
            ("a.c", "abc", false),
            ("\\*", "\\x", true),
        ];
        for (pattern, text, fits) in cases {
            let p = globs(pattern).expect(pattern);
            let text_chars: Vec<char> = text.chars().collect();
            assert_eq!(glob_fits(&p, &text_chars), *fits, "{pattern:?} on {text:?}");
        }
    }

    #[test]
    fn a_set_without_an_end_is_no_pattern() {
        for pattern in ["[a", "[!]*", "x[", "[]"] {
            assert!(globs(pattern).is_err(), "{pattern:?}");
        }
    }

    #[test]
    fn many_stars_do_not_take_forever() {
        let p = globs(&"*a".repeat(30)).unwrap();
        assert!(!glob_fits(&p, &['a'; 29]));
        assert!(!glob_fits(
            &p,
            &"ab".repeat(2000).chars().collect::<Vec<_>>()
        ));
    }
}
