//! QML syntax for Ljós and qml-solid.
//!
//! The grammar lives in the vendored fork of `oxc_parser` (`vendor/oxc_parser`,
//! see `vendor/FORK.md`): QML mode needs the parser's crate-private cursor and
//! lexer, so it cannot sit on oxc's public API. This crate is the stable face
//! of that fork. Callers name `ljos_syntax::ast::LjosDocument`, not the fork's
//! module path, so a rebase or a rename of the fork touches only this crate.
//!
//! # Error recovery
//!
//! One typo does not fail the whole file. [`parse`] always returns a
//! [`Parsed`] whose `document` holds everything that did parse, and whose
//! `diagnostics` hold one entry per problem, sorted by position.
//!
//! - The unit of recovery is an object member (binding, property, signal,
//!   handler, function, enum, inline component, nested object) and, in the
//!   header, an import or a pragma. A unit that fails is **omitted** from the
//!   tree, with no placeholder node, so consumers need not know about errors.
//!   Errors inside an embedded JavaScript expression or block belong to the
//!   member that contains them.
//! - After a failure the parser skips to a synchronisation point: past a `;`,
//!   or up to a `}` that closes the enclosing object, or up to a name on a new
//!   line that starts a member (`name:`, `Type {`, `a.b`, `property x`,
//!   `function`, `enum`). Brackets opened by the broken member are skipped as
//!   a group. If they are never closed, a member starting no deeper than the
//!   broken one on a later line ends the skip. An import or pragma is skipped
//!   to the end of its line.
//! - Every recovery consumes at least one token, so parsing terminates.
//! - A diagnostic is placed where the parser noticed the problem, which for an
//!   unclosed bracket can be a later line than the cause.
//! - An object that reaches the end of the file unclosed keeps its members and
//!   reports the missing `}` once per place.
//! - A root object that lost its `{` keeps its members. A second root object
//!   is an error but the first is kept.
//! - [`Parsed::panicked`] is set only when no root object could be started
//!   (its type name is missing). The document then has the header and an
//!   empty root whose type name is `""`. A file of components
//!   ([`ast::LjosDocument::rootless`]) has such a root too, holding them, and
//!   is not panicked.
//!
//! # TC39's imports
//!
//! A `.ljos` file's `import { a } from "./m.lts"` and `import * as M from …`
//! are kept as written in `module_imports`. Each that brings a script, or a
//! directory under a name, is also added to `imports` in QML's form, marked
//! `lowered` (see `imports.rs`), so what reads a file's scripts reads these
//! too; a printer leaves the lowered ones out.
//!
//! [`Parsed::is_ok`] is still the test for a clean file. Code that must not
//! act on a damaged file (the compiler) keeps checking it; code that wants the
//! best partial tree (hot reload, an editor) reads `document` and shows the
//! diagnostics.
//!
//! # `match` and `is`
//!
//! A QML file's scripts, and an `.lts` module, may use TC39's `match` and
//! `is` (docs/DIALECT.md §4.18). The fork reads them as text edits, and
//! [`desugar`] applies them: plain TypeScript, line for line, with a
//! [`SpanMap`] back to the text as written. [`parse`] gives the tree of the
//! desugared document with every span mapped back, so a tool that slices
//! the source by span reads and writes the syntax as written, and a tool
//! that walks the tree sees only TypeScript. [`parse_lowered`] keeps the
//! desugared text and its spans, for the compiler, which reads that text.
//!
//! # `a < b > (c)`
//!
//! QML's JavaScript compares there, and TypeScript calls `a<b>`. A document
//! whose scripts are QML's ([`Scripts::Qml`]) reads the comparison, and its
//! lowered text has it in parentheses, `(a < b) > (c)`, so a script cut out
//! of that text and read as TypeScript is the same script. The tree has a
//! `ParenthesizedExpression` there whose span is the comparison's own.
//! [`for_typescript`] writes the parentheses into a file that becomes a
//! typed one.
//!
//! # Doc comments
//!
//! A `///` comment before a declaration describes it (docs/DIALECT.md
//! §4.26). It stays a comment in [`Parsed::comments`]; [`docs::doc_comments`]
//! says which declaration each describes, reading the comments beside the
//! tree, so the grammar has no part in it.
//!
//! # What a file names
//!
//! [`code`] gives a file's code apart from its comments and strings, for
//! what asks which names a file has and not where they are.
//!
//! # Trees and arenas
//!
//! Every binding value, handler and function in the tree is an ordinary Oxc
//! JavaScript node allocated in the caller's [`Allocator`], with spans that are
//! byte offsets into the QML source. A document cannot outlive its arena; the
//! front end lowers it to an owned IR and drops the arena (ARCHITECTURE.md §5).

