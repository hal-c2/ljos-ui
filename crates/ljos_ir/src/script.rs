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
//! tokens, not by parsing. Strings, templates, comments and regular
//! expressions are stepped over, and each bracket still open is kept with
//! what it opens: a block, an object, a class's body, a function's body, a
//! parameter list, a condition. That is what tells a `/` that divides from
//! one that starts a regular expression, a function's body from a block,
//! and so an `await` in a function from one at the top level. Each
//! bracket also says what an `await` in it is, as ECMA-262's `[Await]`
//! parameter does: an async function's parameters and a class's static
//! block make it an await expression of their own, any other function's
//! parameters and a class's fields a name. Where a line ends a statement,
//! as ECMA-262's automatic semicolons have it, the statement ends here
//! too. The compiler's tests hold this to oxc's unambiguous parse of the
//! same sources, broken ones too.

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
/// does for oxc. An `await` in a class's computed key, `[await k]() {}`, is
/// the top level's, and one in a method's body is not. Nor is one in an
/// async function's parameters, `async (a = await b) => a`, which is its
/// own (and an error); in another function's parameters, as in a class's
/// field, it is read as the top level's, as oxc reads it.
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

/// What the last token leaves the next one to be, which decides whether a
/// `/` divides or starts a regular expression, and what a `{` opens.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    /// A statement may start: at the start, after `;`, a block's `}`, the
    /// `)` of `if (…)`, `else` or a label. A `/` starts a regular
    /// expression and a `{` a block.
    Statement,
    /// An expression starts: after an operator, `(`, `,` or a keyword such
    /// as `return`. A `/` starts a regular expression and a `{` an object.
    Operator,
    /// `.` or `?.`: the next name is a member's.
    Dot,
    /// An expression may have ended: a name, a number, a string, a
    /// template or a closing `)` or `]`. A `/` after it divides.
    Value,
    /// The `}` of an arrow function's block body, which no operator may
    /// follow: on a later line anything but a `,` starts a new statement.
    ArrowBody,
}

/// What a bracket still open opens.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A block, or the file itself.
    Block,
    /// An object literal or pattern.
    Object,
    /// A class's body, whose computed keys are read where the class is,
    /// and whose `}` leaves `ends`.
    Class { ends: Last },
    /// A function's, a method's or an arrow function's body: an `await`
    /// in it is not the top level's.
    Function { ends: Last },
    /// A template's `${`.
    Template,
    /// `if (`, `for (`, `while (`, `switch (`, `catch (` or `with (`: a
    /// statement starts after its `)`.
    Condition,
    /// A function's or a method's parameter list, after which its body's
    /// `{` comes, and whose `}` leaves `ends`.
    Parameters { ends: Last },
    /// Any other `(`: a call or a group.
    Paren,
    /// `[`.
    Bracket,
}

/// What a bracket makes an `await` in it, outside every function's body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Await {
    /// What it is in the bracket around: a block, a group, an object, a
    /// parameter list of an arrow function that is not async.
    Inherits,
    /// An await expression of its own, never the top level's: an async
    /// function's or method's parameters, a class's static block.
    Own,
    /// A name, so that an `await` a name cannot be is the top level's: a
    /// parameter list of a function or a method that is not async, and a
    /// class's body, whose fields no `await` reaches.
    Name,
    /// The `(` of `async (`: an async arrow function's parameters, which
    /// are [`Await::Own`], when `=>` follows its `)`, else a call's
    /// arguments, which inherit. `pending` is whether an `await` read in it
    /// is the top level's if it is a call.
    AsyncOrCall { pending: bool },
    /// A class's computed key, `[await k]() {}`: read where the class is.
    Key,
}

struct Frame {
    kind: Kind,
    /// In an object or a class's body, whether a member's key is next, so
    /// that a name is a key and a `(` a method's parameters.
    key: bool,
    /// In an object or a class's body, whether the member whose key is
    /// next is async, `async m() {}`.
    async_key: bool,
    /// The `?` read in it whose `:` has not come yet.
    conditionals: u32,
    awaits: Await,
}

