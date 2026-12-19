//! Whether a `.js` file is an ECMAScript module or a classic script
//! (#1472): a module when its top level imports or exports, as Node tells
//! them apart, and a script otherwise.
//!
//! Here, and not in a parser crate, because the compiler and a worker's
//! thread both ask, and a worker links no parser (ARCHITECTURE.md rule 5).
//! So the question is answered by reading tokens, not by parsing: strings,
//! templates, comments and regular expressions are stepped over, brackets
//! are counted, and an `import` or `export` at the top level that is not a
//! member's name, `import(…)` or `import.meta` is a module's declaration.
//! The compiler's tests hold this to oxc's parse of the same sources.

use alloc::vec::Vec;

/// Whether `source`, a `.js` or `.mjs` file at `path`, is a module: an
/// `.mjs` file always, a `.js` file when [`has_module_syntax`].
#[must_use]
pub fn is_javascript_module(path: &str, source: &str) -> bool {
    path.ends_with(".mjs") || (path.ends_with(".js") && has_module_syntax(source))
}

/// Whether `source` has an `import` or `export` declaration at its top
/// level. A QML script's `.pragma` and `.import` lines are no such thing.
#[must_use]
pub fn has_module_syntax(source: &str) -> bool {
    if !source.contains("import") && !source.contains("export") {
        return false;
    }
    Scanner::new(source.as_bytes()).finds_declaration()
}

/// What the last token was, which decides whether a `/` divides or starts
/// a regular expression, and whether a name is a member's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    /// Nothing yet, or punctuation after which an expression starts.
    Operator,
    /// `.` or `?.`: the next name is a member's.
    Dot,
    /// A name, number, string, template or closing `)` or `]`: a `/` after
    /// it divides.
    Value,
}

