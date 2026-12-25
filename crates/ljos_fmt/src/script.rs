//! The layout of a script: of a typed module, and of the code of a `.ljos`
//! file's members.
//!
//! Nothing is printed from a tree. A line keeps its tokens as they were
//! written, and only the white space it starts and ends with changes, so
//! the dialect's forms (`match`, `is`, `|>`, `` t`…` ``) and every comment
//! come through as the author wrote them. What a line is indented by comes
//! from the brackets it nests in, read by a scanner that knows strings,
//! template literals, comments and regular expressions: a bracket in one of
//! those is text, not nesting.
//!
//! The scanner is a reading of the text, not the parser's, and the caller
//! checks the result against the input with the parser before it answers,
//! so a line it misreads can only be indented oddly, never change what the
//! script means.

/// Spaces a level.
const INDENT: usize = 4;
/// What a tab counts for in the white space a line starts with.
const TAB: usize = 4;

/// What a line starts inside of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Start {
    Code,
    /// A string continued over a line end, or a template literal (its
    /// text or a `${…}` in it): the line is the literal's, as it is.
    Literal,
    /// A block comment.
    Comment,
}

/// One line as the scanner read it.
#[derive(Debug)]
struct Line<'s> {
    text: &'s str,
    start: Start,
    /// The line ends inside a literal: its trailing white space is text.
    ends_in_literal: bool,
    /// The line ends inside a block comment.
    ends_in_comment: bool,
    /// The brackets of the line that are code, outside any template
    /// literal, in order.
    brackets: Vec<u8>,
    /// The code of the line, without a comment it ends with, trimmed: what
    /// tells whether the next line carries it on.
    code: &'s str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Code; in a `${…}` of a template, with the braces open in it.
    Code(u32),
    Template,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Normal,
    LineComment,
    BlockComment,
    Str(u8),
    Regex { class: bool },
}

/// The words after which a `/` starts a regular expression.
const BEFORE_REGEX: &[&str] = &[
    "return",
    "typeof",
    "case",
    "do",
    "else",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "yield",
    "await",
    "instanceof",
];

fn scan(text: &str) -> Vec<Line<'_>> {
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut modes = vec![Mode::Code(0)];
    let mut state = State::Normal;
    // The last byte of code that is not white space, and where the word it
    // ends, if it ends one, started.
    let mut prev: Option<u8> = None;
    let mut word_start = 0usize;

    let mut line_start = 0usize;
    let mut start = Start::Code;
    let mut brackets = Vec::new();
    let mut code_end = 0usize;
    let mut code_seen = false;

    let starts = |modes: &[Mode], state: State| match state {
        State::BlockComment => Start::Comment,
        State::Str(_) => Start::Literal,
        _ if modes.len() > 1 => Start::Literal,
        _ => Start::Code,
    };

    let mut at = 0usize;
    while at <= bytes.len() {
        let byte = bytes.get(at).copied();
        if byte.is_none() || byte == Some(b'\n') {
            if state == State::LineComment {
                state = State::Normal;
            }
            if let State::Str(_) = state
                && !(at > 0 && bytes[at - 1] == b'\\')
            {
                // A string the line end closes is broken; reading on as
                // code keeps the rest of the file in step.
                state = State::Normal;
            }
            let line = &text[line_start..at];
            let code = if code_seen {
                text[line_start..code_end].trim()
            } else {
                ""
            };
            let after = starts(&modes, state);
            lines.push(Line {
                text: line,
                start,
                ends_in_literal: after == Start::Literal,
                ends_in_comment: after == Start::Comment,
                brackets: std::mem::take(&mut brackets),
                code,
            });
            if byte.is_none() {
                break;
            }
            at += 1;
            line_start = at;
            start = starts(&modes, state);
            code_seen = false;
            continue;
        }
        let byte = byte.unwrap_or_default();
        let next = bytes.get(at + 1).copied();
        match state {
            State::LineComment => {}
            State::BlockComment => {
                if byte == b'*' && next == Some(b'/') {
                    state = State::Normal;
                    at += 1;
                }
            }
            State::Str(quote) => {
                if byte == b'\\' {
                    at += 1;
                } else if byte == quote {
                    state = State::Normal;
                    prev = Some(byte);
                    code_end = at + 1;
                    code_seen = true;
                }
            }
            State::Regex { class } => {
                if byte == b'\\' {
                    at += 1;
                } else if byte == b'[' {
                    state = State::Regex { class: true };
                } else if byte == b']' {
                    state = State::Regex { class: false };
                } else if byte == b'/' && !class {
                    state = State::Normal;
                    prev = Some(b'/');
                    code_end = at + 1;
                    code_seen = true;
                }
            }
            State::Normal => match modes.last().copied().unwrap_or(Mode::Code(0)) {
                Mode::Template => {
                    if byte == b'\\' {
                        at += 1;
                    } else if byte == b'`' {
                        modes.pop();
                        prev = Some(b'`');
                        code_end = at + 1;
                        code_seen = true;
                    } else if byte == b'$' && next == Some(b'{') {
                        modes.push(Mode::Code(0));
                        at += 1;
                    }
                }
                Mode::Code(open) => {
                    let in_template = modes.len() > 1;
                    let mut code = true;
                    match byte {
                        b'/' if next == Some(b'/') => {
                            state = State::LineComment;
                            code = false;
                        }
                        b'/' if next == Some(b'*') => {
                            state = State::BlockComment;
                            code = false;
                            at += 1;
                        }
                        b'/' if starts_regex(text, prev, word_start, code_end) => {
                            state = State::Regex { class: false };
                        }
                        b'"' | b'\'' => state = State::Str(byte),
                        b'`' => modes.push(Mode::Template),
                        b'{' | b'(' | b'[' => {
                            if in_template {
                                if byte == b'{'
                                    && let Some(Mode::Code(open)) = modes.last_mut()
                                {
                                    *open += 1;
                                }
                            } else {
                                brackets.push(byte);
                            }
                        }
                        b'}' if in_template && open == 0 => {
                            // The end of a `${…}`.
                            modes.pop();
                        }
                        b'}' | b')' | b']' => {
                            if in_template {
                                if byte == b'}'
                                    && let Some(Mode::Code(open)) = modes.last_mut()
                                {
                                    *open -= 1;
                                }
                            } else {
                                brackets.push(byte);
                            }
                        }
                        b if b.is_ascii_whitespace() => code = false,
                        _ => {}
                    }
                    if code {
                        if is_word(Some(byte)) && (at == 0 || !is_word(Some(bytes[at - 1]))) {
                            word_start = at;
                        }
                        prev = Some(byte);
                        code_end = at + 1;
                        code_seen = true;
                    }
                }
            },
        }
        at += 1;
    }
    lines
}