/// The token before the one being read, where it decides what a bracket
/// opens.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Prev<'a> {
    Other,
    /// `=>`.
    Arrow,
    /// The `)` of a parameter list, and what its function's `}` leaves.
    Parameters(Last),
    /// A name that is not a member's.
    Word(&'a [u8]),
}

/// An arrow function's body that is an expression, `x => await x`, while
/// it is read.
#[derive(Clone, Copy)]
struct Concise {
    /// The depth its `=>` is at. It ends at a `,` or `;` at that depth, at
    /// the end of the bracket it is in, or where a line ends its statement.
    depth: usize,
    /// How many `?` were open at that depth, so that the `:` of one opened
    /// before it, `c ? x => 1 : 2`, ends it.
    conditionals: u32,
}

/// A `function` or `class` read, until the bracket it opens comes.
#[derive(Clone, Copy)]
struct Head {
    depth: usize,
    /// What its body's `}` leaves: a declaration ends a statement, an
    /// expression's goes on (`function () {} / 2`).
    ends: Last,
    /// Whether it is `async function`.
    awaits: bool,
}

struct Scanner<'a> {
    text: &'a [u8],
    at: usize,
    /// What each bracket still open opens, the file itself first.
    frames: Vec<Frame>,
    concise: Vec<Concise>,
    /// `function`, `function*` or `function name`, until its `(`.
    function_head: Option<Head>,
    /// `class` and its heritage, until its body's `{`.
    class_head: Option<Head>,
    last: Last,
    prev: Prev<'a>,
    /// Whether a line ended since the last token.
    line_ended: bool,
    /// Whether an `await` read in `async (` was the top level's after all,
    /// the `(` being a call's.
    found: bool,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a [u8]) -> Self {
        let at = if text.starts_with(b"#!") {
            line_end(text, 0)
        } else {
            0
        };
        let frames = alloc::vec![Frame {
            kind: Kind::Block,
            key: false,
            async_key: false,
            conditionals: 0,
            awaits: Await::Inherits,
        }];
        Self {
            text,
            at,
            frames,
            concise: Vec::new(),
            function_head: None,
            class_head: None,
            last: Last::Statement,
            prev: Prev::Other,
            line_ended: false,
            found: false,
        }
    }

    fn peek(&self, ahead: usize) -> Option<u8> {
        self.text.get(self.at + ahead).copied()
    }

    /// How many brackets are open, the file itself counted: 1 at the top.
    fn depth(&self) -> usize {
        self.frames.len()
    }

    fn top(&mut self) -> &mut Frame {
        let last = self.frames.len() - 1;
        &mut self.frames[last]
    }

    fn finds_module_syntax(&mut self) -> bool {
        while let Some(byte) = self.peek(0) {
            if let Some((width, line)) = blank(self.text, self.at) {
                self.at += width;
                self.line_ended |= line;
                continue;
            }
            match byte {
                b'/' if self.peek(1) == Some(b'/') => self.at = line_end(self.text, self.at),
                b'/' if self.peek(1) == Some(b'*') => {
                    let end = comment_end(self.text, self.at);
                    self.line_ended |= has_line_terminator(&self.text[self.at..end]);
                    self.at = end;
                }
                _ => {
                    if self.token(byte) || self.found {
                        return true;
                    }
                    self.line_ended = false;
                }
            }
        }
        // An `async (` left open is a call's, as a parser that finds no
        // `=>` reads it.
        while self.close().is_some() {}
        self.found
    }

    /// Reads the token starting with `byte`, and says whether it is a
    /// module's.
    fn token(&mut self, byte: u8) -> bool {
        let prev = core::mem::replace(&mut self.prev, Prev::Other);
        let function_head = self.function_head.take();
        if self.line_ended && self.line_ends_statement(byte, prev) {
            self.end_statement();
        }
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
                let (kind, awaits) = if self.at_key() {
                    let top = self.top();
                    let awaits = core::mem::take(&mut top.async_key);
                    (Kind::Parameters { ends: Last::Value }, own_if(awaits))
                } else if let Some(head) = function_head
                    && head.depth == self.depth()
                {
                    (Kind::Parameters { ends: head.ends }, own_if(head.awaits))
                } else if matches!(
                    prev,
                    Prev::Word(b"if" | b"for" | b"while" | b"switch" | b"catch" | b"with")
                ) {
                    (Kind::Condition, Await::Inherits)
                } else if prev == Prev::Word(b"async") && !self.line_ended {
                    // `async⏎(` is a call: no line may part `async` from an
                    // arrow function's parameters.
                    (Kind::Paren, Await::AsyncOrCall { pending: false })
                } else {
                    (Kind::Paren, Await::Inherits)
                };
                self.open(kind);
                self.top().awaits = awaits;
                self.operator(1);
            }
            b'{' => self.open_brace(prev),
            b'[' => {
                let key = self.at_key() && matches!(self.top().kind, Kind::Class { .. });
                self.open(Kind::Bracket);
                if key {
                    self.top().awaits = Await::Key;
                }
                self.operator(1);
            }
            b'}' if self.top().kind == Kind::Template => {
                self.close();
                self.at += 1;
                self.template();
            }
            b'}' => {
                self.last = match self.close() {
                    Some(Kind::Object) => Last::Value,
                    Some(Kind::Function { ends } | Kind::Class { ends }) => ends,
                    _ => Last::Statement,
                };
                self.at += 1;
            }
            b')' | b']' => {
                self.last = match self.close() {
                    // `if (a) /b/.test(c)`: a statement, not a division.
                    Some(Kind::Condition) => Last::Statement,
                    Some(Kind::Parameters { ends }) => {
                        self.prev = Prev::Parameters(ends);
                        Last::Value
                    }
                    _ => Last::Value,
                };
                self.at += 1;
            }
            b',' | b';' => {
                self.end_concise(|_| true);
                let top = self.top();
                if matches!(
                    (byte, top.kind),
                    (b',', Kind::Object) | (b';', Kind::Class { .. })
                ) {
                    top.key = true;
                    top.async_key = false;
                }
                if byte == b';' {
                    self.at += 1;
                    self.last = Last::Statement;
                } else {
                    self.operator(1);
                }
            }
            b'=' if self.peek(1) == Some(b'>') => {
                self.operator(2);
                self.prev = Prev::Arrow;
                if self.next_token() != Some(b'{') {
                    let conditionals = self.top().conditionals;
                    self.concise.push(Concise {
                        depth: self.depth(),
                        conditionals,
                    });
                }
            }
            b'=' => {
                // A field's or a default's value, `x = 1`, is no key.
                let top = self.top();
                top.key = false;
                top.async_key = false;
                self.operator(1);
            }
            b':' => self.colon(),
            b'?' if self.peek(1) == Some(b'.')
                && !self.peek(2).is_some_and(|b| b.is_ascii_digit()) =>
            {
                self.at += 2;
                self.last = Last::Dot;
            }
            b'?' if self.peek(1) == Some(b'?') => self.operator(2),
            b'?' => {
                self.top().conditionals += 1;
                self.operator(1);
            }
            b'.' if self.peek(1).is_some_and(|b| b.is_ascii_digit()) => self.number(),
            b'.' if self.peek(1) == Some(b'.') => {
                // A spread, `{ ...rest }`, is no key.
                self.top().key = false;
                self.operator(3);
            }
            b'.' => {
                self.at += 1;
                self.last = Last::Dot;
            }
            b'*' => {
                // `function* g(`, `*g() {}`: still the function's head, or
                // still before a member's key.
                self.function_head = function_head;
                self.operator(1);
            }
            b'0'..=b'9' => self.number(),
            b'#' => {
                // A private name, `#x`: a member's, or a member's key.
                self.at += 1;
                self.at = word_end(self.text, self.at);
                self.last = Last::Value;
            }
            byte if starts_name(byte) => return self.word(prev, function_head),
            // `a++ / 2`: the value is still what a `/` follows.
            b'+' | b'-' if self.peek(1) == Some(byte) => self.at += 2,
            _ => self.operator(1),
        }
        false
    }

    /// Reads a name, and says whether it is a module's.
    fn word(&mut self, prev: Prev<'a>, function_head: Option<Head>) -> bool {
        let member = self.last == Last::Dot;
        let key = !member && self.at_key();
        let start = self.at;
        self.at = word_end(self.text, self.at);
        let name = &self.text[start..self.at];
        if member || key {
            if key {
                // `static {`: a class's static block.
                self.prev = Prev::Word(name);
                if name == b"async" && self.key_follows() {
                    self.top().async_key = true;
                }
            }
            self.last = Last::Value;
            return false;
        }
        if self.is_module_syntax(name, prev) {
            return true;
        }
        let ends = if self.last == Last::Statement {
            Last::Statement
        } else {
            Last::Value
        };
        let depth = self.depth();
        match name {
            b"function" => {
                self.function_head = Some(Head {
                    depth,
                    ends,
                    awaits: prev == Prev::Word(b"async"),
                });
            }
            b"class"
                if self
                    .next_token()
                    .is_some_and(|b| b == b'{' || starts_name(b)) =>
            {
                self.class_head = Some(Head {
                    depth,
                    ends,
                    awaits: false,
                });
            }
            // `async function f() {}` is a declaration as `function` is.
            b"async" if self.next_word_on_line() == Some(b"function") => {
                self.prev = Prev::Word(name);
                return false;
            }
            // `function f(`.
            _ => self.function_head = function_head,
        }
        // `for await (`: still the loop's condition.
        self.prev = Prev::Word(if name == b"await" && prev == Prev::Word(b"for") {
            b"for"
        } else {
            name
        });
        self.last = match name {
            b"else" | b"do" | b"try" | b"finally" => Last::Statement,
            name if precedes_expression(name) => Last::Operator,
            _ => Last::Value,
        };
        false
    }

    /// Reads a `{`.
    fn open_brace(&mut self, prev: Prev<'_>) {
        let (kind, awaits) = if let Some(head) = self.class_head
            && head.depth == self.depth()
        {
            self.class_head = None;
            (Kind::Class { ends: head.ends }, Await::Name)
        } else {
            match prev {
                Prev::Arrow => (
                    Kind::Function {
                        ends: Last::ArrowBody,
                    },
                    Await::Inherits,
                ),
                Prev::Parameters(ends) => (Kind::Function { ends }, Await::Inherits),
                // A static block is no function's body: a function's
                // parameters in it are the top level's, as oxc reads them.
                Prev::Word(b"static") if self.at_key() => (Kind::Block, Await::Own),
                _ if matches!(self.last, Last::Operator | Last::Dot) => {
                    (Kind::Object, Await::Inherits)
                }
                _ => (Kind::Block, Await::Inherits),
            }
        };
        self.open(kind);
        self.top().awaits = awaits;
        self.at += 1;
        self.last = if kind == Kind::Object {
            Last::Operator
        } else {
            Last::Statement
        };
    }

    /// Reads a `:`: a conditional's, a key's, a label's or a `case`'s.
    fn colon(&mut self) {
        self.at += 1;
        let top = self.top();
        if top.conditionals > 0 {
            top.conditionals -= 1;
            let open = top.conditionals;
            // `c ? x => 1 : 2`: the arrow's body ends with the `?`'s part.
            self.end_concise(|concise| concise.conditionals > open);
            self.last = Last::Operator;
        } else if top.kind == Kind::Object {
            top.key = false;
            top.async_key = false;
            self.last = Last::Operator;
        } else if matches!(top.kind, Kind::Block | Kind::Function { .. }) {
            self.last = Last::Statement;
        } else {
            self.last = Last::Operator;
        }
    }

    /// Whether the line that ended before `byte` ended the statement, as
    /// an automatic semicolon does: after a value, a token that cannot go
    /// on with the expression starts a new one (`f()⏎{`, `1⏎await g()`).
    fn line_ends_statement(&self, byte: u8, prev: Prev<'_>) -> bool {
        // A parameter list's `)` and a class's heritage go on to a body.
        if matches!(prev, Prev::Parameters(_))
            || self
                .class_head
                .is_some_and(|head| head.depth == self.depth())
        {
            return false;
        }
        match self.last {
            Last::Value => starts_statement(self.text, self.at),
            Last::ArrowBody => byte != b',',
            _ => false,
        }
    }

    fn end_statement(&mut self) {
        self.end_concise(|_| true);
        let top = self.top();
        if matches!(top.kind, Kind::Class { .. }) {
            top.key = true;
            top.async_key = false;
        }
        self.last = Last::Statement;
    }

    /// Ends the arrow functions' bodies at this depth that `ends` says.
    fn end_concise(&mut self, ends: impl Fn(&Concise) -> bool) {
        let depth = self.depth();
        while let Some(concise) = self.concise.last()
            && concise.depth == depth
            && ends(concise)
        {
            self.concise.pop();
        }
    }

    /// Whether a member's key is next, in an object or a class's body.
    fn at_key(&mut self) -> bool {
        let top = self.top();
        top.key && matches!(top.kind, Kind::Object | Kind::Class { .. })
    }

    fn open(&mut self, kind: Kind) {
        self.frames.push(Frame {
            kind,
            key: matches!(kind, Kind::Object | Kind::Class { .. }),
            async_key: false,
            conditionals: 0,
            awaits: Await::Inherits,
        });
    }

    /// Closes the innermost bracket, and what was open only inside it.
    fn close(&mut self) -> Option<Kind> {
        if self.frames.len() == 1 {
            return None;
        }
        let frame = self.frames.pop()?;
        let depth = self.depth();
        while self.concise.last().is_some_and(|c| c.depth > depth) {
            self.concise.pop();
        }
        if self.class_head.is_some_and(|head| head.depth > depth) {
            self.class_head = None;
        }
        // `async (a = await b)` with no `=>` after it is a call, and the
        // `await` is where the call is.
        if frame.awaits == (Await::AsyncOrCall { pending: true }) && !self.arrow_follows() {
            self.found |= self.awaits_at_top_level();
        }
        Some(frame.kind)
    }

    /// Whether the `)` being read is followed by `=>`. A line between them
    /// is an error, but still an arrow function's.
    fn arrow_follows(&self) -> bool {
        if self.peek(0) != Some(b')') {
            return false;
        }
        let (at, _) = self.skip(self.at + 1);
        self.text.get(at..at + 2) == Some(&b"=>"[..])
    }

    /// Whether an `await` read here, outside every function's body, is the
    /// top level's: whether the bracket nearest it that decides says so.
    /// In `async (`, which decides only at its `)`, it is left pending.
    fn awaits_at_top_level(&mut self) -> bool {
        let mut frames = self.frames.iter_mut().rev();
        while let Some(frame) = frames.next() {
            match frame.awaits {
                Await::Inherits => {}
                Await::Own => return false,
                Await::Name => return true,
                Await::AsyncOrCall { .. } => {
                    frame.awaits = Await::AsyncOrCall { pending: true };
                    return false;
                }
                // Past the class whose key it is.
                Await::Key => {
                    frames.next();
                }
            }
        }
        true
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

    /// Whether the name just read, not a member's or a key, is what only a
    /// module may hold.
    fn is_module_syntax(&mut self, name: &[u8], prev: Prev<'_>) -> bool {
        match name {
            // A script may not name `export` but as a member, so at its top
            // level the word is an export's.
            b"export" => self.depth() == 1,
            b"import" => match self.next_token() {
                // `import(…)` is an expression a script may hold.
                Some(b'(') => false,
                // `import.meta` is a module's wherever it is; `import.source(…)`
                // and `import.defer(…)` are calls a script may make.
                Some(b'.') => {
                    let (dot, _) = self.skip(self.at);
                    let (at, _) = self.skip(dot + 1);
                    self.text.get(at..word_end(self.text, at)) == Some(&b"meta"[..])
                }
                // Any other `import` at the top level is a declaration.
                _ => self.depth() == 1,
            },
            b"await" => {
                self.at_top_level()
                    && (prev == Prev::Word(b"for") || self.awaits())
                    && self.awaits_at_top_level()
            }
            _ => false,
        }
    }

    /// Whether the place read is outside every function's body, where only
    /// a module may await. A class's body is not a function's: its computed
    /// keys are read where the class is.
    fn at_top_level(&self) -> bool {
        self.concise.is_empty()
            && !self
                .frames
                .iter()
                .any(|frame| matches!(frame.kind, Kind::Function { .. }))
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
            [byte, ..] if starts_name(*byte) => !matches!(
                &self.text[at..word_end(self.text, at)],
                b"of" | b"using" | b"in" | b"instanceof"
            ),
            _ => false,
        }
    }

    /// Whether a member's key comes next on this line, so that the `async`
    /// just read is a modifier and not itself the key (`async() {}`,
    /// `async: 1`).
    fn key_follows(&self) -> bool {
        let (at, line_ended) = self.skip(self.at);
        !line_ended
            && self.text.get(at).is_some_and(|&b| {
                starts_name(b)
                    || matches!(b, b'[' | b'*' | b'#' | b'\'' | b'"' | b'.' | b'0'..=b'9')
            })
    }

    /// The name that comes next on this line, if one does.
    fn next_word_on_line(&self) -> Option<&'a [u8]> {
        let (at, line_ended) = self.skip(self.at);
        let text = self.text;
        (!line_ended && text.get(at).is_some_and(|&b| starts_name(b)))
            .then(|| &text[at..word_end(text, at)])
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
            if let Some((width, line)) = blank(self.text, at) {
                at += width;
                line_ended |= line;
                continue;
            }
            match self.text.get(at..).unwrap_or_default() {
                [b'/', b'/', ..] => at = line_end(self.text, at),
                [b'/', b'*', ..] => {
                    let end = comment_end(self.text, at);
                    line_ended |= has_line_terminator(&self.text[at..end]);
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
                    self.open(Kind::Template);
                    self.last = Last::Operator;
                    return;
                }
                _ => self.at += 1,
            }
        }
        self.at = self.text.len();
    }
}

