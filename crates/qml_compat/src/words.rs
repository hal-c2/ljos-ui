//! Where a file names something: a name written as a word of its code,
//! not one inside a string or a comment. `"Color scheme"` names no
//! `Color`, and a word of a comment hides nothing (#1304).
//!
//! What is code is what the parser reads as code: its own tokens, so a
//! `/` is a regular expression or a division as it is to the parser, a
//! string goes on over a line where QML's may, and a comment ends at every
//! line terminator the parser ends one at.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use oxc_allocator::Allocator;
use oxc_parser::{Kind, Parser, config::TokensParserConfig};
use oxc_span::SourceType;

/// Where `name` is a whole word of the code of `source` (a file of QML, or
/// a script), as byte offsets: none inside a string, a template's text, a
/// regular expression or a comment.
pub(crate) fn code_words<'a>(source: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    let read = read(source);
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    source.match_indices(name).filter_map(move |(at, _)| {
        let before = source[..at].chars().next_back();
        let after = source[at + name.len()..].chars().next();
        (!before.is_some_and(is_word) && !after.is_some_and(is_word) && !read.is_not_code(at))
            .then_some(at)
    })
}

/// A file as the parser reads it: its tokens, and what of it is not code.
struct Read {
    tokens: Vec<(Kind, Range<usize>)>,
    /// Strings, a template's text (its `${…}` are code), regular
    /// expressions and comments, in order.
    not_code: Vec<Range<usize>>,
}

impl Read {
    /// Whether `at` is in a string, a template's text, a regular
    /// expression or a comment. The ranges are in order and apart, so the
    /// one that may hold it is found by halves: a file of many strings
    /// that spell a name is not walked once for each.
    fn is_not_code(&self, at: usize) -> bool {
        let i = self.not_code.partition_point(|r| r.end <= at);
        self.not_code.get(i).is_some_and(|r| r.contains(&at))
    }
}

thread_local! {
    /// The last source read: a pass asks of one file many times, for each
    /// name it looks for.
    static READ: RefCell<Option<(String, Rc<Read>)>> = const { RefCell::new(None) };
}

/// `source` as the parser reads it, as a QML document, else as a script.
/// Where it is neither, it has no tokens and all of it is code: a word read
/// as a name names more than it does, and so keeps a file that could be
/// lowered, where a name missed could lower one that should be kept. A
/// pass keeps a file that does not parse anyway.
fn read(source: &str) -> Rc<Read> {
    READ.with_borrow_mut(|read| {
        if let Some((text, was)) = read.as_ref()
            && text == source
        {
            return was.clone();
        }
        let tokens = tokens(source).unwrap_or_default();
        let not_code = if tokens.is_empty() {
            Vec::new()
        } else {
            outside_code(source.len(), &tokens)
        };
        let now = Rc::new(Read { tokens, not_code });
        *read = Some((source.to_owned(), now.clone()));
        now
    })
}

/// What a member read at `at` (its name's first byte, or its quoted key's
/// in `o["name"]`) is read off, as the parser's tokens have it: comments
/// and spaces between them are nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Receiver<'s> {
    /// Nothing: the name is read on its own.
    None,
    /// One name, as `row.` or `this?.` or `cell[`.
    Id(&'s str),
    /// Anything else: `a.b.`, a call's, an index's, or where the file has
    /// no tokens.
    Other,
}

/// What the member read at `at` in `source` is read off.
pub(crate) fn receiver(source: &str, at: usize) -> Receiver<'_> {
    let read = read(source);
    let tokens = &read.tokens;
    let Ok(i) = tokens.binary_search_by_key(&at, |(_, span)| span.start) else {
        return Receiver::Other;
    };
    let kind = |j: usize| tokens.get(j).map(|(kind, _)| *kind);
    let off = match i.checked_sub(1).and_then(kind) {
        Some(Kind::Dot | Kind::QuestionDot) => true,
        Some(Kind::LBrack) => kind(i) == Some(Kind::Str) && kind(i + 1) == Some(Kind::RBrack),
        _ => false,
    };
    if !off {
        return Receiver::None;
    }
    let Some(r) = i.checked_sub(2) else {
        return Receiver::Other;
    };
    let one_name = matches!(kind(r), Some(Kind::Ident | Kind::This))
        && !matches!(
            r.checked_sub(1).and_then(kind),
            Some(Kind::Dot | Kind::QuestionDot)
        );
    if one_name {
        Receiver::Id(&source[tokens[r].1.clone()])
    } else {
        Receiver::Other
    }
}

