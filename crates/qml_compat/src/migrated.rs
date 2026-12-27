//! A lowered file as `ljos migrate` writes it (docs/DIALECT.md §8).
//!
//! The pass keeps every line where it was, so that what a lowered run says
//! of a file points at the file as written: its imports share the line of
//! `pragma Scripts: JavaScript`, and a Qt import whose module another's line
//! has is left an empty line. Below the imports it is the same: a binding it
//! takes out (`target:` of a `PropertyChanges`, a table's `id:`) leaves its
//! line empty, and one it writes out (`spacing: 5` of a `ColumnLayout`, a
//! view's `model: rows`) goes on the line of the object's `{` or the list's
//! `]`. A migrated file is the one a person reads and changes from then on,
//! so it is laid out as a file written in Ljós's API is, and says its
//! scripts are JavaScript only where they are.

use std::ops::Range;

use ljos_edit::Change;
use ljos_syntax::Allocator;

use crate::JAVASCRIPT;

/// `lowered`, the text the pass made of `written`, with each import of the
/// pragma's line on a line of its own and the lines the pass emptied of a
/// Qt import taken out. Without the pragma where `typed`: the file's scripts
/// are held to the checker's rules. Below the imports, a line the pass
/// emptied is taken out and each binding it wrote after a `{` or a `]` is
/// put on a line of its own. Where `typed`, a comparison TypeScript would
/// read type arguments in is written in parentheses
/// ([`ljos_syntax::for_typescript`]).
///
/// The imports end where the parser says the root object starts. A pragma
/// written over several lines is put on one, as `ljos fmt` has it, unless a
/// comment stands inside it.
///
/// A line is taken out only where it was not empty as written, so an empty
/// line a person left is kept. Below the imports a line is read beside the
/// line it was only while the two files have as many lines, which the pass
/// keeps; where they do not, the rest is left as the pass made it.
#[must_use]
pub fn migrated(written: &str, lowered: &str, typed: bool) -> String {
    let text = lines_of(written, lowered, typed);
    if typed {
        ljos_syntax::for_typescript(&text).unwrap_or(text)
    } else {
        text
    }
}

/// [`migrated`], its scripts as `lowered` has them.
fn lines_of(written: &str, lowered: &str, typed: bool) -> String {
    // Both, so that a line is still read beside the line it was.
    let (written, lowered) = (&pragmas_on_one_line(written), &pragmas_on_one_line(lowered));
    let mut out = String::with_capacity(lowered.len());
    let mut as_written = written.split_inclusive('\n');
    let mut lines = lowered.split_inclusive('\n');
    let header = Header::of(lowered);
    // The first line below the imports, and the line it was.
    let mut body = None;
    let mut next = 0;
    for line in lines.by_ref() {
        let was = as_written.next().unwrap_or("");
        let start = next;
        next += line.len();
        let content = line.trim_end_matches(['\n', '\r']);
        // A Qt import whose module another's line has, or the comment above
        // one taken out, which goes with it (`crate::unalias`).
        if content.trim().is_empty() && !was.trim().is_empty() {
            continue;
        }
        if header.ends_before(start..next) {
            body = Some((line, was));
            break;
        }
        match header.laid_out(lowered, start..start + content.len(), typed) {
            Some(statements) => {
                // A file indented as a whole is QML too; each line it is
                // laid out to keeps the indent of the line it came from.
                let indent = &content[..content.len() - content.trim_start().len()];
                let end = &line[content.len()..];
                for (at, statement) in statements.iter().enumerate() {
                    out.push_str(indent);
                    out.push_str(statement);
                    // The last keeps the line's own ending, so a file that
                    // ends on its imports ends as it did.
                    out.push_str(if at + 1 == statements.len() {
                        end
                    } else {
                        end_or_newline(end)
                    });
                }
            }
            None => out.push_str(line),
        }
    }
    let (first, was) = body.unzip();
    let lowered: Vec<&str> = first.into_iter().chain(lines).collect();
    let written: Vec<&str> = was.into_iter().chain(as_written).collect();
    if lowered.len() != written.len() {
        for line in lowered {
            out.push_str(line);
        }
        return out;
    }
    let unit = Unit::of(&written);
    for (at, (line, was)) in lowered.iter().zip(&written).enumerate() {
        laid_out(
            &mut out,
            line,
            was,
            &lowered[..at],
            &lowered[at + 1..],
            unit,
        );
    }
    out
}

