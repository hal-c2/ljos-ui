//! A `.ljos` file's `///` comments (docs/DIALECT.md §4.26): the IR's
//! section of descriptions, and the warnings about a comment's form.
//!
//! The section is filled for the tools, never for the engine, and only for
//! a `.ljos` file: a `.qml` file is Qt's, whose comments mean nothing to
//! its tools, so it stays as it was (§4.24–§4.27 leave `.qml` alone).

use ljos_ir::{
    Docs, SourceSpan,
    docs::{Doc, DocMember, DocText, MemberKind},
};
use ljos_syntax::{
    Comment, Span,
    ast::LjosDocument,
    docs::{DocFinding, DocKind, doc_comments},
};

use crate::{Code, Diagnostic};

/// The descriptions of `document` and what is wrong with its comments.
/// `text` is what the spans are of (the lowered text the compiler reads),
/// and `at` puts a span of it where the file has it.
pub(super) fn read(
    text: &str,
    document: &LjosDocument<'_>,
    comments: &[Comment],
    at: impl Fn(Span) -> SourceSpan,
) -> (Docs, Vec<Diagnostic>) {
    let found = doc_comments(text, document, comments);
    let mut diagnostics = Vec::new();
    for finding in &found.findings {
        diagnostics.push(match finding {
            DocFinding::Detached { span, declaration } => Diagnostic::warning(
                Code::DocDetached,
                format!(
                    "a `///` comment describes the declaration right after it; a blank line \
                     keeps this one from `{declaration}`"
                ),
                at(*span),
            ),
            DocFinding::Style { span } => Diagnostic::warning(
                Code::DocStyle,
                "a `.ljos` file describes a declaration with `///` lines",
                at(*span),
            ),
            // TypeScript's directive names files for `tsc`; a `.ljos` file
            // names what it uses by its imports.
            DocFinding::Reference { span } => Diagnostic::error(
                Code::TsForbidden,
                "`/// <reference …>` is TypeScript's directive, which a `.ljos` file does not \
                 have; import what it names",
                at(*span),
            ),
        });
    }
    let mut docs = Docs::default();
    for comment in found.comments {
        let lines = comment.texts(text);
        let (description, unknown) = DocText::parse(&lines);
        for tag in unknown {
            let start = comment.lines[tag.line].start + tag.offset as u32;
            let end = start + 1 + tag.name.len() as u32;
            diagnostics.push(Diagnostic::warning(
                Code::DocTag,
                format!(
                    "`@{}` is not a tag Ljós reads; it reads `@param`, `@deprecated` and \
                     `@example`",
                    tag.name
                ),
                at(Span::new(start, end)),
            ));
        }
        docs.entries.push(Doc {
            component: comment.target.component,
            member: comment.target.member.map(|(kind, name)| DocMember {
                kind: match kind {
                    DocKind::Property => MemberKind::Property,
                    DocKind::Signal => MemberKind::Signal,
                    DocKind::Function => MemberKind::Function,
                    DocKind::Enum => MemberKind::Enum,
                },
                name,
            }),
            text: description,
        });
    }
    (docs, diagnostics)
}