/// Whether the token at `at`, after a value on an earlier line, cannot go
/// on with that value's expression, so that the line's end ended its
/// statement. A name or a literal cannot (`in`, `instanceof` and `of`
/// can), nor can `{`, `!`, `~`, `++`, `--`, `#` or `@`; an operator, `(`,
/// `[`, `.`, a template and a `/` can.
fn starts_statement(text: &[u8], at: usize) -> bool {
    match text.get(at..).unwrap_or_default() {
        [b'+', b'+', ..] | [b'-', b'-', ..] => true,
        [b'!', b'=', ..] => false,
        [
            b'0'..=b'9' | b'\'' | b'"' | b'{' | b'!' | b'~' | b'#' | b'@',
            ..,
        ]
        | [b'.', b'0'..=b'9', ..] => true,
        [byte, ..] if starts_name(*byte) => {
            !matches!(&text[at..word_end(text, at)], b"in" | b"instanceof" | b"of")
        }
        _ => false,
    }
}

/// What a parameter list makes an `await` in it: an async function's own
/// await expression, or another function's name.
fn own_if(awaits: bool) -> Await {
    if awaits { Await::Own } else { Await::Name }
}

fn starts_name(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || matches!(byte, b'_' | b'$' | b'\\') || byte >= 0x80
}