/// The step a file is indented by, read from its lines as written: a tab
/// where its first indented line starts with one, else the least step in
/// spaces between one line and the next, four in a file with none.
#[derive(Clone, Copy)]
struct Unit {
    tabs: bool,
    spaces: usize,
}

impl Unit {
    fn of(lines: &[&str]) -> Self {
        let indents = lines
            .iter()
            .map(|line| line.trim_end_matches(['\n', '\r']))
            .filter(|line| !line.trim().is_empty())
            .map(|line| &line[..line.len() - line.trim_start().len()]);
        let tabs = indents
            .clone()
            .find(|indent| !indent.is_empty())
            .is_some_and(|indent| indent.starts_with('\t'));
        let widths: Vec<usize> = indents
            .filter(|indent| !indent.contains('\t'))
            .map(str::len)
            .collect();
        let spaces = widths
            .windows(2)
            .map(|pair| pair[0].abs_diff(pair[1]))
            .filter(|step| *step > 0)
            .min()
            .unwrap_or(4);
        Self { tabs, spaces }
    }

    /// One level in from `indent`, in the characters `indent` is made of,
    /// or the file's where it is empty.
    fn deeper(self, indent: &str) -> String {
        let tabs = if indent.is_empty() {
            self.tabs
        } else {
            indent.contains('\t')
        };
        if tabs {
            format!("{indent}\t")
        } else {
            format!("{indent}{}", " ".repeat(self.spaces))
        }
    }
}

/// The indent of the line among `before` and `head`, the last read first,
/// that opens the `]` or `}` `head` ends with: the member whose list or
/// object it closes, `head`'s own where it opens there too. Brackets in
/// strings and comments are not counted. `None` where no line opens it.
fn opener<'a>(before: &[&'a str], head: &'a str) -> Option<&'a str> {
    let mut depth = 0usize;
    let mut close = |brackets: Vec<u8>| {
        brackets.into_iter().rev().any(|bracket| {
            if matches!(bracket, b']' | b'}') {
                depth += 1;
                false
            } else {
                depth = depth.saturating_sub(1);
                depth == 0
            }
        })
    };
    if close(brackets(head)) {
        return Some(&head[..head.len() - head.trim_start().len()]);
    }
    before.iter().rev().find_map(|line| {
        close(brackets(line)).then(|| &line[..line.len() - line.trim_start().len()])
    })
}

/// The brackets of a line's code, in order, with those in a string, a
/// `//` comment or a `/* */` comment on the line left out.
fn brackets(line: &str) -> Vec<u8> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    let mut quote = None;
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if let Some(open) = quote {
            if byte == b'\\' {
                at += 1;
            } else if byte == open {
                quote = None;
            }
        } else if bytes[at..].starts_with(b"//") {
            break;
        } else if bytes[at..].starts_with(b"/*") {
            match line[at + 2..].find("*/") {
                Some(close) => at += close + 3,
                None => break,
            }
        } else if matches!(byte, b'"' | b'\'' | b'`') {
            quote = Some(byte);
        } else if matches!(byte, b'[' | b']' | b'{' | b'}') {
            found.push(byte);
        }
        at += 1;
    }
    found
}

/// `text` with each pragma its author wrote over several lines on one, as
/// `ljos fmt` has it: its value may be on the line below its name, and its
/// list go on over several. One with a comment inside it is left as it is.
fn pragmas_on_one_line(text: &str) -> String {
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, text);
    let changes: Vec<Change> = parsed
        .document
        .pragmas
        .iter()
        .filter_map(|pragma| {
            let as_written = ljos_syntax::text(text, pragma.span);
            let commented = parsed.comments.iter().any(|comment| {
                comment.span.start < pragma.span.end && comment.span.end > pragma.span.start
            });
            if commented || !as_written.contains('\n') {
                return None;
            }
            let values: Vec<&str> = pragma
                .values
                .iter()
                .map(|value| ljos_syntax::text(text, value.span))
                .collect();
            let mut replacement = format!("pragma {}", pragma.name);
            if !values.is_empty() {
                replacement.push_str(": ");
                replacement.push_str(&values.join(", "));
            }
            if as_written.ends_with(';') {
                replacement.push(';');
            }
            Some(Change {
                range: pragma.span.start as usize..pragma.span.end as usize,
                replacement,
            })
        })
        .collect();
    ljos_edit::splice(text, &changes)
}