use std::fmt;

pub use oxc_allocator::{Allocator, ArenaBox, ArenaVec};
pub use oxc_ast::ast::Comment;
pub use oxc_span::{GetSpan, SourceType, Span};

/// Oxc's JavaScript AST, which every embedded expression, statement and
/// function is.
pub use oxc_ast::ast as js;
/// The QML tree: pragmas, imports and objects.
pub use oxc_parser::qml::ast;

use oxc_diagnostics::OxcDiagnostic;
use oxc_parser::Parser;

pub mod code;
pub mod docs;
mod globals;
mod imports;
mod literals;
mod pragmas;
mod sugar;
mod text;

pub use globals::JS_GLOBALS;
pub use literals::multiline_literals;
pub use pragmas::{pragma_says, pragma_sets, translator};
pub use sugar::{
    Desugared, Lowered, SpanMap, desugar, for_typescript, parse_lowered, parse_lowered_as,
};
pub use text::{JSStr, JsText, key_name};

/// What [`parse`] gives back.
#[derive(Debug)]
pub struct Parsed<'a> {
    /// Everything that parsed, also when `diagnostics` is not empty: members
    /// that failed are left out (see the crate docs). Only when
    /// [`panicked`](Self::panicked) is set is the root object missing.
    pub document: ast::LjosDocument<'a>,
    pub comments: ArenaVec<'a, Comment>,
    /// Empty when the file is valid QML.
    pub diagnostics: Vec<Diagnostic>,
    /// The parser could not recover and stopped early: the file has no root
    /// object with a type name. Ordinary syntax errors do not set this.
    pub panicked: bool,
}

impl Parsed<'_> {
    pub fn is_ok(&self) -> bool {
        self.diagnostics.is_empty() && !self.panicked
    }
}

/// Parses a `.qml` document.
///
/// Embedded JavaScript is parsed as TypeScript so that QML's type annotations
/// on function parameters and return types are accepted. What TypeScript
/// would read as type arguments compares all the same, as in QML.
///
/// Where the document uses `match` or `is`, the tree is of the desugared
/// text, with every span mapped back to `source` (see the crate docs).
///
/// Its scripts are read as Qt reads QML's: see [`parse_as`] for a `.ljos`
/// file's.
pub fn parse<'a>(allocator: &'a Allocator, source: &'a str) -> Parsed<'a> {
    parse_as(allocator, source, Scripts::Qml)
}

/// What the scripts of a document are, which says where a statement with no
/// `;` ends and whether `a < b > (c)` compares (docs/DIALECT.md §4.24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scripts {
    /// Qt's QML: a line may start with the `as` of a cast, and there are no
    /// type arguments.
    Qml,
    /// TypeScript, in a file in Ljós's API: such a line starts a statement,
    /// and `a < b > (c)` is a call of `a<b>`.
    /// A document that says `pragma Scripts: JavaScript` is QML all the same.
    Typed,
}

impl Scripts {
    /// How the scripts of a document are read, `ljos` where it is in Ljós's
    /// API: a `.ljos` file, or a `.qml` one the compat pass lowered.
    #[must_use]
    pub fn of(ljos: bool) -> Self {
        if ljos { Self::Typed } else { Self::Qml }
    }
}

/// An expression written on its own, which [`parse_alone`] read.
#[derive(Debug)]
pub struct Alone<'a> {
    /// The text the spans are in, which holds the expression's from `at` on.
    pub source: &'a str,
    pub at: u32,
    pub expression: &'a js::Expression<'a>,
}

/// Parses `text`, one expression copied out of a QML document's script; None
/// where it is anything else. It is read as in a function, which may have
/// been around it, so `new.target`, `await` and `yield` are what they were:
/// first as in one that awaits and yields, then as in one that does not,
/// where `await` is a name (`qsTr("%1").arg(await)`). Its comparisons are
/// JavaScript's, so `size(a < b, c > (d))` has two arguments; it is read as
/// TypeScript only where it is no JavaScript, for the types QML writes on a
/// function.
pub fn parse_alone<'a>(allocator: &'a Allocator, text: &str) -> Option<Alone<'a>> {
    [SourceType::unambiguous(), SourceType::ts()]
        .into_iter()
        .flat_map(|kind| ["async function* $() {", "function $() {"].map(|head| (kind, head)))
        .find_map(|(kind, head)| parse_alone_in(allocator, kind, head, text))
}

