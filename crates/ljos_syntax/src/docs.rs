//! `///` doc comments (docs/DIALECT.md §4.26): which declaration each one
//! describes, and the comments of a `.ljos` file that break the form.
//!
//! A doc comment is a comment to ECMAScript and to QML, so the tree has no
//! node for it: this pass reads the file's comments beside the tree, which
//! is why the fork needs nothing for it. It says only where each comment
//! stands and which lines it has; what the text says (CommonMark and its
//! tags) is read by `ljos_ir::docs`, so a tool that links no parser reads a
//! description the same way.
//!
//! What a comment can describe is the API of a type: a property, signal,
//! function or enum of a component's root object, an inline component, and
//! the file's root object. A `///` anywhere else (before a binding, a child
//! object, or a member of a child object, none of which another file can
//! name) is a free comment, and nothing is said about it.

use oxc_ast::ast::{Comment, CommentKind};
use oxc_span::Span;

use crate::ast::{LjosBindingValue, LjosDocument, LjosMember, LjosObject};

/// What a doc comment describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocTarget {
    /// The inline component the comment describes, or whose member it
    /// describes; `None` for the file's own component.
    pub component: Option<String>,
    /// The member, or `None` when the comment describes the component.
    pub member: Option<(DocKind, String)>,
}

/// The kind of member a doc comment describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocKind {
    Property,
    Signal,
    Function,
    Enum,
}

/// One description: a run of `///` lines directly before a declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocComment {
    pub target: DocTarget,
    /// From the first `///` to the end of the last line.
    pub span: Span,
    /// Each line's text, with `///` and one space taken off and trailing
    /// blank space dropped: where it is, so a finding about a tag can point
    /// at the tag.
    pub lines: Vec<Span>,
}

impl DocComment {
    /// The text of each line, read from the source the spans are of.
    pub fn texts<'s>(&self, source: &'s str) -> Vec<&'s str> {
        self.lines
            .iter()
            .map(|line| &source[line.start as usize..line.end as usize])
            .collect()
    }
}

/// A comment of a `.ljos` file that does not have the form a description
/// has (docs/DIALECT.md §4.26, §5.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocFinding {
    /// A `///` run that a blank line keeps from the declaration after it,
    /// so it describes nothing: `doc-detached`.
    Detached {
        /// The first `///` line.
        span: Span,
        /// The name of the declaration it was meant for.
        declaration: String,
    },
    /// A `/** … */` directly before a declaration: TypeScript's form,
    /// which a `.ljos` file does not read: `doc-style`.
    Style { span: Span },
    /// `/// <reference …>`: TypeScript's triple-slash directive, which a
    /// `.ljos` file has no use for: `ts-forbidden`.
    Reference { span: Span },
}

/// What [`doc_comments`] gives back, in the order of the file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocComments {
    pub comments: Vec<DocComment>,
    pub findings: Vec<DocFinding>,
}

/// The doc comments of `document` and the findings about its comments.
///
/// `source` is the text the spans of `document` and `comments` are of:
/// the file as written for [`crate::parse`], the lowered text for
/// [`crate::parse_lowered`]. A comment keeps its text through the lowering,
/// so either reads the same lines.
pub fn doc_comments(
    source: &str,
    document: &LjosDocument<'_>,
    comments: &[Comment],
) -> DocComments {
    let mut declarations = Vec::new();
    if !document.rootless {
        declarations.push(Declaration {
            start: document.root.span.start,
            name: document.root.type_name.to_string(),
            target: DocTarget {
                component: None,
                member: None,
            },
        });
    }
    api(&document.root, None, &mut declarations);
    declarations.sort_by_key(|d| d.start);

    let mut found = DocComments::default();
    for comment in comments {
        if reference(source, comment) {
            found
                .findings
                .push(DocFinding::Reference { span: comment.span });
        }
    }
    for declaration in declarations {
        let Some(last) = right_before(source, comments, declaration.start) else {
            continue;
        };
        let comment = &comments[last];
        let gap = &source[comment.span.end as usize..declaration.start as usize];
        let newlines = gap.bytes().filter(|b| *b == b'\n').count();
        if doc_line(source, comment) {
            let mut first = last;
            while first > 0 {
                let previous = &comments[first - 1];
                let between =
                    &source[previous.span.end as usize..comments[first].span.start as usize];
                if !doc_line(source, previous)
                    || !between.trim().is_empty()
                    || between.bytes().filter(|b| *b == b'\n').count() != 1
                {
                    break;
                }
                first -= 1;
            }
            // A `///` after code on its line ends that line's code, as any
            // comment there does, and describes nothing.
            while first <= last && !alone_on_line(source, comments[first].span.start) {
                first += 1;
            }
            if first > last {
                continue;
            }
            let run = &comments[first..=last];
            let span = Span::new(run[0].span.start, comment.span.end);
            if newlines >= 2 {
                found.findings.push(DocFinding::Detached {
                    span: run[0].span,
                    declaration: declaration.name,
                });
                continue;
            }
            found.comments.push(DocComment {
                target: declaration.target,
                span,
                lines: run.iter().map(|c| line_text(source, c)).collect(),
            });
        } else if jsdoc(source, comment)
            && newlines <= 1
            && alone_on_line(source, comment.span.start)
        {
            found
                .findings
                .push(DocFinding::Style { span: comment.span });
        }
    }
    found.findings.sort_by_key(|f| match f {
        DocFinding::Detached { span, .. }
        | DocFinding::Style { span }
        | DocFinding::Reference { span } => span.start,
    });
    found
}

