//! Whether a `.js` file is an ECMAScript module or a classic script
//! (#1472): a module when it is written with what only a module may hold,
//! and a script otherwise. That is an `import` or `export` declaration,
//! `import.meta` anywhere, or an `await` at the top level: ECMA-262 makes
//! each of them an error in a Script, which is how Node and oxc's
//! unambiguous source type tell the two apart.
//!
//! Here, and not in a parser crate, because the compiler, a worker's
//! thread and the web's compiler all ask, and a worker links no parser
//! (ARCHITECTURE.md rule 5). So the question is answered by reading
//! tokens, not by parsing: strings, templates, comments and regular
//! expressions are stepped over, brackets are counted, and what each one
//! opens is kept, so that an `await` in a function's body is told from one
//! at the top level. The compiler's tests hold this to oxc's unambiguous
//! parse of the same sources.

use alloc::vec::Vec;

/// Whether `source`, a `.js` or `.mjs` file at `path`, is a module: an
/// `.mjs` file always, a `.js` file when [`has_module_syntax`].
#[must_use]
pub fn is_javascript_module(path: &str, source: &str) -> bool {
    path.ends_with(".mjs") || (path.ends_with(".js") && has_module_syntax(source))
}

/// Whether `source` holds what only a module may: an `import` or `export`
/// declaration at its top level, `import.meta`, or an `await` at its top
/// level. A QML script's `.pragma` and `.import` lines are no such thing.
///
/// An `await` counts when what follows it on its line is a name, a number
/// or a string, `await load()`, or when it is `for await`. Followed by
/// anything else (`await (x)`, `await [0]`, a line's end) it is also a
/// script's identifier `await`, and the rest of the file decides, as it
/// does for oxc.
#[must_use]
pub fn has_module_syntax(source: &str) -> bool {
    if !["import", "export", "await"]
        .iter()
        .any(|word| source.contains(word))
    {
        return false;
    }
    Scanner::new(source.as_bytes()).finds_module_syntax()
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

/// What a bracket still open opens.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    /// `if (`, `for (`, `while (`, `switch (`, `catch (` or `with (`: a
    /// `{` after its `)` opens a block.
    Condition,
    /// Any other `(`: a parameter list when a `{` follows its `)`, a call
    /// or a group otherwise (a call followed by a `{` is no statement).
    Paren,
    /// A function's or a class's body: an `await` in it is not the top
    /// level's.
    Function,
    /// A block, an object, an array or a template's `${`.
    Other,
}

/// The token before the one being read, where it decides what a bracket
/// opens.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Prev<'a> {
    Other,
    /// `=>`.
    Arrow,
    /// The `)` closing an [`Open::Paren`].
    Parameters,
    /// A name that is not a member's.
    Word(&'a [u8]),
}

