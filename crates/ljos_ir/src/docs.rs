//! What a file's `///` comments say about its declarations
//! (docs/DIALECT.md §4.26): [`CompiledFile::docs`](crate::CompiledFile::docs).
//!
//! The section is the tools' (a hover, the MCP tools, the Observer, the
//! generated declarations). The engine never reads it, but it holds it
//! with the rest of a loaded file, so the Observer on a running app can show
//! it. A build that ships no descriptions drops the whole of it
//! ([`crate::CompiledFile::strip_docs`]) without touching anything that
//! runs: [`crate::aot::content_key`] does not read it.
//!
//! The text is read here rather than in the compiler so that what a tool
//! with no parser shows (the Observer on a shipped app) is read by the same
//! rule as what the compiler checked.

use alloc::{
    string::{String, ToString},
    vec::Vec,
};

use serde::{Deserialize, Serialize};

/// A file's descriptions, in the order the file has them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Docs {
    pub entries: crate::List<Doc>,
}

impl Docs {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The description of a component: `None` names the file's own, a
    /// name one of its inline components.
    pub fn component(&self, component: Option<&str>) -> Option<&DocText> {
        self.entries
            .iter()
            .find(|doc| doc.component.as_deref() == component && doc.member.is_none())
            .map(|doc| &doc.text)
    }

    /// The description of a member of a component. A component's
    /// property, signal, function and enum names are one namespace, so the
    /// name alone finds it.
    pub fn member(&self, component: Option<&str>, name: &str) -> Option<&DocText> {
        self.entries
            .iter()
            .find(|doc| {
                doc.component.as_deref() == component
                    && doc.member.as_ref().is_some_and(|m| m.name == name)
            })
            .map(|doc| &doc.text)
    }
}

/// One description, keyed by what it describes.
///
/// DECISION: keyed by names, not by [`crate::CompIdx`]: a build that drops
/// an unused component (tree-shaking, docs/research/14-tree-shaking.md)
/// renumbers the components, and the descriptions of the rest still find
/// theirs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doc {
    /// The inline component described or holding the member; `None` for
    /// the file's own component.
    pub component: Option<String>,
    /// `None` when the component itself is described.
    pub member: Option<DocMember>,
    pub text: DocText,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocMember {
    pub kind: MemberKind,
    pub name: String,
}

/// The kind of member a description is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemberKind {
    Property,
    Signal,
    Function,
    Enum,
}

/// A description: CommonMark, with the three JSDoc tags Ljós reads taken
/// out of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocText {
    /// The text with its tags aside, as written (CommonMark).
    pub description: String,
    /// `@param name text`, in order.
    pub params: Vec<DocParam>,
    /// `@deprecated text`; `Some("")` when it gives no reason.
    pub deprecated: Option<String>,
    /// The text after each `@example`: a code block, as written.
    pub examples: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocParam {
    pub name: String,
    pub text: String,
}

/// A tag other than the three that are read: `doc-tag`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownTag {
    /// Which of the lines given to [`DocText::parse`] it is on.
    pub line: usize,
    /// The byte offset of its `@` in that line.
    pub offset: usize,
    /// Without the `@`.
    pub name: String,
}

/// The tags read. TypeScript's tools act on these three in a generated
/// declaration, so they keep their meaning there.
pub const TAGS: [&str; 3] = ["param", "deprecated", "example"];

