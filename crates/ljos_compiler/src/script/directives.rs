//! The directives a JavaScript file of QML's starts with: `.pragma library`
//! and `.import … as Name`.
//!
//! They are not JavaScript, so they are read here, off the text, before
//! anything parses it. Only the ones at the head count, with nothing but
//! space and comments before and between them: a line that looks like one
//! in a comment, a template or after the script's own code is what the
//! script says, not a directive.

use ljos_front::project::is_script;
use oxc_span::Span;

/// One directive, without what follows it on its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Directive<'s> {
    pub span: Span,
    pub kind: Kind<'s>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind<'s> {
    /// `.pragma library`
    Library,
    /// `.import QtQuick.Controls 2.15 as C`
    Module { module: &'s str, alias: &'s str },
    /// `.import "util.js" as Util`, and where its path is written.
    Path {
        path: &'s str,
        written: Span,
        alias: &'s str,
    },
}

impl<'s> Kind<'s> {
    /// The name an `.import` declares.
    pub(crate) fn alias(self) -> Option<&'s str> {
        match self {
            Self::Library => None,
            Self::Module { alias, .. } | Self::Path { alias, .. } => Some(alias),
        }
    }

    /// The script an `.import` names by its path, as written.
    pub(crate) fn script(self) -> Option<&'s str> {
        match self {
            Self::Path { path, .. } if is_script(path) => Some(path),
            _ => None,
        }
    }
}

/// The directives at the head of `source`, in order. One that is not
/// written as it must be is left where it is, for the parser to say so.
pub(crate) fn directives(source: &str) -> Vec<Directive<'_>> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = past_space(source, at, true) {
        let Some((kind, end)) = directive(source, start) else {
            break;
        };
        let offset = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
        found.push(Directive {
            span: Span::new(offset(start), offset(end)),
            kind,
        });
        at = end;
    }
    found
}

/// `source` with its directives blanked. Blanked rather than removed, a
/// byte for a byte, so that every position stays where it was.
pub(crate) fn blanked(source: &str, directives: &[Directive<'_>]) -> String {
    let mut text = String::with_capacity(source.len());
    let mut at = 0;
    for directive in directives {
        let (start, end) = (directive.span.start as usize, directive.span.end as usize);
        text.push_str(&source[at..start]);
        text.extend(std::iter::repeat_n(' ', end - start));
        at = end;
    }
    text.push_str(&source[at..]);
    text
}

/// The directive that starts at `start`, and where it ends.
fn directive(source: &str, start: usize) -> Option<(Kind<'_>, usize)> {
    let mut words = Words {
        source,
        at: start + source[start..].strip_prefix('.').map(|_| 1)?,
    };
    let kind = match words.name()? {
        "pragma" => (words.name()? == "library").then_some(Kind::Library)?,
        "import" => match words.quoted() {
            Some((path, written)) => Kind::Path {
                path,
                written,
                alias: words.alias()?,
            },
            None => {
                let module = words.dotted()?;
                words.version();
                Kind::Module {
                    module,
                    alias: words.alias()?,
                }
            }
        },
        _ => return None,
    };
    Some((kind, words.at))
}

/// Reads the words of a directive, which are all on one line.
struct Words<'s> {
    source: &'s str,
    at: usize,
}

impl<'s> Words<'s> {
    /// What is left, at the next word.
    fn rest(&mut self) -> &'s str {
        self.at = past_space(self.source, self.at, false).unwrap_or(self.source.len());
        &self.source[self.at..]
    }

    /// The next `len` bytes.
    fn take(&mut self, len: usize) -> &'s str {
        let taken = &self.source[self.at..self.at + len];
        self.at += len;
        taken
    }

    fn name(&mut self) -> Option<&'s str> {
        let len = name_length(self.rest());
        (len > 0).then(|| self.take(len))
    }

    fn dotted(&mut self) -> Option<&'s str> {
        let rest = self.rest();
        let mut len = name_length(rest);
        while len > 0 && rest[len..].starts_with('.') {
            let next = name_length(&rest[len + 1..]);
            if next == 0 {
                return None;
            }
            len += 1 + next;
        }
        (len > 0).then(|| self.take(len))
    }

    fn version(&mut self) {
        let len = self
            .rest()
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(0);
        self.take(len);
    }

    /// `as Name`
    fn alias(&mut self) -> Option<&'s str> {
        (self.name()? == "as").then_some(())?;
        self.name()
    }

    /// What is in the quotes, and where it is.
    fn quoted(&mut self) -> Option<(&'s str, Span)> {
        let rest = self.rest();
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let len = rest[1..].find([quote, '\n', '\r'])?;
        rest[1 + len..].starts_with(quote).then_some(())?;
        let start = self.at + 1;
        self.take(len + 2);
        let offset = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
        Some((
            &self.source[start..start + len],
            Span::new(offset(start), offset(start + len)),
        ))
    }
}

