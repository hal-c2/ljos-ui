//! A formatter of QML, `.ljos` files and typed modules: the layout behind
//! `ljos fmt` and the `qml_format` authoring tool.
//!
//! # What it changes
//!
//! Only the QML structure is laid out: one member a line, four spaces a
//! level, `name: value` with one space, `Type {` on the line of the type,
//! `Type {}` for an object with nothing in it, a line for each object of an
//! object list, and no `;` after a member. Pragmas and imports are written
//! with single spaces and keep their order, and one empty line separates
//! them from what follows.
//!
//! # What it keeps
//!
//! - **JavaScript.** A binding's expression, a handler's block, a function
//!   and a signal's or an enum's declaration are copied as they were
//!   written. Lines after the first move with the member (they keep their
//!   distance to it), and nothing inside is rewritten or wrapped.
//! - **Text over several lines.** A line that starts inside a template
//!   literal or a continued string is not touched at all: its indentation
//!   is part of the text.
//! - **Comments**, each where the author put it: on a line of its own, or
//!   after what it trails.
//! - **Groups of lines.** One empty line is kept wherever the author left
//!   one or more between two members; none is kept after `{` or before `}`.
//! - **Order.** Nothing is sorted: not the imports, not the members.
//!
//! # Scripts
//!
//! A typed module (`.lts`, `.ts`) and the code of a `.ljos` file's members
//! (its functions and its bindings' expressions and blocks) are indented
//! by how deeply they nest: four spaces a bracket that is open, and one
//! level more for a line that carries on the expression above it. Nothing
//! else of a line changes, so the dialect's own forms (`match`, `is`,
//! `|>`, `` t`…` ``) and the author's comments, line breaks and empty
//! lines (one where there were several) stay. A line inside text that runs
//! over lines is copied as it is. A `.qml` file's code is copied as it was
//! written, as above. See [`Kind`].
//!
//! # What it promises
//!
//! [`format`] is deterministic (no configuration, no environment) and
//! idempotent (`format(format(x)) == format(x)`). Before it answers, it
//! parses its own output and compares it with the input: the QML structure
//! node by node, every JavaScript node by content, and every comment. A
//! difference is an [`Error::Unstable`] and no text is returned, so a fault
//! in the formatter cannot change what a file means. A file that does not
//! parse is refused with its diagnostics ([`Error::Syntax`]): a layout
//! built on a damaged tree would lose what the parser skipped.
//!
//! # Where it lives
//!
//! Beside the front end, on `ljos_syntax` alone. The CLI and the authoring
//! server share it, and no runtime crate may depend on it (the parser is
//! not shipped in applications, ARCHITECTURE.md §5).

mod diff;
mod layout;
mod same;
mod script;

pub use diff::unified_diff;

/// One problem the parser reported, at a 1-based line and column (the
/// column counts characters).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl std::fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.message)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The text is not valid QML. Never empty.
    #[error("the text does not parse as QML ({} problem(s); first: {})", .0.len(), .0.first().map_or_else(String::new, ToString::to_string))]
    Syntax(Vec<SyntaxError>),
    /// The formatter's own check failed: its output would not mean what
    /// the input means. Nothing was changed.
    #[error(
        "formatting would change what the text means ({0}); nothing was changed. This is a fault in the formatter, not in the text"
    )]
    Unstable(String),
}

/// Line ends as `\n` and no byte order mark: what the layout is worked out
/// on, and what [`same_tree`] compares.
fn normalise(source: &str) -> String {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    source.replace("\r\n", "\n")
}

/// What a text is, which says how it is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A `.qml` file: its structure is laid out, its code copied as
    /// written.
    Qml,
    /// A `.ljos` file: its structure is laid out as a `.qml` file's, and its
    /// code is indented by how it nests.
    Ljos,
    /// A typed module, `.lts` or `.ts`: indented by how it nests.
    Module,
}

impl Kind {
    /// The kind of a file by its extension; None for a file `ljos fmt` does
    /// not lay out.
    pub fn of_extension(extension: &str) -> Option<Kind> {
        match extension {
            "qml" => Some(Kind::Qml),
            "ljos" => Some(Kind::Ljos),
            "lts" | "ts" => Some(Kind::Module),
            _ => None,
        }
    }

    /// The kind of the file at `path`, by its extension. A TypeScript
    /// declaration (`.d.ts`) is not one: it is written by a tool.
    pub fn of_path(path: &std::path::Path) -> Option<Kind> {
        let name = path.file_name()?.to_str()?;
        if name.ends_with(".d.ts") {
            return None;
        }
        Kind::of_extension(path.extension()?.to_str()?)
    }

    /// The kind of the file at `path` whose text is `source`: as
    /// [`Kind::of_path`], but a `.ts` file that is a Qt Linguist
    /// translation (XML, so it starts with `<`) is not one.
    pub fn of_text(path: &std::path::Path, source: &str) -> Option<Kind> {
        let kind = Kind::of_path(path)?;
        let translation = kind == Kind::Module
            && source
                .trim_start_matches('\u{feff}')
                .trim_start()
                .starts_with('<');
        (!translation).then_some(kind)
    }
}