/// Where the parser says a file's pragmas and imports are, and where its
/// root object starts below them.
struct Header {
    /// In order.
    statements: Vec<Range<usize>>,
    root: usize,
}

impl Header {
    fn of(text: &str) -> Self {
        let allocator = Allocator::default();
        let document = ljos_syntax::parse(&allocator, text).document;
        let pragmas = document.pragmas.iter().map(|pragma| pragma.span);
        let imports = document.imports.iter().map(|import| import.span);
        let modules = document.module_imports.iter().map(|import| import.span);
        let mut statements: Vec<Range<usize>> = pragmas
            .chain(imports)
            .chain(modules)
            .map(|span| span.start as usize..span.end as usize)
            .collect();
        statements.sort_by_key(|statement| (statement.start, statement.end));
        // A script's import is there twice, as TC39's and as QML's.
        statements.dedup();
        Self {
            statements,
            root: document.root.span.start as usize,
        }
    }

    /// Whether `line` is below the header: the root object starts on it or
    /// above it, and no pragma or import is on it.
    fn ends_before(&self, line: Range<usize>) -> bool {
        self.root < line.end
            && self
                .statements
                .last()
                .is_none_or(|statement| statement.end <= line.start)
    }

    /// The lines that `line` of `text` is laid out to where the pass wrote
    /// its pragma on it, `None` where it did not: each statement on one of
    /// its own without its `;`, the pragma left out where `typed`. A comment
    /// stays with what comes after it, one that ends the line with the last
    /// statement.
    fn laid_out(&self, text: &str, line: Range<usize>, typed: bool) -> Option<Vec<String>> {
        let bare = |text: &str| text.trim().trim_end_matches(';').trim_end().to_owned();
        // One that began on a line above, or goes on below, has its part
        // here.
        let here: Vec<Range<usize>> = self
            .statements
            .iter()
            .filter(|statement| statement.start < line.end && statement.end > line.start)
            .map(|statement| statement.start.max(line.start)..statement.end.min(line.end))
            .collect();
        if !here
            .iter()
            .any(|statement| bare(&text[statement.clone()]) == JAVASCRIPT)
        {
            return None;
        }
        let mut out: Vec<String> = Vec::new();
        // The comment before the next statement.
        let mut before = String::new();
        let comment = |between: &str, before: &mut String| {
            let between = between.trim();
            if !between.is_empty() {
                before.push_str(between);
                before.push(' ');
            }
        };
        let mut read = line.start;
        for statement in here {
            comment(&text[read..statement.start], &mut before);
            read = statement.end;
            let statement = bare(&text[statement]);
            if !(typed && statement == JAVASCRIPT) {
                out.push(std::mem::take(&mut before) + &statement);
            }
        }
        if line.contains(&self.root) {
            comment(&text[read..self.root], &mut before);
            out.push(before + text[self.root..line.end].trim_end());
            return Some(out);
        }
        comment(&text[read..line.end], &mut before);
        let after = before.trim_end();
        match out.last_mut() {
            _ if after.is_empty() => {}
            Some(last) => {
                last.push(' ');
                last.push_str(after);
            }
            None => out.push(after.to_owned()),
        }
        Some(out)
    }
}