/// How long the name is that `text` starts with; 0 when it does not.
fn name_length(text: &str) -> usize {
    if text.starts_with(|c: char| c.is_ascii_digit()) {
        return 0;
    }
    text.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .unwrap_or(text.len())
}

/// Where the first thing after `at` is that is neither space nor a
/// comment. With no `lines`, one that ends the line is such a thing, as a
/// directive is on one line. None at the end of the text.
fn past_space(source: &str, mut at: usize, lines: bool) -> Option<usize> {
    let breaks = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    loop {
        let rest = &source[at..];
        let next = rest.chars().next()?;
        if next.is_whitespace() || next == '\u{feff}' {
            if breaks(next) && !lines {
                return Some(at);
            }
            at += next.len_utf8();
        } else if lines && rest.starts_with("//") {
            at += rest.find(breaks).unwrap_or(rest.len());
        } else if let Some(body) = rest.strip_prefix("/*") {
            let len = body.find("*/")? + "/**/".len();
            if !lines && rest[..len].contains(breaks) {
                return Some(at);
            }
            at += len;
        } else {
            return Some(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, blanked, directives};

    /// Each directive as its name and what it imports, and what is left.
    fn read(source: &str) -> (Vec<String>, String) {
        let found = directives(source);
        let told = found
            .iter()
            .map(|directive| match directive.kind {
                Kind::Library => "library".to_owned(),
                Kind::Module { module, alias } => format!("{alias}={module}"),
                Kind::Path {
                    path,
                    written,
                    alias,
                } => {
                    let at = written.start as usize..written.end as usize;
                    assert_eq!(&source[at], path);
                    format!("{alias}=\"{path}\"")
                }
            })
            .collect();
        let text = blanked(source, &found);
        assert_eq!(text.len(), source.len());
        (told, text.trim().to_owned())
    }

    fn found(source: &str) -> Vec<String> {
        read(source).0
    }

    #[test]
    fn a_directive_is_read_whatever_is_written_around_it() {
        for (source, told, left) in [
            (".import QtQuick as Q", "Q=QtQuick", ""),
            (
                ".import QtQuick.Controls 2.15 as C",
                "C=QtQuick.Controls",
                "",
            ),
            (".import QtQuick 2 as Q", "Q=QtQuick", ""),
            ("  .  import QtQuick as Q", "Q=QtQuick", ""),
            ("\u{feff}.import QtQuick as Q", "Q=QtQuick", "\u{feff}"),
            ("/* a\n*/ .import QtQuick as Q", "Q=QtQuick", "/* a\n*/"),
            (".import QtQuick as Q // why", "Q=QtQuick", "// why"),
            (".import /* a */ QtQuick as Q", "Q=QtQuick", ""),
            (
                ".import QtQuick as Q; var n = 1",
                "Q=QtQuick",
                "; var n = 1",
            ),
            (".import QtQuick as Q var n = 1", "Q=QtQuick", "var n = 1"),
            (".import \"a.js\"as A", "A=\"a.js\"", ""),
            (".import 'a//b.js' as A", "A=\"a//b.js\"", ""),
            (".pragma library var n = 0", "library", "var n = 0"),
            (".pragma library /* x\n*/", "library", "/* x\n*/"),
        ] {
            assert_eq!(
                read(source),
                (vec![told.to_owned()], left.to_owned()),
                "{source}"
            );
        }
    }

    #[test]
    fn directives_follow_one_another_with_space_and_comments_between() {
        assert_eq!(
            found("// a\r\n.import QtQuick as Q\r\n\r\n/* b */ .pragma library\r\nvar n"),
            ["Q=QtQuick", "library"]
        );
        assert_eq!(
            found(".import QtQuick as Q .import \"a.js\" as A"),
            ["Q=QtQuick", "A=\"a.js\""]
        );
        // The `;` is JavaScript, so what follows it is no directive.
        assert_eq!(
            found(".import QtQuick as Q; .import \"a.js\" as A"),
            ["Q=QtQuick"]
        );
    }

    #[test]
    fn what_is_not_at_the_head_or_not_whole_is_left_as_written() {
        for source in [
            "var n = 1\n.import QtQuick as Q",
            "\"use strict\"\n.pragma library",
            ";.pragma library",
            "/*\n.pragma library\n*/",
            "/* never closed\n.pragma library",
            "var t = `\n.import QtQuick as Q\n`",
            ".pragma nothing",
            ".pragma",
            ".import QtQuick",
            ".import QtQuick as",
            ".import QtQuick\nas Q",
            ".import \"a.js as A",
            ".import QtQuick. as Q",
            ".import 2 as Q",
            ".importQtQuick as Q",
            "",
        ] {
            assert_eq!(found(source), Vec::<String>::new(), "{source}");
        }
    }
}