fn is_word(byte: Option<u8>) -> bool {
    byte.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80)
}

/// Whether the `/` at `at` starts a regular expression rather than
/// dividing: after an operator, an opening bracket or one of
/// [`BEFORE_REGEX`], where a value is wanted.
fn starts_regex(text: &str, prev: Option<u8>, word_start: usize, word_end: usize) -> bool {
    match prev {
        None => true,
        Some(b) if is_word(Some(b)) => {
            let word = text.get(word_start..word_end).unwrap_or_default();
            BEFORE_REGEX.contains(&word)
        }
        Some(b) => b"(,=:[!&|?{};+-*<>~^".contains(&b),
    }
}

/// The columns and the bytes of the white space `line` starts with.
fn columns(line: &str) -> (usize, usize) {
    let mut cols = 0;
    for (bytes, c) in line.char_indices() {
        match c {
            ' ' => cols += 1,
            '\t' => cols += TAB,
            _ => return (cols, bytes),
        }
    }
    (cols, line.len())
}

/// Whether a line that starts with `rest` starts with a cast, `as Item`: a
/// call of a function named `as` has no type after the word.
fn is_cast(rest: &str) -> bool {
    rest.strip_prefix("as").is_some_and(|after| {
        let ty = after.trim_start();
        ty.len() < after.len() && ty.starts_with(|c: char| c.is_alphabetic() || c == '_')
    })
}

/// Whether a line that starts with `rest` carries on the expression of the
/// line before it.
fn continues(rest: &str) -> bool {
    if rest.starts_with("...") {
        return false;
    }
    // A binary operator with a space after it: `-1` and `+x` start an
    // expression of their own, and `|`/`&` start a member of a union or
    // intersection type.
    let binary = ["+ ", "- ", "* ", "| ", "& ", "=== ", "!== ", "== ", "!= "];
    ["|>", "?.", "?", ".", ":", "&&", "||", "??"]
        .iter()
        .chain(binary.iter())
        .any(|lead| rest.starts_with(lead))
}