/// A declaration a doc comment may describe.
struct Declaration {
    /// Where it starts: its first keyword, `export` for an exported
    /// component.
    start: u32,
    /// What a finding calls it.
    name: String,
    target: DocTarget,
}

/// The API of the component whose root object is `object` (`component` is
/// `None` for the file's own), and of every inline component inside it.
fn api(object: &LjosObject<'_>, component: Option<&str>, out: &mut Vec<Declaration>) {
    let member = |start: u32, kind: DocKind, name: &str| Declaration {
        start,
        name: name.to_string(),
        target: DocTarget {
            component: component.map(str::to_string),
            member: Some((kind, name.to_string())),
        },
    };
    for m in &object.members {
        match m {
            LjosMember::Property(p) => {
                out.push(member(
                    p.span.start,
                    DocKind::Property,
                    p.name.name.as_str(),
                ));
            }
            LjosMember::Signal(s) => {
                out.push(member(s.span.start, DocKind::Signal, s.name.name.as_str()));
            }
            LjosMember::Function(f) => {
                if let Some(id) = &f.id {
                    out.push(member(f.span.start, DocKind::Function, id.name.as_str()));
                }
            }
            LjosMember::Enum(e) => {
                out.push(member(e.span.start, DocKind::Enum, e.name.name.as_str()));
            }
            _ => {}
        }
    }
    inline_components(object, out);
}

/// The inline components written anywhere in `object`: each is a type of
/// the file, wherever it stands.
fn inline_components(object: &LjosObject<'_>, out: &mut Vec<Declaration>) {
    for m in &object.members {
        match m {
            LjosMember::Object(child) => inline_components(child, out),
            LjosMember::Binding(binding) => in_value(&binding.value, out),
            LjosMember::Property(p) => {
                if let Some(value) = &p.value {
                    in_value(value, out);
                }
            }
            LjosMember::InlineComponent(inline) => {
                let name = inline.name.name.as_str();
                let start = inline.export.map_or(inline.span.start, |export| {
                    export.start.min(inline.span.start)
                });
                out.push(Declaration {
                    start,
                    name: name.to_string(),
                    target: DocTarget {
                        component: Some(name.to_string()),
                        member: None,
                    },
                });
                api(&inline.object, Some(name), out);
            }
            _ => {}
        }
    }
}

fn in_value(value: &LjosBindingValue<'_>, out: &mut Vec<Declaration>) {
    match value {
        LjosBindingValue::Object(child) => inline_components(child, out),
        LjosBindingValue::Objects(children) => {
            for child in children {
                inline_components(child, out);
            }
        }
        _ => {}
    }
}

/// The comment that ends where only blank space is left before `start`.
fn right_before(source: &str, comments: &[Comment], start: u32) -> Option<usize> {
    let index = comments
        .partition_point(|c| c.span.start < start)
        .checked_sub(1)?;
    let comment = &comments[index];
    let gap = source.get(comment.span.end as usize..start as usize)?;
    gap.trim().is_empty().then_some(index)
}

/// `///` and not `////`: Rust's rule, so a line of slashes is a rule.
fn doc_line(source: &str, comment: &Comment) -> bool {
    comment.kind == CommentKind::Line
        && source[comment.span.start as usize..comment.span.end as usize].starts_with("///")
        && !source[comment.span.start as usize..comment.span.end as usize].starts_with("////")
        && !reference(source, comment)
}

/// `/// <reference …>`.
fn reference(source: &str, comment: &Comment) -> bool {
    let text = &source[comment.span.start as usize..comment.span.end as usize];
    comment.kind == CommentKind::Line
        && text.strip_prefix("///").is_some_and(|rest| {
            !rest.starts_with('/') && rest.trim_start().starts_with("<reference")
        })
}

/// `/** … */`, and not the empty `/**/`.
fn jsdoc(source: &str, comment: &Comment) -> bool {
    let text = &source[comment.span.start as usize..comment.span.end as usize];
    comment.kind != CommentKind::Line && text.starts_with("/**") && text != "/**/"
}

/// Only blank space before `at` on its line.
fn alone_on_line(source: &str, at: u32) -> bool {
    let before = &source[..at as usize];
    let line = before.rfind('\n').map_or(before, |i| &before[i + 1..]);
    line.trim().is_empty()
}

