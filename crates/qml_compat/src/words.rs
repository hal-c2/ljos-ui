//! Where a file names something: a name written as a word of its code,
//! not one inside a string or a comment. `"Color scheme"` names no
//! `Color`, and a word of a comment hides nothing (#1304).

use std::ops::Range;

/// Where `name` is a whole word of the code of `source` (a file of QML, or
/// a script), as byte offsets: none inside a string, a template's text, a
/// regular expression or a comment.
pub(crate) fn code_words<'a>(source: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    let not_code = not_code(source);
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    source.match_indices(name).filter_map(move |(at, _)| {
        let before = source[..at].chars().next_back();
        let after = source[at + name.len()..].chars().next();
        (!before.is_some_and(is_word)
            && !after.is_some_and(is_word)
            && !not_code.iter().any(|r| r.contains(&at)))
        .then_some(at)
    })
}

/// The parts of `source` that are not code: strings, a template's text
/// (its `${…}` are code), regular expressions and comments, in order.
///
/// A quoted string ends at its line's end where it is not closed, as a
/// script's cannot go on past one, so a quote the scan misreads costs at
/// most the rest of that line.
pub(crate) fn not_code(source: &str) -> Vec<Range<usize>> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    // The open `${` of templates, each with how many braces are open in it.
    let mut templates: Vec<usize> = Vec::new();
    // The last byte of code that is not a space: whether a `/` starts a
    // regular expression or divides.
    let mut last: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                let end = line_end(bytes, i);
                out.push(i..end);
                i = end;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let end = source[i + 2..]
                    .find("*/")
                    .map_or(bytes.len(), |e| i + 2 + e + 2);
                out.push(i..end);
                i = end;
            }
            b'/' if starts_regex(last) || after_keyword(bytes, i) => {
                let end = regex_end(bytes, i);
                out.push(i..end);
                last = Some(b'/');
                i = end;
            }
            b'"' | b'\'' => {
                let end = quoted_end(bytes, i, b);
                out.push(i..end);
                last = Some(b);
                i = end;
            }
            b'`' => {
                let (end, opened) = template_text(bytes, i + 1);
                out.push(i..end);
                if opened {
                    templates.push(0);
                } else {
                    last = Some(b'`');
                }
                i = end;
            }
            b'{' => {
                if let Some(depth) = templates.last_mut() {
                    *depth += 1;
                }
                last = Some(b);
                i += 1;
            }
            b'}' if templates.last() == Some(&0) => {
                // The `}` of a `${`: the template's text goes on.
                templates.pop();
                let (end, opened) = template_text(bytes, i + 1);
                out.push(i..end);
                if opened {
                    templates.push(0);
                } else {
                    last = Some(b'`');
                }
                i = end;
            }
            b'}' => {
                if let Some(depth) = templates.last_mut() {
                    *depth -= 1;
                }
                last = Some(b);
                i += 1;
            }
            _ => {
                if !b.is_ascii_whitespace() {
                    last = Some(b);
                }
                i += 1;
            }
        }
    }
    out
}

fn line_end(bytes: &[u8], from: usize) -> usize {
    bytes[from..]
        .iter()
        .position(|&c| c == b'\n')
        .map_or(bytes.len(), |e| from + e)
}

/// Past the string that opens at `from` with `quote`.
fn quoted_end(bytes: &[u8], from: usize, quote: u8) -> usize {
    let mut i = from + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\n' => return i,
            c if c == quote => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// Past a template's text that starts at `from`: to its closing backtick,
/// or past a `${`, which says so.
fn template_text(bytes: &[u8], from: usize) -> (usize, bool) {
    let mut i = from;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'`' => return (i + 1, false),
            b'$' if bytes.get(i + 1) == Some(&b'{') => return (i + 2, true),
            _ => i += 1,
        }
    }
    (bytes.len(), false)
}

/// Whether a `/` after `last` starts a regular expression: where a value
/// cannot end, as after an operator or an opening bracket.
///
/// After `}` it may be either: a block ends there, or an object literal
/// (`{a: 1} / Color`) that is divided. It is read as a division: a
/// regular expression misread as code names more than it does, and so
/// keeps a file that could be lowered, while a division misread as a
/// regular expression hides the rest of its line, and a name there that
/// should keep the file would be missed.
fn starts_regex(last: Option<u8>) -> bool {
    match last {
        None => true,
        Some(c) => b"(,=:[!&|?{;+-*%<>~^".contains(&c),
    }
}