/// [`parse_alone`], as the body of the function `head` opens.
fn parse_alone_in<'a>(
    allocator: &'a Allocator,
    kind: SourceType,
    head: &str,
    text: &str,
) -> Option<Alone<'a>> {
    let source = allocator.alloc_str(&format!("{head}{text}\n}}"));
    let parsed = Parser::new(allocator, source, kind).parse_qml_script();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        return None;
    }
    let program: &js::Program<'_> = allocator.alloc(parsed.program);
    let [js::Statement::FunctionDeclaration(function)] = program.body.as_slice() else {
        return None;
    };
    match function.body.as_ref()?.statements.as_slice() {
        [js::Statement::ExpressionStatement(statement)] => Some(Alone {
            source,
            at: u32::try_from(head.len()).ok()?,
            expression: &statement.expression,
        }),
        _ => None,
    }
}

/// [`parse`] for a document whose scripts are `scripts`. What reads a
/// `.ljos` file has to say [`Scripts::Typed`]: read as QML's, a line that
/// calls a function named `as` may be a cast, or no script at all, and then
/// the member it is in is left out; so is one with `new Map<string, number>()`.
pub fn parse_as<'a>(allocator: &'a Allocator, source: &'a str, scripts: Scripts) -> Parsed<'a> {
    let Lowered {
        mut parsed, map, ..
    } = parse_lowered_as(allocator, source, scripts);
    if !map.is_identity() {
        sugar::remap(&mut parsed, &map);
    }
    parsed
}

/// The fork's first reading of `source`: its tree, with `match` and `is`
/// in it as their subjects alone, and the edits that write them away, with
/// those that write a comparison of QML's in parentheses.
fn parse_first<'a>(
    allocator: &'a Allocator,
    source: &'a str,
    scripts: Scripts,
) -> (Parsed<'a>, Vec<oxc_parser::qml::sugar::Edit>) {
    let parser = Parser::new(allocator, source, SourceType::ts());
    let mut parsed = match scripts {
        Scripts::Qml => parser.parse_qml(),
        Scripts::Typed => parser.parse_typed_qml(),
    };
    imports::lower(&mut parsed.document);
    let again = pragmas::said_again(&parsed.document);
    (
        Parsed {
            document: parsed.document,
            comments: parsed.comments,
            diagnostics: parsed
                .diagnostics
                .into_iter()
                .map(Diagnostic::from)
                .chain(again)
                .collect(),
            panicked: parsed.panicked,
        },
        parsed.sugar,
    )
}

/// A syntax error, detached from oxc's diagnostic type so that callers need
/// no `miette` or `oxc_diagnostics` dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub message: String,
    /// Offsets into the QML source; empty at 0 when oxc gave no label.
    pub span: Span,
}

impl Diagnostic {
    pub fn new(message: impl Into<String>, span: Span) -> Self {
        Self {
            message: message.into(),
            span,
        }
    }

    /// One-based line and column of the error in `source`, the column in
    /// characters.
    pub fn position(&self, source: &str) -> (usize, usize) {
        position(source, self.span.start)
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Diagnostic {}

impl From<OxcDiagnostic> for Diagnostic {
    fn from(diagnostic: OxcDiagnostic) -> Self {
        let span = diagnostic.labels.first().map_or(Span::default(), |label| {
            let start = label.offset();
            Span::new(start, start + label.len())
        });
        Self::new(diagnostic.message.to_string(), span)
    }
}

/// One-based line and column of byte `offset` in `source`.
pub fn position(source: &str, offset: u32) -> (usize, usize) {
    let mut end = (offset as usize).min(source.len());
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    let before = &source[..end];
    let line = before.matches('\n').count() + 1;
    let column = before.chars().rev().take_while(|c| *c != '\n').count() + 1;
    (line, column)
}

/// The source text a span covers.
pub fn text(source: &str, span: Span) -> &str {
    &source[span.start as usize..span.end as usize]
}