/// One line below the imports, `line` as the pass made it of `was`, with
/// `before` and `after` the lines the pass made above and below it, and
/// `unit` the step the file is indented by.
fn laid_out<'a>(
    out: &mut String,
    line: &'a str,
    was: &str,
    before: &[&'a str],
    after: &[&str],
    unit: Unit,
) {
    let content = line.trim_end_matches(['\n', '\r']);
    let end = &line[content.len()..];
    let was = was.trim_end_matches(['\n', '\r']);
    if content.trim().is_empty() && !was.trim().is_empty() {
        return;
    }
    let rest = content.trim_start();
    let indent = &content[..content.len() - rest.len()];
    let Some((head, bindings, inside)) = written_out(was, content) else {
        out.push_str(line);
        return;
    };
    // A binding written after a `{` is a member of the object it opens, so
    // it is indented as the object's next line is, or a level in where that
    // line closes it. One written after a `]` or `}` is a member beside the
    // one whose list or object closes there, indented as the line that
    // opened it is, which the closing line need not be.
    let members = if inside {
        after
            .iter()
            .map(|next| next.trim_end_matches(['\n', '\r']))
            .find(|next| !next.trim().is_empty())
            .map(|next| &next[..next.len() - next.trim_start().len()])
            .filter(|deeper| deeper.len() > indent.len() && deeper.starts_with(indent))
            .map_or_else(|| unit.deeper(indent), str::to_owned)
    } else {
        let Some(member) = opener(before, head) else {
            out.push_str(line);
            return;
        };
        member.to_owned()
    };
    out.push_str(head.trim_end());
    out.push_str(end_or_newline(end));
    for (at, binding) in bindings.iter().enumerate() {
        out.push_str(&members);
        out.push_str(binding);
        out.push_str(if at + 1 == bindings.len() {
            end
        } else {
            end_or_newline(end)
        });
    }
}

/// The bindings the pass wrote at the end of `line`, which it made of
/// `was`: after the `{` that ends `was` (each ending in `;`, the third of
/// the result `true`), or after a `]` or `}` that ends a line of `was` with
/// no `;` (each after a `;`). `None` where it wrote none, or wrote what is
/// not a plain `name: value` binding.
fn written_out<'a>(was: &str, line: &'a str) -> Option<(&'a str, Vec<&'a str>, bool)> {
    let was = was.trim_end();
    let line = line.trim_end();
    if was.contains(['"', '\'', ';', '/']) {
        return None;
    }
    let (head, tail, inside) = if was.ends_with('{') {
        let braces = was.matches('{').count();
        let (at, _) = line.match_indices('{').nth(braces - 1)?;
        let tail = line[at + 1..].trim();
        (&line[..=at], tail.strip_suffix(';')?, true)
    } else {
        let (head, tail) = line.split_once(';')?;
        if !head.trim_end().ends_with([']', '}']) {
            return None;
        }
        (head, tail, false)
    };
    let bindings: Vec<&str> = tail.split(';').map(str::trim).collect();
    bindings
        .iter()
        .all(|binding| is_binding(binding))
        .then_some((head, bindings, inside))
}