/// A `///` line's text: after `///` and one space, without trailing blank
/// space.
fn line_text(source: &str, comment: &Comment) -> Span {
    let mut start = comment.span.start as usize + 3;
    let end = comment.span.end as usize;
    if source[start..end].starts_with(' ') {
        start += 1;
    }
    let text = source[start..end].trim_end();
    Span::new(start as u32, (start + text.len()) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Allocator, parse};

    fn read(source: &str) -> DocComments {
        let allocator = Allocator::default();
        let parsed = parse(&allocator, source);
        assert!(parsed.is_ok(), "{:?}", parsed.diagnostics);
        doc_comments(source, &parsed.document, &parsed.comments)
    }

    fn property(name: &str) -> DocTarget {
        DocTarget {
            component: None,
            member: Some((DocKind::Property, name.to_string())),
        }
    }

    #[test]
    fn a_run_of_lines_describes_the_declaration_after_it() {
        let source = "Item {\n    /// How full.\n    ///\n    ///  Indented.\n    property real level: 0\n}\n";
        let found = read(source);
        assert!(found.findings.is_empty(), "{:?}", found.findings);
        assert_eq!(found.comments.len(), 1);
        let doc = &found.comments[0];
        assert_eq!(doc.target, property("level"));
        assert_eq!(doc.texts(source), ["How full.", "", " Indented."]);
    }

    #[test]
    fn a_blank_line_detaches_a_comment() {
        let found = read("Item {\n  /// How full.\n\n  property real level: 0\n}\n");
        assert!(found.comments.is_empty());
        assert_eq!(
            found.findings,
            [DocFinding::Detached {
                span: Span::new(9, 22),
                declaration: "level".to_string(),
            }]
        );
    }

    #[test]
    fn the_root_object_and_inline_components_are_described() {
        let source = "import Ljos.Ui\n\n/// A dial.\nItem {\n  /// A part.\n  component Part: Item {\n    /// Its size.\n    signal grown(by: real)\n  }\n}\n";
        let found = read(source);
        let targets: Vec<_> = found.comments.iter().map(|c| c.target.clone()).collect();
        assert_eq!(
            targets,
            [
                DocTarget {
                    component: None,
                    member: None
                },
                DocTarget {
                    component: Some("Part".to_string()),
                    member: None
                },
                DocTarget {
                    component: Some("Part".to_string()),
                    member: Some((DocKind::Signal, "grown".to_string())),
                },
            ]
        );
    }

    #[test]
    fn an_exported_components_comment_stands_before_export() {
        let source =
            "/// A part.\nexport component Part: Item {\n  /// Run it.\n  function go() {}\n}\n";
        let found = read(source);
        assert!(found.findings.is_empty(), "{:?}", found.findings);
        let texts: Vec<_> = found.comments.iter().map(|c| c.texts(source)).collect();
        assert_eq!(texts, [vec!["A part."], vec!["Run it."]]);
        assert_eq!(
            found.comments[1].target.member,
            Some((DocKind::Function, "go".to_string()))
        );
    }

    #[test]
    fn modifiers_belong_to_the_declaration() {
        let found = read("Item {\n  /// Read only.\n  readonly property int n: 1\n}\n");
        assert_eq!(found.comments.len(), 1);
        assert_eq!(found.comments[0].target, property("n"));
    }

    #[test]
    fn a_comment_before_a_binding_or_a_child_is_free() {
        let found = read(
            "Item {\n  /// Free.\n  width: 2\n  /// Free too.\n  Item {\n    /// Not the type's.\n    property int x: 1\n  }\n}\n",
        );
        assert_eq!(found, DocComments::default());
    }

    #[test]
    fn four_slashes_and_trailing_comments_describe_nothing() {
        let found = read("Item {\n  width: 2 /// trailing\n  //// rule\n  property int x: 1\n}\n");
        assert_eq!(found, DocComments::default());
    }

    #[test]
    fn a_jsdoc_block_before_a_declaration_is_the_wrong_form() {
        let found = read(
            "Item {\n  /** How full. */\n  property real level: 0\n  /* plain */\n  property real other: 0\n}\n",
        );
        assert!(found.comments.is_empty());
        assert_eq!(
            found.findings,
            [DocFinding::Style {
                span: Span::new(9, 25)
            }]
        );
    }

    #[test]
    fn a_triple_slash_directive_is_found_wherever_it_is() {
        let found = read("/// <reference path=\"a.d.ts\" />\nItem {}\n");
        assert!(found.comments.is_empty());
        assert_eq!(
            found.findings,
            [DocFinding::Reference {
                span: Span::new(0, 31)
            }]
        );
    }

    #[test]
    fn a_file_of_components_has_no_root_to_describe() {
        let found = read("/// One.\nexport component One: Item {}\n");
        assert_eq!(found.comments.len(), 1);
        assert_eq!(found.comments[0].target.component.as_deref(), Some("One"));
    }
}