/// Whether the line whose code is `code` leaves its expression or statement
/// to the line after it.
fn carries_on(code: &str) -> bool {
    let ends = ["=", "=>", "&&", "||", "??", "+", "-", "*", "?", "|>"];
    if ends.iter().any(|end| code.ends_with(end)) && !code.ends_with("++") && !code.ends_with("--")
    {
        return true;
    }
    // `if (…)`, `for (…)`, `while (…)` and `else` with a statement under them.
    let head = code.trim_start_matches(['}', ' ']);
    let word = |w: &str| {
        head.strip_prefix(w)
            .is_some_and(|after| after.is_empty() || !is_word(after.bytes().next()))
    };
    // A `while` after a `}` ends a `do … while`.
    let ends_do = code.starts_with('}') && word("while");
    (code.ends_with(')')
        && !ends_do
        && (word("if") || word("for") || word("while") || word("else if")))
        || head == "else"
}

/// An opening bracket that is not closed yet, and the indentation of the
/// line it is on.
struct Open {
    indent: usize,
    /// Code follows the bracket on its line, `(a` rather than `(`: the
    /// expression in it started on that line, so a line that carries it on
    /// is one level in from that line, not two.
    inline: bool,
}

/// Lays `text` out, `level` levels in.
///
/// With `placed`, the first line continues the line being written: it is
/// given no indentation and stands for `level`, and the number is the
/// column it started at in the source. Otherwise every line is indented.
/// Empty lines at the start and end are dropped.
///
/// With `casts`, `as` is QML's cast, which carries on the line above it
/// wherever it stands; in a typed script a line that starts with it is a
/// statement.
pub(crate) fn lay_out(text: &str, level: usize, placed: Option<usize>, casts: bool) -> String {
    let lines = scan(text);
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    let mut stack: Vec<Open> = Vec::new();
    // The line a block comment started on: its column in the source and in
    // the output.
    let mut comment_anchor: Option<(usize, usize)> = None;
    // The code of the last line that had some.
    let mut last_code: &str = "";
    let mut blank_owed = false;
    let mut written_any = false;

    for (index, line) in lines.iter().enumerate() {
        let first = index == 0;
        let (mut cols, bytes) = columns(line.text);
        if first && let Some(at) = placed {
            cols = at;
        }
        let rest = &line.text[bytes..];
        let placed_here = first && placed.is_some();

        // Where the line would go as code: also worked out for a line that
        // is kept as it is, so the brackets after it are counted right.
        let leading = rest
            .bytes()
            .take_while(|b| matches!(b, b'}' | b')' | b']'))
            .count()
            .min(line.brackets.len());
        let leading = line.brackets[..leading]
            .iter()
            .take_while(|b| matches!(b, b'}' | b')' | b']'))
            .count();
        let mut indent = if placed_here {
            level
        } else if leading > 0 && line.start == Start::Code {
            let mut last = None;
            for _ in 0..leading {
                last = stack.pop().map(|o| o.indent);
            }
            last.unwrap_or(level)
        } else {
            stack.last().map_or(level, |o| o.indent + 1)
        };
        if line.start == Start::Code
            && leading == 0
            && !placed_here
            && !last_code.is_empty()
            && (continues(rest) || (casts && is_cast(rest)) || carries_on(last_code))
            && !stack.last().is_some_and(|o| o.inline)
        {
            indent += 1;
        }
        let skip = if line.start == Start::Code {
            leading
        } else {
            0
        };
        let brackets = &line.brackets[skip..];
        for (at, &b) in brackets.iter().enumerate() {
            if matches!(b, b'{' | b'(' | b'[') {
                // Only the last bracket of a line can end it.
                let ends_line = at + 1 == brackets.len() && opens(line.code);
                stack.push(Open {
                    indent,
                    inline: !ends_line,
                });
            } else {
                stack.pop();
            }
        }

        let blank = line.start == Start::Code && rest.trim().is_empty();
        if blank {
            if written_any {
                blank_owed = true;
            }
            continue;
        }

        if !first {
            if blank_owed && !opens(last_code) && !(line.start == Start::Code && leading > 0) {
                out.push('\n');
            }
            out.push('\n');
        }
        blank_owed = false;
        written_any = true;

        let body = if line.ends_in_literal {
            line.text
        } else {
            line.text.trim_end()
        };
        match line.start {
            Start::Literal => out.push_str(body),
            Start::Comment => {
                let (source, laid) = comment_anchor.unwrap_or((cols, indent * INDENT));
                if body.trim().is_empty() {
                    // An empty line of a comment is text of the comment.
                } else {
                    let at = laid + cols.saturating_sub(source);
                    out.extend(std::iter::repeat_n(' ', at));
                    out.push_str(&body[bytes.min(body.len())..]);
                }
            }
            Start::Code => {
                if !placed_here {
                    out.extend(std::iter::repeat_n(' ', indent * INDENT));
                    out.push_str(&body[bytes.min(body.len())..]);
                } else {
                    out.push_str(body);
                }
            }
        }

        if line.ends_in_comment {
            if line.start != Start::Comment {
                let laid = indent * INDENT;
                comment_anchor = Some((cols, laid));
            }
        } else {
            comment_anchor = None;
        }
        if !line.code.is_empty() {
            last_code = line.code;
        }
    }
    out
}