struct Scanner<'a> {
    text: &'a [u8],
    at: usize,
    depth: usize,
    /// The depth each open template substitution `${` was opened at, so
    /// its `}` goes back to the template rather than closing a block.
    templates: Vec<usize>,
    last: Last,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a [u8]) -> Self {
        let at = if text.starts_with(b"#!") {
            line_end(text, 0)
        } else {
            0
        };
        Self {
            text,
            at,
            depth: 0,
            templates: Vec::new(),
            last: Last::Operator,
        }
    }

    fn peek(&self, ahead: usize) -> Option<u8> {
        self.text.get(self.at + ahead).copied()
    }

    fn finds_declaration(&mut self) -> bool {
        while let Some(byte) = self.peek(0) {
            match byte {
                b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c => self.at += 1,
                b'/' if self.peek(1) == Some(b'/') => self.at = line_end(self.text, self.at),
                b'/' if self.peek(1) == Some(b'*') => self.at = comment_end(self.text, self.at),
                b'/' if self.last == Last::Value => self.operator(1),
                b'/' => {
                    self.at = regex_end(self.text, self.at);
                    self.last = Last::Value;
                }
                b'\'' | b'"' => {
                    self.at = string_end(self.text, self.at);
                    self.last = Last::Value;
                }
                b'`' => {
                    self.at += 1;
                    self.template();
                }
                b'{' | b'(' | b'[' => {
                    self.depth += 1;
                    self.operator(1);
                }
                b'}' if self.templates.last() == Some(&self.depth) => {
                    self.templates.pop();
                    self.depth -= 1;
                    self.at += 1;
                    self.template();
                }
                b'}' => {
                    self.depth = self.depth.saturating_sub(1);
                    // A block's end, after which a `/` starts a regular
                    // expression far more often than an object is divided.
                    self.operator(1);
                }
                b')' | b']' => {
                    self.depth = self.depth.saturating_sub(1);
                    self.at += 1;
                    self.last = Last::Value;
                }
                b'.' if self.peek(1).is_some_and(|b| b.is_ascii_digit()) => self.number(),
                b'.' if self.peek(1) == Some(b'.') => self.operator(3),
                b'.' => {
                    self.at += 1;
                    self.last = Last::Dot;
                }
                b'?' if self.peek(1) == Some(b'.')
                    && !self.peek(2).is_some_and(|b| b.is_ascii_digit()) =>
                {
                    self.at += 2;
                    self.last = Last::Dot;
                }
                b'0'..=b'9' => self.number(),
                b'#' => {
                    // A private name, `#x`: a member's.
                    self.at += 1;
                    self.name();
                    self.last = Last::Value;
                }
                byte if starts_name(byte) => {
                    let member = self.last == Last::Dot;
                    let name = self.name();
                    if !member && self.depth == 0 && self.declares(name) {
                        return true;
                    }
                    self.last = if !member && precedes_expression(name) {
                        Last::Operator
                    } else {
                        Last::Value
                    };
                }
                // `a++ / 2`: the value is still what a `/` follows.
                b'+' | b'-' if self.peek(1) == Some(byte) => self.at += 2,
                _ => self.operator(1),
            }
        }
        false
    }

    fn operator(&mut self, width: usize) {
        self.at += width;
        self.last = Last::Operator;
    }

    fn number(&mut self) {
        let start = self.at;
        self.at += 1;
        let hex = matches!(self.text.get(start..start + 2), Some(b"0x" | b"0X"));
        while let Some(byte) = self.peek(0) {
            // `1e-7`: a sign belongs to a decimal number's exponent.
            let sign = matches!(byte, b'+' | b'-')
                && !hex
                && matches!(self.text[self.at - 1], b'e' | b'E');
            if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_') || sign {
                self.at += 1;
            } else {
                break;
            }
        }
        self.last = Last::Value;
    }

    fn name(&mut self) -> &'a [u8] {
        let start = self.at;
        while self.peek(0).is_some_and(continues_name) {
            self.at += 1;
        }
        &self.text[start..self.at]
    }

    /// Whether the name just read, at the top level and not a member's,
    /// declares an import or export.
    fn declares(&self, name: &[u8]) -> bool {
        match name {
            // A script may not name `export` but as a member, so at its top
            // level the word is an export's.
            b"export" => true,
            // `import(…)` and `import.meta` are expressions a script may
            // hold; any other `import` is a declaration.
            b"import" => !matches!(self.next_token(), Some(b'(' | b'.')),
            _ => false,
        }
    }

    /// The first byte after the current place that is not space or a
    /// comment.
    fn next_token(&self) -> Option<u8> {
        let mut at = self.at;
        loop {
            match self.text.get(at..)? {
                [b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c, ..] => at += 1,
                [b'/', b'/', ..] => at = line_end(self.text, at),
                [b'/', b'*', ..] => at = comment_end(self.text, at),
                [byte, ..] => return Some(*byte),
                [] => return None,
            }
        }
    }

    /// Steps through a template's text from just inside its opening `` ` ``
    /// or a substitution's closing `}`, to its end or its next `${`.
    fn template(&mut self) {
        while let Some(byte) = self.peek(0) {
            match byte {
                b'\\' => self.at += 2,
                b'`' => {
                    self.at += 1;
                    self.last = Last::Value;
                    return;
                }
                b'$' if self.peek(1) == Some(b'{') => {
                    self.at += 2;
                    self.depth += 1;
                    self.templates.push(self.depth);
                    self.last = Last::Operator;
                    return;
                }
                _ => self.at += 1,
            }
        }
        self.at = self.text.len();
    }
}

fn starts_name(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || matches!(byte, b'_' | b'$' | b'\\') || byte >= 0x80
}

fn continues_name(byte: u8) -> bool {
    starts_name(byte) || byte.is_ascii_digit()
}

/// Whether a `/` after the word `name` starts a regular expression: after
/// a keyword that an expression follows, it does.
fn precedes_expression(name: &[u8]) -> bool {
    matches!(
        name,
        b"return"
            | b"typeof"
            | b"instanceof"
            | b"in"
            | b"of"
            | b"new"
            | b"delete"
            | b"void"
            | b"throw"
            | b"case"
            | b"do"
            | b"else"
            | b"yield"
            | b"await"
    )
}