/// Whether the member read at `at` is read off in turn, as
/// `Positioner.index` or `Positioner["index"]` is. Where the file has no
/// tokens, it may be.
pub(crate) fn read_off(source: &str, at: usize) -> bool {
    let read = read(source);
    let tokens = &read.tokens;
    let Ok(i) = tokens.binary_search_by_key(&at, |(_, span)| span.start) else {
        return true;
    };
    let kind = |j: usize| tokens.get(j).map(|(kind, _)| *kind);
    // A quoted key's `]` stands between it and what is read off it.
    let next = if kind(i) == Some(Kind::Str) {
        i + 2
    } else {
        i + 1
    };
    matches!(
        kind(next),
        Some(Kind::Dot | Kind::QuestionDot | Kind::LBrack)
    )
}

/// Whether the word at `at` is bound there by a script: declared by
/// `let`, `const` or `var`, an arrow's lone parameter, or a parameter of a
/// function, an arrow or a `catch`. Read off the parser's tokens, so a
/// `(`, `;` or brace in a string or a comment of the parameters is none.
/// Where no token starts at `at` it may be: a name that may be bound is
/// not known to be the id it spells.
pub(crate) fn bound_at(source: &str, at: usize) -> bool {
    let read = read(source);
    let tokens = &read.tokens;
    let Ok(i) = tokens.binary_search_by_key(&at, |(_, span)| span.start) else {
        return true;
    };
    let kind = |j: usize| tokens.get(j).map(|(kind, _)| *kind);
    if matches!(
        i.checked_sub(1).and_then(kind),
        Some(Kind::Let | Kind::Const | Kind::Var)
    ) || kind(i + 1) == Some(Kind::Arrow)
    {
        return true;
    }
    // In a parameter list: the `(` it is in, looking back no further than
    // a statement or a block, opens one of a function, an arrow or a
    // `catch`.
    let mut depth = 0usize;
    let mut open = None;
    for j in (0..i).rev() {
        match tokens[j].0 {
            Kind::RParen => depth += 1,
            Kind::LParen if depth == 0 => {
                open = Some(j);
                break;
            }
            Kind::LParen => depth -= 1,
            Kind::Semicolon | Kind::LCurly | Kind::RCurly => return false,
            _ => {}
        }
    }
    let Some(open) = open else {
        return false;
    };
    let head = open.checked_sub(1).and_then(kind);
    if matches!(head, Some(Kind::Function | Kind::Catch))
        || (head.is_some_and(|k| k.is_identifier_name())
            && open.checked_sub(2).and_then(kind) == Some(Kind::Function))
    {
        return true;
    }
    let mut depth = 0usize;
    for (j, (kind_here, _)) in tokens.iter().enumerate().skip(open) {
        match kind_here {
            Kind::LParen => depth += 1,
            Kind::RParen => {
                depth -= 1;
                if depth == 0 {
                    return kind(j + 1) == Some(Kind::Arrow);
                }
            }
            _ => {}
        }
    }
    false
}

/// Where `name` is read as a quoted key, as in `row["name"]`: the offsets
/// of its strings. They are no words of code, but read the member as
/// `row.name` does.
pub(crate) fn member_keys(source: &str, name: &str) -> Vec<usize> {
    let read = read(source);
    let tokens = &read.tokens;
    tokens
        .iter()
        .enumerate()
        .filter(|&(i, (kind, span))| {
            let text = &source[span.clone()];
            *kind == Kind::Str
                && text.len() == name.len() + 2
                && &text[1..text.len() - 1] == name
                && i > 0
                && tokens[i - 1].0 == Kind::LBrack
                && tokens.get(i + 1).is_some_and(|(k, _)| *k == Kind::RBrack)
        })
        .map(|(_, (_, span))| span.start)
        .collect()
}

/// The parser's tokens of `source`, as its kind and span each, where it
/// parses as a document of QML or as a script.
fn tokens(source: &str) -> Option<Vec<(Kind, Range<usize>)>> {
    let allocator = Allocator::default();
    let span = |t: &oxc_parser::Token| (t.kind(), t.start() as usize..t.end() as usize);
    let parser =
        || Parser::new(&allocator, source, SourceType::ts()).with_config(TokensParserConfig);
    // A `.ljos` file's scripts have type arguments, which QML's have not.
    for typed in [false, true] {
        let document = if typed {
            parser().parse_typed_qml()
        } else {
            parser().parse_qml()
        };
        if !document.panicked && document.diagnostics.is_empty() {
            return Some(document.tokens.iter().map(span).collect());
        }
    }
    let script = parser().parse_qml_script();
    (!script.fatal_error && script.diagnostics.is_empty())
        .then(|| script.tokens.iter().map(span).collect())
}