/// Whether a line whose code is `code` ends with an opening bracket.
fn opens(code: &str) -> bool {
    code.ends_with(['{', '(', '['])
}

#[cfg(test)]
mod tests {
    use super::lay_out;

    #[test]
    fn nesting_sets_the_indentation() {
        let laid = lay_out(
            "function f() {\nif (a) {\n  b()\n      }\n}",
            0,
            None,
            false,
        );
        assert_eq!(laid, "function f() {\n    if (a) {\n        b()\n    }\n}");
    }

    #[test]
    fn several_brackets_on_a_line_are_one_level() {
        let laid = lay_out("foo({\na: 1,\n})", 0, None, false);
        assert_eq!(laid, "foo({\n    a: 1,\n})");
    }

    #[test]
    fn a_template_literal_keeps_its_lines() {
        let text = "const a = `x {\n  y`\n    b()";
        assert_eq!(lay_out(text, 0, None, false), "const a = `x {\n  y`\nb()");
    }

    #[test]
    fn brackets_in_strings_comments_and_regexes_do_not_nest() {
        let text = "a(\"{\", '(', /[{]/) // {\n/* ( */ b()\nc = d / e /* { */\nf()";
        assert_eq!(lay_out(text, 0, None, false), text);
    }

    #[test]
    fn a_pipe_carries_on_the_line_above() {
        let laid = lay_out("return a\n|> f(%)\n|> g(%)\nh()", 1, None, false);
        assert_eq!(
            laid,
            "    return a\n        |> f(%)\n        |> g(%)\n    h()"
        );
    }

    #[test]
    fn a_binary_operator_or_a_union_member_carries_on_the_line_above() {
        let laid = lay_out("return a\n+ b\n- c\nf(-1)\n-x", 1, None, false);
        assert_eq!(
            laid,
            "    return a\n        + b\n        - c\n    f(-1)\n    -x"
        );
        let laid = lay_out("type T =\n| \"a\"\n| \"b\"", 0, None, false);
        assert_eq!(laid, "type T =\n    | \"a\"\n    | \"b\"");
    }

    #[test]
    fn a_line_carrying_on_inside_a_bracket_opened_mid_line_is_one_level_in() {
        let laid = lay_out("x = a && (b\n|| c\n|| d)\ny()", 0, None, false);
        assert_eq!(laid, "x = a && (b\n    || c\n    || d)\ny()");
        // A bracket that ends its line: the expression starts on the next.
        let laid = lay_out("f(\na\n+ b\n)", 0, None, false);
        assert_eq!(laid, "f(\n    a\n        + b\n)");
    }

    #[test]
    fn empty_lines_are_kept_once_and_not_after_an_opening_bracket() {
        let laid = lay_out("if (a) {\n\n  b()\n\n\n  c()\n\n}\n\n", 0, None, false);
        assert_eq!(laid, "if (a) {\n    b()\n\n    c()\n}");
    }

    #[test]
    fn a_placed_first_line_stands_for_its_level() {
        let laid = lay_out("{\n  a()\n        }", 2, Some(8), false);
        assert_eq!(laid, "{\n            a()\n        }");
    }

    #[test]
    fn a_block_comment_keeps_its_distance() {
        let laid = lay_out("  /* a\n     b */\nc()", 0, None, false);
        assert_eq!(laid, "/* a\n   b */\nc()");
    }

    #[test]
    fn a_regex_after_a_keyword_is_text() {
        let text = "return /[(]/\nb()";
        assert_eq!(lay_out(text, 0, None, false), text);
    }

    #[test]
    fn a_statement_under_an_if_is_one_level_in() {
        let laid = lay_out("if (a)\nb()\nc()", 0, None, false);
        assert_eq!(laid, "if (a)\n    b()\nc()");
    }
}