/// Lays `source` out as a QML file. See the crate documentation for the
/// rules.
///
/// # Errors
/// [`Error::Syntax`] when `source` does not parse, [`Error::Unstable`] when
/// the result failed the formatter's own comparison with the input.
pub fn format(source: &str) -> Result<String, Error> {
    format_as(Kind::Qml, source)
}

/// Lays `source` out as a text of `kind`. See the crate documentation for
/// the rules.
///
/// # Errors
/// [`Error::Syntax`] when `source` does not parse, [`Error::Unstable`] when
/// the result failed the formatter's own comparison with the input.
pub fn format_as(kind: Kind, source: &str) -> Result<String, Error> {
    match kind {
        Kind::Qml => document(source, false),
        Kind::Ljos => document(source, true),
        Kind::Module => module(source),
    }
}

/// A typed module, checked as [`format`] checks a document: the tree of
/// its desugared text, node by node, and its comments.
fn module(source: &str) -> Result<String, Error> {
    let source = normalise(source);
    let first = ljos_syntax::desugar(&source);
    if !first.diagnostics.is_empty() {
        let errors = first
            .diagnostics
            .iter()
            .map(|d| {
                let (line, column) = d.position(&source);
                SyntaxError {
                    line: line as u32,
                    column: column as u32,
                    message: d.message.clone(),
                }
            })
            .collect();
        return Err(Error::Syntax(errors));
    }
    let mut out = script::lay_out(&source, 0, None, false);
    if !out.is_empty() {
        out.push('\n');
    }
    let again = ljos_syntax::desugar(&out);
    if let Some(d) = again.diagnostics.first() {
        let (line, column) = d.position(&out);
        return Err(Error::Unstable(format!(
            "the result does not parse: {line}:{column}: {}",
            d.message
        )));
    }
    same_module(&first.text, &again.text).map_err(Error::Unstable)?;
    Ok(out)
}

/// Whether two desugared modules are the same program with the same
/// comments.
fn same_module(a: &str, b: &str) -> Result<(), String> {
    use oxc_span::ContentEq as _;
    let source_type = ljos_syntax::SourceType::ts().with_module(true);
    let allocator = ljos_syntax::Allocator::default();
    let pa = oxc_parser::Parser::new(&allocator, a, source_type).parse();
    let pb = oxc_parser::Parser::new(&allocator, b, source_type).parse();
    if pa.fatal_error || pb.fatal_error || !pa.diagnostics.is_empty() || !pb.diagnostics.is_empty()
    {
        return Err("a desugared module does not parse".to_owned());
    }
    if !pa.program.content_eq(&pb.program) {
        return Err("the module's code changed".to_owned());
    }
    same::comments(a, &pa.program.comments, b, &pb.program.comments)
}

fn document(source: &str, ljos: bool) -> Result<String, Error> {
    let source = normalise(source);
    let allocator = ljos_syntax::Allocator::default();
    let scripts = ljos_syntax::Scripts::of(ljos);
    let parsed = ljos_syntax::parse_as(&allocator, &source, scripts);
    if !parsed.is_ok() {
        return Err(Error::Syntax(syntax_errors(&parsed, &source)));
    }
    let out = layout::print(&source, &parsed, ljos);
    let again = ljos_syntax::parse_as(&allocator, &out, scripts);
    if !again.is_ok() {
        let first = syntax_errors(&again, &out)
            .first()
            .map_or_else(String::new, ToString::to_string);
        return Err(Error::Unstable(format!(
            "the result does not parse: {first}"
        )));
    }
    same::documents(&source, &parsed, &out, &again).map_err(Error::Unstable)?;
    Ok(out)
}

fn syntax_errors(parsed: &ljos_syntax::Parsed<'_>, source: &str) -> Vec<SyntaxError> {
    let mut errors: Vec<SyntaxError> = parsed
        .diagnostics
        .iter()
        .map(|d| {
            let (line, column) = d.position(source);
            SyntaxError {
                line: line as u32,
                column: column as u32,
                message: d.message.clone(),
            }
        })
        .collect();
    if errors.is_empty() {
        // `panicked` without a diagnostic: still say something.
        errors.push(SyntaxError {
            line: 1,
            column: 1,
            message: "the file has no root object".to_owned(),
        });
    }
    errors
}

/// Whether two texts, whose scripts are `scripts`, are the same document: the
/// same pragmas and imports in the same order, the same tree of objects and
/// members, the same JavaScript (compared node by node, so spacing does not
/// count) and the same comments. `Err` says where the first difference is.
///
/// # Errors
/// A description of the first difference, or of why a text did not parse.
pub fn same_tree(a: &str, b: &str, scripts: ljos_syntax::Scripts) -> Result<(), String> {
    let (a, b) = (normalise(a), normalise(b));
    let allocator = ljos_syntax::Allocator::default();
    let pa = ljos_syntax::parse_as(&allocator, &a, scripts);
    let pb = ljos_syntax::parse_as(&allocator, &b, scripts);
    for (parsed, which) in [(&pa, "first"), (&pb, "second")] {
        if !parsed.is_ok() {
            return Err(format!("the {which} text does not parse"));
        }
    }
    same::documents(&a, &pa, &b, &pb)
}