/// `name: value`, the name dotted or not, the value one with no string,
/// list, object or call in it.
fn is_binding(text: &str) -> bool {
    let Some((name, value)) = text.split_once(':') else {
        return false;
    };
    let name = name.trim_end();
    let value = value.trim();
    !name.is_empty()
        && name.split('.').all(|part| {
            part.chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
        && !value.is_empty()
        && !value.contains(['"', '\'', '`', '{', '}', '[', ']', '(', ')', ':', ';'])
}

/// A line's ending, or `\n` for the last line of a file without one.
fn end_or_newline(end: &str) -> &str {
    if end.is_empty() { "\n" } else { end }
}

#[cfg(test)]
mod tests {
    use super::migrated;

    #[test]
    fn imports_go_on_lines_of_their_own_and_emptied_lines_go() {
        let written =
            "import QtQuick\nimport QtQuick.Layouts\nimport QtQuick.Controls.Basic\n\nRow {}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout\n\nimport Ljos.Controls.Basic\n\nRow {}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nimport Ljos.Layout\nimport Ljos.Controls.Basic\n\nRow {}\n"
        );
        assert_eq!(
            migrated(written, lowered, false),
            "pragma Scripts: JavaScript\nimport Ljos.Ui\nimport Ljos.Layout\nimport Ljos.Controls.Basic\n\nRow {}\n"
        );
    }

    /// QML compares `low < mid > (high)`, and TypeScript calls `low<mid>`.
    #[test]
    fn a_comparison_stays_one_where_the_scripts_are_typed() {
        let written = "import QtQuick\nItem {\n    a: low < mid > (high)\n}\n";
        let lowered = written.replace(
            "import QtQuick",
            "pragma Scripts: JavaScript; import Ljos.Ui",
        );
        assert_eq!(
            migrated(written, &lowered, true),
            "import Ljos.Ui\nItem {\n    a: (low < mid) > (high)\n}\n"
        );
        assert_eq!(
            migrated(written, &lowered, false),
            "pragma Scripts: JavaScript\nimport Ljos.Ui\nItem {\n    a: low < mid > (high)\n}\n"
        );
    }

    /// Below the imports nothing is read: an empty line where the file as
    /// written had an import-like line inside a string stays.
    #[test]
    fn only_the_imports_are_laid_out() {
        let written = "import QtQuick\nItem {\nproperty string s: \"\n\"\n}\n";
        let lowered =
            "pragma Scripts: JavaScript; import Ljos.Ui\nItem {\nproperty string s: \"\n\"\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nItem {\nproperty string s: \"\n\"\n}\n"
        );
    }

    #[test]
    fn a_comment_after_the_imports_stays_with_the_last() {
        let written = "// A dial.\nimport QtQuick // items; all\nimport QtQuick.Layouts\nItem {}";
        let lowered = "// A dial.\npragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout // items; all\n\nItem {}";
        assert_eq!(
            migrated(written, lowered, true),
            "// A dial.\nimport Ljos.Ui\nimport Ljos.Layout // items; all\nItem {}"
        );
    }

    /// The comment above an import taken out was emptied with it: its line
    /// goes too. One the file was written with empty stays.
    #[test]
    fn a_comment_emptied_with_its_import_goes() {
        let written =
            "import QtQuick\n// Q is for the animations\nimport QtQuick as Q\n//\nItem {}\n";
        let lowered = "\n\npragma Scripts: JavaScript; import Ljos.Ui\n//\nItem {}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\n//\nItem {}\n"
        );
    }

    /// A file indented as a whole, as one pasted from a document is: the
    /// pragma is still found, and every line keeps the indent.
    #[test]
    fn an_indented_file_keeps_its_indent() {
        let written = "  import QtQuick\n  import QtQuick.Layouts\n  Row {}\n";
        let lowered =
            "  pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout\n\n  Row {}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "  import Ljos.Ui\n  import Ljos.Layout\n  Row {}\n"
        );
        assert_eq!(
            migrated(written, lowered, false),
            "  pragma Scripts: JavaScript\n  import Ljos.Ui\n  import Ljos.Layout\n  Row {}\n"
        );
    }

    /// A licence header of several lines, as older Qt examples have, is
    /// read past to the imports under it.
    #[test]
    fn a_block_comment_of_several_lines_is_read_past() {
        let written = "/*\n * A dial.\n */\nimport QtQuick\nimport QtQuick.Layouts\nRow {}\n";
        let lowered = "/*\n * A dial.\n */\npragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout\n\nRow {}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "/*\n * A dial.\n */\nimport Ljos.Ui\nimport Ljos.Layout\nRow {}\n"
        );
    }

    /// A `//` or a `;` inside a quoted import or a `/* */` comment is not
    /// where a comment starts or an import ends.
    #[test]
    fn a_quoted_url_and_an_inline_comment_are_whole() {
        let written = "import QtQuick\nimport \"http://example.com/parts\"\nItem {}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui; import \"http://example.com/parts\" /* a; b */ // end\n\nItem {}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nimport \"http://example.com/parts\" /* a; b */ // end\nItem {}\n"
        );
    }

    /// A `/* */` comment the first import opened and a later line closes
    /// stays with the last import, and the import lines under it the pass
    /// emptied still go.
    #[test]
    fn a_block_comment_the_first_import_opens_is_read_past() {
        let written = "import QtQuick /* items,\n   all */\nimport QtQuick.Layouts\nRow {}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout /* items,\n   all */\n\nRow {}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nimport Ljos.Layout /* items,\n   all */\nRow {}\n"
        );
    }

    /// What follows a comment's `*/` on its line is read too: code there
    /// ends the header, so a string below that holds the pragma's text is
    /// left as it is.
    #[test]
    fn code_after_a_comment_on_its_line_ends_the_header() {
        for text in [
            "/* a */ Item { property string s: \"\npragma Scripts: JavaScript; import A\n\" }\n",
            "/* a\n */ Item { property string s: \"\npragma Scripts: JavaScript; import A\n\" }\n",
        ] {
            assert_eq!(migrated(text, text, true), text);
        }
    }

    /// An import above the pragma's line that opens a `/* */` comment a
    /// later line closes: the comment is the header's, and the pragma's
    /// line under it is still laid out.
    #[test]
    fn an_import_that_opens_a_comment_keeps_the_header_going() {
        let written =
            "/* c */ import A /* x\n y */\nimport QtQuick\nimport QtQuick.Layouts\nItem {}\n";
        let lowered = "/* c */ import A /* x\n y */\npragma Scripts: JavaScript; import B; import C\n\nItem {}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "/* c */ import A /* x\n y */\nimport B\nimport C\nItem {}\n"
        );
    }

    /// A pragma whose value, or the rest of whose list, is on a line below
    /// its name is the header's: it goes on one line, and the imports under
    /// it are laid out.
    #[test]
    fn a_pragma_over_several_lines_goes_on_one() {
        let (bound, both) = (
            "pragma ComponentBehavior: Bound",
            "pragma ValueTypeBehavior: Addressable, Assertable",
        );
        let commented =
            "pragma ValueTypeBehavior: // both\n\n  Addressable,\n  /* and */ Assertable // end";
        for (pragma, one_line) in [
            (bound, bound),
            ("pragma ComponentBehavior:\n  Bound", bound),
            ("pragma ComponentBehavior\n  : Bound", bound),
            ("pragma\n  ComponentBehavior\n  :\n\n  Bound", bound),
            ("pragma ValueTypeBehavior: Addressable,\n  Assertable", both),
            (
                "pragma ValueTypeBehavior\n  : Addressable\n  , Assertable",
                both,
            ),
            (
                "pragma Translator:\n  \"import A; {\" // why",
                "pragma Translator: \"import A; {\" // why",
            ),
            (commented, commented),
        ] {
            let written = format!("{pragma}\nimport QtQuick\nimport QtQuick.Layouts\n\nRow {{}}\n");
            let lowered = format!(
                "{pragma}\npragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout\n\n\nRow {{}}\n"
            );
            assert_eq!(
                migrated(&written, &lowered, true),
                format!("{one_line}\nimport Ljos.Ui\nimport Ljos.Layout\n\nRow {{}}\n")
            );
            assert_eq!(
                migrated(&written, &lowered, false),
                format!(
                    "{one_line}\npragma Scripts: JavaScript\nimport Ljos.Ui\nimport Ljos.Layout\n\nRow {{}}\n"
                )
            );
        }
    }

    /// The bindings below such a pragma are still laid out, by the step the
    /// file's objects are indented by and not a comment's above them.
    #[test]
    fn the_bindings_below_a_pragma_over_several_lines_are_laid_out() {
        let written =
            "pragma ComponentBehavior:\n  Bound\nimport QtQuick\n/*\n * A grid.\n */\nGrid {\n}\n";
        let lowered = "pragma ComponentBehavior:\n  Bound\npragma Scripts: JavaScript; import Ljos.Ui\n/*\n * A grid.\n */\nGrid { columns: 4;\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "pragma ComponentBehavior: Bound\nimport Ljos.Ui\n/*\n * A grid.\n */\nGrid {\n    columns: 4\n}\n"
        );
    }

    /// The pass's line where the import was not the first thing on it: what
    /// stood before it is kept, a comment with the import and a statement on
    /// a line of its own.
    #[test]
    fn what_stands_before_the_import_on_its_line_is_kept() {
        for (before, typed, javascript) in [
            (
                "/* c */ ",
                "/* c */ import Ljos.Ui\n",
                "/* c */ pragma Scripts: JavaScript\nimport Ljos.Ui\n",
            ),
            (
                "pragma Singleton; ",
                "pragma Singleton\nimport Ljos.Ui\n",
                "pragma Singleton\npragma Scripts: JavaScript\nimport Ljos.Ui\n",
            ),
            (
                "pragma ComponentBehavior:\n  Bound; ",
                "pragma ComponentBehavior: Bound\nimport Ljos.Ui\n",
                "pragma ComponentBehavior: Bound\npragma Scripts: JavaScript\nimport Ljos.Ui\n",
            ),
        ] {
            let written = format!("{before}import QtQuick\nItem {{}}\n");
            let lowered =
                format!("{before}pragma Scripts: JavaScript; import Ljos.Ui\nItem {{}}\n");
            assert_eq!(
                migrated(&written, &lowered, true),
                format!("{typed}Item {{}}\n")
            );
            assert_eq!(
                migrated(&written, &lowered, false),
                format!("{javascript}Item {{}}\n")
            );
        }
    }

    /// Two imports written on one line, and the root object after one.
    #[test]
    fn what_stands_after_the_import_on_its_line_goes_on_its_own() {
        assert_eq!(
            migrated(
                "import QtQuick; import QtQuick.Layouts\nRow {}\n",
                "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout\nRow {}\n",
                true
            ),
            "import Ljos.Ui\nimport Ljos.Layout\nRow {}\n"
        );
        assert_eq!(
            migrated(
                "import QtQuick; Item {}\n",
                "pragma Scripts: JavaScript; import Ljos.Ui; Item {}\n",
                true
            ),
            "import Ljos.Ui\nItem {}\n"
        );
        assert_eq!(
            migrated(
                "import QtQuick; /* a */ Item {}\n",
                "pragma Scripts: JavaScript; import Ljos.Ui; /* a */ Item {}\n",
                true
            ),
            "import Ljos.Ui\n/* a */ Item {}\n"
        );
    }

    /// What the pass writes out after an object's `{` goes on lines of its
    /// own, indented as the object's members are.
    #[test]
    fn a_binding_written_after_a_brace_goes_on_a_line_of_its_own() {
        let written =
            "import QtQuick.Layouts\nColumnLayout {\n  RowLayout {\n      Text {}\n  }\n}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Layout\nColumn { spacing: 5;\n  Row { spacing: 5; Layout.fillWidth: false;\n      Text {}\n  }\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Layout\nColumn {\n  spacing: 5\n  Row {\n      spacing: 5\n      Layout.fillWidth: false\n      Text {}\n  }\n}\n"
        );
    }

    /// An object whose next line closes it has its members a level in.
    #[test]
    fn a_member_of_an_object_with_nothing_else_is_a_level_in() {
        let written = "import QtQuick\nItem {\n    Grid {\n    }\n}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui\nItem {\n    Grid { columns: 4;\n    }\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nItem {\n    Grid {\n        columns: 4\n    }\n}\n"
        );
    }

    #[test]
    fn a_binding_written_after_a_list_goes_on_a_line_of_its_own() {
        let written = "import QtQuick\nListView {\n    model: ListModel {\n        ListElement { a: 1 }\n    }\n}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui\nListView {\n    readonly property list<Rows.Row> rows: [\n        { a: 1 }\n    ]; model: rows\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nListView {\n    readonly property list<Rows.Row> rows: [\n        { a: 1 }\n    ]\n    model: rows\n}\n"
        );
    }

    /// A tab-indented file's members a level in are a tab in, not four
    /// spaces.
    #[test]
    fn a_member_a_level_in_is_indented_as_the_file_is() {
        let written = "import QtQuick\nItem {\n\tGrid {\n\t}\n}\n";
        let lowered =
            "pragma Scripts: JavaScript; import Ljos.Ui\nItem {\n\tGrid { columns: 4;\n\t}\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nItem {\n\tGrid {\n\t\tcolumns: 4\n\t}\n}\n"
        );
        // A file indented by two spaces, the object at its top level.
        let written = "import QtQuick\nGrid {\n}\nItem {\n  x: 1\n}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui\nGrid { columns: 4;\n}\nItem {\n  x: 1\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nGrid {\n  columns: 4\n}\nItem {\n  x: 1\n}\n"
        );
    }

    /// A list whose last element closes on the line of its `]`: the binding
    /// after it is indented as the member that opened the list is, not as
    /// the element.
    #[test]
    fn a_binding_after_a_list_closed_on_its_last_element_is_the_members() {
        let written = "import QtQuick\nListView {\n\tmodel: ListModel {\n\t\tListElement { a: \"[\" }\n\t\tListElement { a: 1 } }\n}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui\nListView {\n\treadonly property list<Rows.Row> rows: [\n\t\t{ a: \"[\" },\n\t\t{ a: 1 } ]; model: rows\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nListView {\n\treadonly property list<Rows.Row> rows: [\n\t\t{ a: \"[\" },\n\t\t{ a: 1 } ]\n\tmodel: rows\n}\n"
        );
    }

    /// A list the pass opens and closes on one line: the binding after it
    /// is the member's, on a line of its own at that line's indent.
    #[test]
    fn a_binding_after_a_list_on_one_line_goes_on_a_line_of_its_own() {
        let written =
            "import QtQuick\nListView {\n    model: ListModel { ListElement { a: 1 } }\n}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui\nListView {\n    readonly property list<Rows.Row> rows: [ { a: 1 } ]; model: rows\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nListView {\n    readonly property list<Rows.Row> rows: [ { a: 1 } ]\n    model: rows\n}\n"
        );
    }

    /// The same for an object opened and closed on one line.
    #[test]
    fn a_binding_after_an_object_on_one_line_goes_on_a_line_of_its_own() {
        let written = "import QtQuick\nItem {\n\tx: Foo { }\n}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui\nItem {\n\tx: Foo { }; y: 1\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nItem {\n\tx: Foo { }\n\ty: 1\n}\n"
        );
    }

    /// A line the pass emptied goes; an empty line as written stays.
    #[test]
    fn a_line_the_pass_emptied_goes() {
        let written = "import QtQuick\nItem {\n\n    PropertyChanges {\n        target: box\n        width: 3\n    }\n}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui\nItem {\n\n    PropertyChanges {\n\n        box.width: 3\n    }\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nItem {\n\n    PropertyChanges {\n        box.width: 3\n    }\n}\n"
        );
    }

    /// What is not a plain binding the pass wrote is left where it is: a
    /// line that had a `;`, a string or a comment as written, and anything
    /// after a `{` that is not `name: value;`.
    #[test]
    fn what_a_person_wrote_on_one_line_stays_there() {
        let written =
            "import QtQuick\nItem { // a\n    Row { x: 1;\n    }\n    Column {\n    }\n}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui\nItem { // a\n    Row { x: 1; spacing: 5;\n    }\n    Column { f(); \n    }\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nItem { // a\n    Row { x: 1; spacing: 5;\n    }\n    Column { f(); \n    }\n}\n"
        );
    }

    /// Where the two files do not have as many lines, no line below the
    /// imports is read beside another.
    #[test]
    fn a_file_of_another_length_is_left_below_its_imports() {
        let written = "import QtQuick\nItem {\n    x: 1\n}\n";
        let lowered = "pragma Scripts: JavaScript; import Ljos.Ui\nItem {\n\n    Row { spacing: 5;\n    }\n}\n";
        assert_eq!(
            migrated(written, lowered, true),
            "import Ljos.Ui\nItem {\n\n    Row { spacing: 5;\n    }\n}\n"
        );
    }

    #[test]
    fn carriage_returns_are_kept() {
        let written = "import QtQuick\r\nimport QtQuick.Layouts\r\nRow {}\r\n";
        let lowered =
            "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout\r\n\r\nRow {}\r\n";
        assert_eq!(
            migrated(written, lowered, false),
            "pragma Scripts: JavaScript\r\nimport Ljos.Ui\r\nimport Ljos.Layout\r\nRow {}\r\n"
        );
    }
}