/// Whether the code before the `/` at `at` ends with a keyword after which
/// a value starts, as `return /"/`: read as a division, the regular
/// expression's quote would open a string that hides the rest of its line.
/// A member of that name (`a.return / 2`) is a value, and divides.
///
/// Only reserved words are listed: `of` is special only inside
/// `for (… of …)` and is otherwise a name (`var of = 5; of / 2`), so after
/// it a `/` divides. Reading `for (x of /re/)`'s expression as code names
/// more, and so keeps a file rather than missing a name.
fn after_keyword(bytes: &[u8], at: usize) -> bool {
    let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'$';
    let end = bytes[..at]
        .iter()
        .rposition(|c| !c.is_ascii_whitespace())
        .map_or(0, |e| e + 1);
    let start = bytes[..end]
        .iter()
        .rposition(|&c| !is_word(c))
        .map_or(0, |s| s + 1);
    let word = &bytes[start..end];
    let member = bytes[..start]
        .iter()
        .rposition(|c| !c.is_ascii_whitespace())
        .is_some_and(|d| bytes[d] == b'.');
    !member
        && [
            &b"return"[..],
            b"typeof",
            b"instanceof",
            b"in",
            b"case",
            b"delete",
            b"void",
            b"throw",
            b"new",
            b"yield",
            b"await",
            b"else",
            b"do",
        ]
        .contains(&word)
}

/// Past the regular expression that opens at `from`, with its flags.
fn regex_end(bytes: &[u8], from: usize) -> usize {
    let mut i = from + 1;
    let mut class = false;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\n' => return i,
            b'[' => {
                class = true;
                i += 1;
            }
            b']' => {
                class = false;
                i += 1;
            }
            b'/' if !class => {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                return i;
            }
            _ => i += 1,
        }
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(source: &str, name: &str) -> Vec<usize> {
        code_words(source, name).collect()
    }

    #[test]
    fn a_word_of_a_string_or_comment_is_not_a_name() {
        let source = "Text { text: qsTr(\"Color scheme\") } // Color\n/* Color */ Item { }";
        assert!(found(source, "Color").is_empty());
        assert!(found("var s = 'a Font'", "Font").is_empty());
    }

    #[test]
    fn a_word_of_code_is_a_name() {
        assert_eq!(found("property Color c", "Color"), vec![9]);
        assert_eq!(found("x = \"a\" + Color.red", "Color"), vec![10]);
    }

    #[test]
    fn a_template_s_text_is_not_code_and_its_substitutions_are() {
        let source = "`Color ${Color.x + `${Color}`} Color`";
        let at: Vec<usize> = source.match_indices("Color").map(|(at, _)| at).collect();
        assert_eq!(found(source, "Color"), vec![at[1], at[2]]);
    }

    #[test]
    fn a_regular_expression_is_not_code_and_a_division_is() {
        assert!(found("let r = /Color\"/; let s = 1", "Color").is_empty());
        assert_eq!(found("a / b / Color", "Color").len(), 1);
    }

    #[test]
    fn a_division_after_a_closing_brace_is_code() {
        assert_eq!(found("let y = {a: 1} / Color", "Color").len(), 1);
    }

    #[test]
    fn a_regular_expression_after_a_keyword_hides_nothing_after_it() {
        let source = "function f() { return /\"/ } function g(Color) { }";
        assert_eq!(found(source, "Color").len(), 1);
        assert_eq!(found("x = typeof /a/; Color", "Color").len(), 1);
        assert_eq!(found("n = a.return / Color", "Color").len(), 1);
    }

    #[test]
    fn a_name_that_is_only_contextually_a_keyword_divides() {
        assert_eq!(found("var of = 5; x = of / Color", "Color").len(), 1);
    }

    #[test]
    fn an_unclosed_quote_ends_at_its_line() {
        assert_eq!(found("x: \"Color\ny: Color", "Color").len(), 1);
    }
}