/// Where the name or the word that goes on at `from` ends: at the first
/// byte that is neither a name's nor a number's, or at a space or a line
/// terminator beyond ASCII.
fn word_end(text: &[u8], from: usize) -> usize {
    let mut at = from;
    while let Some(&byte) = text.get(at) {
        if byte >= 0x80 {
            if blank(text, at).is_some() {
                break;
            }
            at += char_at(text, at).map_or(1, char::len_utf8);
        } else if starts_name(byte) || byte.is_ascii_digit() {
            at += 1;
        } else {
            break;
        }
    }
    at
}

/// The width of the space or the line terminator at `at`, if one is
/// there, and whether it is a line terminator. ECMA-262's spaces are
/// Unicode's (`Zs`) and U+FEFF; its line terminators are LF, CR, U+2028
/// and U+2029.
fn blank(text: &[u8], at: usize) -> Option<(usize, bool)> {
    match *text.get(at)? {
        b' ' | b'\t' | 0x0b | 0x0c => Some((1, false)),
        b'\n' | b'\r' => Some((1, true)),
        0x80.. => {
            let c = char_at(text, at)?;
            match c {
                '\u{2028}' | '\u{2029}' => Some((c.len_utf8(), true)),
                '\u{a0}'
                | '\u{feff}'
                | '\u{1680}'
                | '\u{2000}'..='\u{200a}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}' => Some((c.len_utf8(), false)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The character starting at `at`, when one does.
fn char_at(text: &[u8], at: usize) -> Option<char> {
    let width = match *text.get(at)? {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0.. => 4,
        _ => return None,
    };
    core::str::from_utf8(text.get(at..at + width)?)
        .ok()?
        .chars()
        .next()
}

/// Whether `bytes` hold a line terminator: LF, CR, U+2028 or U+2029.
fn has_line_terminator(bytes: &[u8]) -> bool {
    (0..bytes.len()).any(|at| is_line_terminator(bytes, at))
}

fn is_line_terminator(text: &[u8], at: usize) -> bool {
    matches!(
        text.get(at..).unwrap_or_default(),
        [b'\n' | b'\r', ..] | [0xe2, 0x80, 0xa8 | 0xa9, ..]
    )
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
            | b"yield"
            | b"await"
            | b"extends"
            | b"var"
            | b"let"
            | b"const"
    )
}

/// Where the line that `from` is on ends: at its line terminator, which is
/// left to be read.
fn line_end(text: &[u8], from: usize) -> usize {
    (from..text.len())
        .find(|&at| is_line_terminator(text, at))
        .unwrap_or(text.len())
}

fn comment_end(text: &[u8], from: usize) -> usize {
    text[from + 2..]
        .windows(2)
        .position(|pair| pair == b"*/")
        .map_or(text.len(), |n| from + 2 + n + 2)
}

/// The end of the string literal opening at `from`. A string ends at its
/// line's end if it is not closed; U+2028 and U+2029 are a string's own.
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
/// A `/` inside a class, `[…]`, does not end it, and a line terminator
/// does.
fn regex_end(text: &[u8], from: usize) -> usize {
    let mut at = from + 1;
    let mut class = false;
    while let Some(&byte) = text.get(at) {
        match byte {
            b'\\' => at += 2,
            _ if is_line_terminator(text, at) => return at,
            b'[' => {
                class = true;
                at += 1;
            }
            b']' => {
                class = false;
                at += 1;
            }
            b'/' if !class => return word_end(text, at + 1),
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
            "if (a) /}/.test(b)\nexport const x = 1",
            "var f = function () {} / 2\nexport const x = 1",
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
            "if (a) /{/.test(b)\nvar x = 1",
            "while (a) /export {}/.exec(b)",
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
        for source in [
            "var m = { import: { metadata: 1 } }",
            // A `/` after the `)` of `if (…)` starts a regular expression.
            "function read() { if (true) /import.meta/.test(\"\") }\nvar count = 2",
        ] {
            assert!(!has_module_syntax(source), "{source:?}");
        }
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
            // A call's `)` is no parameter list: the `{` opens a block.
            "function init() {}\ninit()\n{ await Promise.resolve(1) }",
            // A line ends an arrow function's body where it ends the
            // statement.
            "const f = async () => 1\n{ await Promise.resolve(1) }",
            "const f = () => function() {}\nawait Promise.resolve(1)",
            "const f = () => {}\nawait f()",
            "const f = c ? x => 1 : await g()",
            // A computed key is read where its class is.
            "class C { [await Promise.resolve(\"x\")]() {} }",
            "const o = { [await k]: 1 }",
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
            "const f = async x => g(x)\n  .then(async y => await y)",
            "const f = async () => function () {}\n(await g())",
            "p.then(async () => { await x })",
            "var o = { async m() { await this.n() } }",
            "var o = c ? 1 : { async m() { await this.n() } }",
            "class C { async m() { await this.n() } }",
            "class C { async [k]() { await this.n() } }",
            "class C { static async m() { await this.n() } }",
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
            "function read() { if (true) /await foo/.test(\"\") }\nvar count = 2",
        ] {
            assert!(!has_module_syntax(source), "{source:?}");
        }
    }

    #[test]
    fn an_await_in_an_async_functions_parameters_is_its_own() {
        for source in [
            "const f = async (a = await b) => a",
            "const f = async ({ a = await b }) => a",
            "const f = async ({ [await k]: a }) => a",
            "const f = async (...[a = await b]) => a",
            "const f = async (a = (b = await c) => b) => a",
            "const f = async (a = class { [await k] = 1 }) => a",
            "const f = async await => 1",
            "async function f(a = await b) {}",
            "async function* g([a = await b]) {}",
            "var o = { async m(a = await b) {} }",
            "var o = { async *[k]({ a = await b }) {} }",
            "class C { static async #m(...[a = await b]) {} }",
            "class C { static { async (a = await b) => a } }",
            "class C { static { (a = await b) => a } }",
        ] {
            assert!(!has_module_syntax(source), "{source:?}");
        }
        for source in [
            // A call's arguments, and a function's parameters that is not
            // async, are read where they are, as oxc reads them.
            "var async = f; async(a = await b)",
            "var async = f; async\n(a = await b) => a",
            "var async = f; async(a = await b",
            "var o = { async: f }; o.async(a = await b)",
            "var o = { async(a = await b) {} }",
            "function f(a = await b) {}",
            "const f = (a = await b) => a",
            "var o = { set x(a = await b) {} }",
            "const f = async (a = function (b = await c) {}) => a",
            "const f = async (a = class { x = await y }) => a",
            "class C { static { function f(a = await b) {} } }",
        ] {
            assert!(has_module_syntax(source), "{source:?}");
        }
    }

    #[test]
    fn unicode_line_terminators_and_spaces_part_tokens() {
        for source in [
            // U+2028 and U+2029 end a line, as LF does.
            "var await = 1; await \u{2028} f()",
            "var await = 1; await\u{2029}f()",
            "var await = 1; await /* \u{2028} */ f()",
            "var await = 1; await // a comment\u{2028}f()",
            // U+00A0 and U+FEFF are spaces, not a name's.
            "var await = 1; await\u{a0}+ 1",
            "\u{feff}var await = 1; await\u{feff}- 1",
        ] {
            assert!(!has_module_syntax(source), "{source:?}");
        }
        for source in [
            "const f = async () => 1\u{2028}await f()",
            "var a = 1;\u{a0}await\u{a0}f()",
            "// a comment\u{2029}export const x = 1",
        ] {
            assert!(has_module_syntax(source), "{source:?}");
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