impl DocText {
    /// Reads a description from its lines, each with `///` and one space
    /// already taken off.
    ///
    /// A tag is `@name` at the start of a line outside a fenced code block,
    /// and its text runs to the next tag. An unknown tag's line stays in
    /// the description as text, and is given back to be reported.
    pub fn parse(lines: &[&str]) -> (DocText, Vec<UnknownTag>) {
        /// Where a line that is not a tag goes: the last tag's text.
        enum Part {
            Description,
            Param,
            Deprecated,
            Example,
        }
        let mut text = DocText::default();
        let mut unknown = Vec::new();
        let mut description: Vec<&str> = Vec::new();
        let mut part = Part::Description;
        let mut fence: Option<&str> = None;
        for (index, &line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            if let Some(open) = fence {
                if trimmed.starts_with(open) {
                    fence = None;
                }
            } else if let Some(marker) = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m))
            {
                fence = Some(marker);
            } else if let Some((name, rest)) = tag(trimmed) {
                match name {
                    "param" => {
                        let rest = rest.trim_start();
                        let (param, said) =
                            rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                        text.params.push(DocParam {
                            name: param.to_string(),
                            text: said.trim().to_string(),
                        });
                        part = Part::Param;
                    }
                    "deprecated" => {
                        text.deprecated = Some(rest.trim().to_string());
                        part = Part::Deprecated;
                    }
                    "example" => {
                        text.examples.push(rest.trim().to_string());
                        part = Part::Example;
                    }
                    _ => {
                        unknown.push(UnknownTag {
                            line: index,
                            offset: line.len() - trimmed.len(),
                            name: name.to_string(),
                        });
                        description.push(line);
                        part = Part::Description;
                    }
                }
                continue;
            }
            match part {
                Part::Description => description.push(line),
                Part::Param => {
                    if let Some(param) = text.params.last_mut() {
                        append(&mut param.text, line);
                    }
                }
                Part::Deprecated => {
                    if let Some(deprecated) = &mut text.deprecated {
                        append(deprecated, line);
                    }
                }
                Part::Example => {
                    if let Some(example) = text.examples.last_mut() {
                        append(example, line);
                    }
                }
            }
        }
        text.description = trim_lines(&description.join("\n")).to_string();
        for param in &mut text.params {
            param.text = trim_lines(&param.text).to_string();
        }
        if let Some(deprecated) = &mut text.deprecated {
            *deprecated = trim_lines(deprecated).to_string();
        }
        for example in &mut text.examples {
            *example = trim_lines(example).to_string();
        }
        (text, unknown)
    }

    /// The first paragraph of the description, its lines joined as
    /// CommonMark joins a paragraph's lines: what a list or a tooltip
    /// shows.
    pub fn summary(&self) -> String {
        self.description
            .lines()
            .take_while(|line| !line.trim().is_empty())
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// `@name rest`, where the name is a word.
fn tag(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix('@')?;
    let end = rest
        .find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
        .unwrap_or(rest.len());
    if end == 0 || !rest.as_bytes()[0].is_ascii_alphabetic() {
        return None;
    }
    Some((&rest[..end], &rest[end..]))
}

fn append(to: &mut String, line: &str) {
    to.push('\n');
    to.push_str(line);
}

/// Without blank lines at either end.
fn trim_lines(text: &str) -> &str {
    let start = text
        .lines()
        .take_while(|line| line.trim().is_empty())
        .map(|line| line.len() + 1)
        .sum::<usize>()
        .min(text.len());
    text[start..].trim_end()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_paragraph_is_the_summary() {
        let (text, unknown) = DocText::parse(&[
            "How full the dial is,",
            "from 0 to 1.",
            "",
            "A value outside the range is clamped.",
        ]);
        assert!(unknown.is_empty());
        assert_eq!(text.summary(), "How full the dial is, from 0 to 1.");
        assert_eq!(
            text.description,
            "How full the dial is,\nfrom 0 to 1.\n\nA value outside the range is clamped."
        );
    }

    #[test]
    fn the_three_tags_are_taken_out() {
        let (text, unknown) = DocText::parse(&[
            "The user let go at a new level.",
            "@param level the level the dial",
            "was left at",
            "@deprecated use `released`",
            "@example",
            "```qml",
            "@param inside a fence is code",
            "```",
        ]);
        assert!(unknown.is_empty(), "{unknown:?}");
        assert_eq!(text.description, "The user let go at a new level.");
        assert_eq!(
            text.params,
            [DocParam {
                name: "level".to_string(),
                text: "the level the dial\nwas left at".to_string(),
            }]
        );
        assert_eq!(text.deprecated.as_deref(), Some("use `released`"));
        assert_eq!(
            text.examples,
            ["```qml\n@param inside a fence is code\n```"]
        );
    }

    #[test]
    fn another_tag_is_text_and_reported() {
        let (text, unknown) = DocText::parse(&["How full the dial is.", "  @since 2.1"]);
        assert_eq!(text.description, "How full the dial is.\n  @since 2.1");
        assert_eq!(
            unknown,
            [UnknownTag {
                line: 1,
                offset: 2,
                name: "since".to_string(),
            }]
        );
    }

    #[test]
    fn a_tag_alone_leaves_no_description() {
        let (text, _) = DocText::parse(&["@deprecated"]);
        assert_eq!(text.description, "");
        assert_eq!(text.summary(), "");
        assert_eq!(text.deprecated.as_deref(), Some(""));
    }

    #[test]
    fn an_address_is_not_a_tag() {
        let (text, unknown) = DocText::parse(&["Mail @ the desk, or @2x."]);
        assert!(unknown.is_empty());
        assert_eq!(text.description, "Mail @ the desk, or @2x.");
    }

    #[test]
    fn a_member_is_found_by_its_name() {
        let docs = Docs {
            entries: [
                Doc {
                    component: None,
                    member: None,
                    text: DocText::parse(&["A dial."]).0,
                },
                Doc {
                    component: Some("Part".to_string()),
                    member: Some(DocMember {
                        kind: MemberKind::Signal,
                        name: "grown".to_string(),
                    }),
                    text: DocText::parse(&["It grew."]).0,
                },
            ]
            .into_iter()
            .collect(),
        };
        assert_eq!(
            docs.component(None).map(DocText::summary).as_deref(),
            Some("A dial.")
        );
        assert!(docs.member(None, "grown").is_none());
        assert_eq!(
            docs.member(Some("Part"), "grown")
                .map(|t| t.description.as_str()),
            Some("It grew.")
        );
    }
}