fn line_end(text: &[u8], from: usize) -> usize {
    text[from..]
        .iter()
        .position(|&b| b == b'\n' || b == b'\r')
        .map_or(text.len(), |n| from + n)
}

fn comment_end(text: &[u8], from: usize) -> usize {
    text[from + 2..]
        .windows(2)
        .position(|pair| pair == b"*/")
        .map_or(text.len(), |n| from + 2 + n + 2)
}

/// The end of the string literal opening at `from`. A string ends at its
/// line's end if it is not closed.
fn string_end(text: &[u8], from: usize) -> usize {
    let quote = text[from];
    let mut at = from + 1;
    while let Some(&byte) = text.get(at) {
        match byte {
            b'\\' => at += 2,
            b'\n' | b'\r' => return at,
            _ if byte == quote => return at + 1,
            _ => at += 1,
        }
    }
    text.len()
}

/// The end of the regular expression opening at `from`, its flags with it.
/// A `/` inside a class, `[…]`, does not end it.
fn regex_end(text: &[u8], from: usize) -> usize {
    let mut at = from + 1;
    let mut class = false;
    while let Some(&byte) = text.get(at) {
        match byte {
            b'\\' => at += 2,
            b'\n' | b'\r' => return at,
            b'[' => {
                class = true;
                at += 1;
            }
            b']' => {
                class = false;
                at += 1;
            }
            b'/' if !class => {
                at += 1;
                while text.get(at).is_some_and(|&b| continues_name(b)) {
                    at += 1;
                }
                return at;
            }
            _ => at += 1,
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::{has_module_syntax, is_javascript_module};

    #[test]
    fn a_top_level_import_or_export_makes_a_module() {
        for source in [
            "import { twice } from \"./helper.js\"\n",
            "import \"./side.js\";",
            "import * as m from './m.js'",
            "import def, { a } from './m.js'",
            "export function twice(x) { return x * 2 }",
            "export default 1",
            "export * from './m.js'",
            "export { a as b }",
            "const a = 1\nexport { a }",
            "#!/usr/bin/env node\nimport x from 'y'",
            "/* a */ import x from 'y'",
            "f(`${1}`)\nexport const x = 1",
            "if (a) { b() }\nexport const x = 1",
            "let r = /[/]import/g; export const x = r",
            "x = a / b / c\nexport const y = 1",
            "var x = i++ / 2; var s = '/'; export const y = x",
        ] {
            assert!(has_module_syntax(source), "{source:?}");
        }
    }

    #[test]
    fn import_or_export_named_elsewhere_leaves_a_script() {
        for source in [
            "var s = \"import x from 'y'\"",
            "var s = 'export default 1'",
            "// import x from 'y'\nvar a = 1",
            "/* export default 1 */ var a = 1",
            "var t = `import ${a} from 'b'`",
            "var t = `${`export ${1}`}`",
            "var r = /import x from/",
            "a.export = 1; a?.import(1)",
            "function f() { return import('./m.js') }",
            "import('./m.js').then(m => m)",
            "import /* why */ ('./m.js')",
            "const url = import.meta",
            "var o = { import: 1, export: 2 }",
            "class C { import() {} export() {} }",
            "function f() { var s = '}'; }",
            ".pragma library\n.import \"other.js\" as Other\nvar a = Other.export",
            "var s = 'unclosed\nvar t = 1",
        ] {
            assert!(!has_module_syntax(source), "{source:?}");
        }
    }

    #[test]
    fn an_mjs_file_is_a_module_and_only_a_js_file_is_read() {
        assert!(is_javascript_module("a.mjs", "var a = 1"));
        assert!(is_javascript_module("a.js", "export var a = 1"));
        assert!(!is_javascript_module("a.js", "var a = 1"));
        assert!(!is_javascript_module("a.ts", "export var a = 1"));
    }
}