/// What of a text `len` long the `tokens` leave out of code: the tokens
/// that are text (strings, a template's text, regular expressions), and
/// what stands between tokens, which is space or a comment.
fn outside_code(len: usize, tokens: &[(Kind, Range<usize>)]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut end = 0;
    for (kind, span) in tokens {
        if span.start > end {
            out.push(end..span.start);
        }
        if matches!(
            kind,
            Kind::Str
                | Kind::RegExp
                | Kind::NoSubstitutionTemplate
                | Kind::TemplateHead
                | Kind::TemplateMiddle
                | Kind::TemplateTail
        ) {
            out.push(span.clone());
        }
        end = end.max(span.end);
    }
    if end < len {
        out.push(end..len);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(source: &str, name: &str) -> Vec<usize> {
        code_words(source, name).collect()
    }

    /// `Color`'s offsets in `source` that are code, by which of its
    /// occurrences they are.
    fn which(source: &str) -> Vec<usize> {
        let all: Vec<usize> = source.match_indices("Color").map(|(at, _)| at).collect();
        found(source, "Color")
            .iter()
            .map(|at| all.iter().position(|a| a == at).unwrap())
            .collect()
    }

    #[test]
    fn a_word_of_a_string_or_comment_is_not_a_name() {
        let source = "Text { text: qsTr(\"Color scheme\") // Color\n/* Color */ }";
        assert!(found(source, "Color").is_empty());
        assert!(found("var s = 'a Font'", "Font").is_empty());
    }

    #[test]
    fn a_word_of_code_is_a_name() {
        assert_eq!(found("Item { property Color c }", "Color"), vec![16]);
        assert_eq!(found("x = \"a\" + Color.red", "Color"), vec![10]);
        let typed = "Item { property var m: new Map<Color, int>() }";
        assert_eq!(found(typed, "Color"), vec![31]);
    }

    #[test]
    fn a_template_s_text_is_not_code_and_its_substitutions_are() {
        let source = "`Color ${Color.x + `${Color}`} Color`";
        assert_eq!(which(source), vec![1, 2]);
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
    fn a_regular_expression_after_a_condition_hides_nothing_after_it() {
        let source = "Item { function f(c) { if (c) /\"/.test(c); }\n\
                      function g(Color) { return Qt.alpha(\"red\", .5) } }";
        assert_eq!(which(source), vec![0]);
        assert_eq!(found("x = f(a) / 2 / Color", "Color").len(), 1);
    }

    #[test]
    fn a_regular_expression_that_opens_a_substitution_hides_nothing_after_it() {
        let source = "function f() { return `${/\"/}` } function g(Color) { }";
        assert_eq!(which(source), vec![0]);
        assert_eq!(found("x = `${1 / Color}`", "Color").len(), 1);
    }

    #[test]
    fn a_line_comment_ends_at_every_line_terminator() {
        for end in ["\n", "\r", "\u{2028}", "\u{2029}"] {
            let source = format!("// note{end}const Color = 1");
            assert_eq!(found(&source, "Color").len(), 1, "{end:?}");
        }
    }

    #[test]
    fn a_string_of_qml_goes_on_over_a_line() {
        let source = "Item { property string s: \"first\nlast\"\n\
                      function g(Color) { return Qt.alpha(\"red\", .5) } }";
        assert_eq!(which(source), vec![0]);
    }

    #[test]
    fn a_division_after_an_update_is_code() {
        let source = "x++ / 2; const Color = 1; y-- / Color";
        assert_eq!(which(source), vec![0, 1]);
    }

    /// A word that ends in a keyword's letters is a name, whatever its
    /// letters before them: the `/` after it divides.
    #[test]
    fn a_name_of_any_letters_before_a_division_is_a_name() {
        let source = "var ñin = 4; var a = ñin / 2; console.log(l.source)";
        assert_eq!(
            code_words(source, "source").collect::<Vec<_>>(),
            [source.find("source").unwrap()]
        );
    }

    /// A `(` or a brace in a string of a function's parameters is the
    /// string's: the parameter after it is bound all the same.
    #[test]
    fn a_parameter_after_a_brace_in_a_string_is_bound() {
        let source = "function f(a = \"{\", row) { return row.x }";
        assert!(bound_at(source, source.find("row").unwrap()));
        assert!(!bound_at(source, source.rfind("row").unwrap()));
        let arrow = "const g = (a = \")\", row) => row";
        assert!(bound_at(arrow, arrow.find("row").unwrap()));
        assert!(bound_at("let row = 1", 4));
        assert!(bound_at("try {} catch (row) {}", 14));
    }

    #[test]
    fn what_does_not_parse_is_all_code() {
        assert_eq!(found("x: \"Color\ny: Color", "Color").len(), 2);
    }
}