struct Scanner<'a> {
    text: &'a [u8],
    at: usize,
    /// What each bracket still open opens, the outermost first.
    opens: Vec<Open>,
    /// The depth each open template substitution `${` was opened at, so
    /// its `}` goes back to the template rather than closing a block.
    templates: Vec<usize>,
    /// The depth of each arrow function's body that is an expression, `x
    /// => await x`, while it is read. It ends at a `,` or `;` at that
    /// depth, at the end of the bracket it is in, or where a new statement
    /// starts on a later line.
    concise: Vec<usize>,
    /// The depth `class` was read at, until its body's `{`.
    class_head: Option<usize>,
    last: Last,
    prev: Prev<'a>,
    /// Where the last token ended, to tell whether a line ended since.
    token_end: usize,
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
            opens: Vec::new(),
            templates: Vec::new(),
            concise: Vec::new(),
            class_head: None,
            last: Last::Operator,
            prev: Prev::Other,
            token_end: at,
        }
    }

    fn peek(&self, ahead: usize) -> Option<u8> {
        self.text.get(self.at + ahead).copied()
    }

    fn depth(&self) -> usize {
        self.opens.len()
    }

    fn finds_module_syntax(&mut self) -> bool {
        while let Some(byte) = self.peek(0) {
            match byte {
                b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c => self.at += 1,
                b'/' if self.peek(1) == Some(b'/') => self.at = line_end(self.text, self.at),
                b'/' if self.peek(1) == Some(b'*') => self.at = comment_end(self.text, self.at),
                _ => {
                    if self.token(byte) {
                        return true;
                    }
                    self.token_end = self.at;
                }
            }
        }
        false
    }

    /// Reads the token starting with `byte`, and says whether it is a
    /// module's.
    fn token(&mut self, byte: u8) -> bool {
        let prev = core::mem::replace(&mut self.prev, Prev::Other);
        match byte {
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
            b'(' => {
                let condition = matches!(
                    prev,
                    Prev::Word(b"if" | b"for" | b"while" | b"switch" | b"catch" | b"with")
                );
                self.opens.push(if condition {
                    Open::Condition
                } else {
                    Open::Paren
                });
                self.operator(1);
            }
            b'{' => {
                let class = self.class_head == Some(self.depth());
                if class {
                    self.class_head = None;
                }
                let function = class || matches!(prev, Prev::Arrow | Prev::Parameters);
                self.opens.push(if function {
                    Open::Function
                } else {
                    Open::Other
                });
                self.operator(1);
            }
            b'[' => {
                self.opens.push(Open::Other);
                self.operator(1);
            }
            b'}' if self.templates.last() == Some(&self.depth()) => {
                self.templates.pop();
                self.close();
                self.at += 1;
                self.template();
            }
            b'}' => {
                self.close();
                // A block's end, after which a `/` starts a regular
                // expression far more often than an object is divided.
                self.operator(1);
            }
            b')' | b']' => {
                if self.close() == Some(Open::Paren) && byte == b')' {
                    self.prev = Prev::Parameters;
                }
                self.at += 1;
                self.last = Last::Value;
            }
            b',' | b';' => {
                let depth = self.depth();
                while self.concise.last() == Some(&depth) {
                    self.concise.pop();
                }
                self.operator(1);
            }
            b'=' if self.peek(1) == Some(b'>') => {
                self.operator(2);
                self.prev = Prev::Arrow;
                if self.next_token() != Some(b'{') {
                    self.concise.push(self.depth());
                }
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
                let line_ended = self.text[self.token_end..self.at]
                    .iter()
                    .any(|&b| b == b'\n' || b == b'\r');
                let name = self.name();
                if !member {
                    if line_ended && self.last == Last::Value && !continues_expression(name) {
                        // `async () => 1⏎await f()`: no expression goes on
                        // with a name after a value, so the line's end
                        // ended the arrow's body.
                        let depth = self.depth();
                        while self.concise.last() == Some(&depth) {
                            self.concise.pop();
                        }
                    }
                    if self.is_module_syntax(name, prev) {
                        return true;
                    }
                    if name == b"class"
                        && self
                            .next_token()
                            .is_some_and(|b| b == b'{' || starts_name(b))
                    {
                        self.class_head = Some(self.depth());
                    }
                    self.prev = Prev::Word(name);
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
        false
    }

    /// Closes the innermost bracket, and what was open only inside it.
    fn close(&mut self) -> Option<Open> {
        let open = self.opens.pop();
        let depth = self.depth();
        while self.concise.last().is_some_and(|&at| at > depth) {
            self.concise.pop();
        }
        if self.class_head.is_some_and(|at| at > depth) {
            self.class_head = None;
        }
        open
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

    /// Whether the name just read, not a member's, is what only a module
    /// may hold.
    fn is_module_syntax(&self, name: &[u8], prev: Prev<'_>) -> bool {
        match name {
            // A script may not name `export` but as a member, so at its top
            // level the word is an export's.
            b"export" => self.depth() == 0,
            b"import" => match self.next_token() {
                // `import(…)` is an expression a script may hold.
                Some(b'(') => false,
                // `import.meta` is a module's wherever it is; `import.source(…)`
                // and `import.defer(…)` are calls a script may make.
                Some(b'.') => {
                    let (dot, _) = self.skip(self.at);
                    let (at, _) = self.skip(dot + 1);
                    self.text.get(at..at + 4) == Some(b"meta")
                        && !self.text.get(at + 4).copied().is_some_and(continues_name)
                }
                // Any other `import` at the top level is a declaration.
                _ => self.depth() == 0,
            },
            b"await" => self.at_top_level() && (prev == Prev::Word(b"for") || self.awaits()),
            _ => false,
        }
    }

    /// Whether the place read is outside every function's and class's
    /// body, where only a module may await.
    fn at_top_level(&self) -> bool {
        self.concise.is_empty() && !self.opens.contains(&Open::Function)
    }

    /// Whether the `await` just read is an await expression and not a
    /// script's identifier `await`: what follows it on its line is a
    /// name, a number or a string, as oxc tells (`is_unambiguous_await`).
    /// `of` and `using` are left out (`for (await of x)`, `await using`),
    /// and so are `in` and `instanceof`, which an identifier goes on with.
    fn awaits(&self) -> bool {
        let (at, line_ended) = self.skip(self.at);
        if line_ended {
            return false;
        }
        match self.text.get(at..).unwrap_or_default() {
            [b'0'..=b'9' | b'\'' | b'"', ..] | [b'.', b'0'..=b'9', ..] => true,
            [byte, ..] if starts_name(*byte) => {
                let end = self.text[at..]
                    .iter()
                    .position(|&b| !continues_name(b))
                    .map_or(self.text.len(), |n| at + n);
                !matches!(
                    &self.text[at..end],
                    b"of" | b"using" | b"in" | b"instanceof"
                )
            }
            _ => false,
        }
    }

    /// The first byte after the current place that is not space or a
    /// comment.
    fn next_token(&self) -> Option<u8> {
        self.text.get(self.skip(self.at).0).copied()
    }

    /// Where the first token at or after `from` starts, past space and
    /// comments, and whether a line ends before it.
    fn skip(&self, from: usize) -> (usize, bool) {
        let mut at = from;
        let mut line_ended = false;
        loop {
            match self.text.get(at..).unwrap_or_default() {
                [b'\n' | b'\r', ..] => {
                    line_ended = true;
                    at += 1;
                }
                [b' ' | b'\t' | 0x0b | 0x0c, ..] => at += 1,
                [b'/', b'/', ..] => at = line_end(self.text, at),
                [b'/', b'*', ..] => {
                    let end = comment_end(self.text, at);
                    line_ended |= self.text[at..end].iter().any(|&b| b == b'\n' || b == b'\r');
                    at = end;
                }
                _ => return (at, line_ended),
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
                    self.opens.push(Open::Other);
                    self.templates.push(self.depth());
                    self.last = Last::Operator;
                    return;
                }
                _ => self.at += 1,
            }
        }
        self.at = self.text.len();
    }
}

/// Whether an expression goes on with the name `name` after a value on an
/// earlier line, so that the line's end ended no statement.
fn continues_expression(name: &[u8]) -> bool {
    matches!(name, b"in" | b"instanceof")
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
            "import.source('./m.js')",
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
    fn import_meta_anywhere_makes_a_module() {
        for source in [
            "const url = import.meta",
            "const parts = import.meta.glob(\"./parts/*.js\")",
            "function here() { return import.meta.url }",
            "var u = new URL('a.png', import /* x */ . meta.url)",
        ] {
            assert!(has_module_syntax(source), "{source:?}");
        }
        assert!(!has_module_syntax("var m = { import: { metadata: 1 } }"));
    }

    #[test]
    fn an_await_at_the_top_level_makes_a_module() {
        for source in [
            "const data = await load()",
            "await import('./m.js')",
            "await 1",
            "await 'x'",
            "if (ready) { await settle() }",
            "try { await g() } catch (e) { await h() }",
            "f(await g())",
            "const a = { b: await c }",
            "const t = `${await f()}`",
            "async function f() {}\nawait f()",
            "const f = async () => 1\nawait f()",
            "const f = async x => x, y = await f(1)",
            "for await (const x of xs) {}",
            "class C {}\nawait C.load()",
        ] {
            assert!(has_module_syntax(source), "{source:?}");
        }
    }

    #[test]
    fn an_await_in_a_function_or_as_a_name_leaves_a_script() {
        for source in [
            "async function f() { await g() }",
            "const f = async () => await g()",
            "const f = async x =>\n  await g(x)",
            "const f = async x => await g(x), y = 1",
            "p.then(async () => { await x })",
            "var o = { async m() { await this.n() } }",
            "class C { async m() { await this.n() } }",
            "class C extends D { async m() { for await (const x of y) {} } }",
            "async function* g() { yield await x }",
            "x.await(1)",
            "var o = { await: 1 }",
            "var await = 1; await + 1",
            "await(1)",
            "await [0]",
            "await\nf()",
            "await in o",
            "var s = 'await x'",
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
