//! Doc comments read from the tree as written and from the lowered one,
//! which the compiler reads (docs/DIALECT.md §4.26).

use ljos_syntax::docs::{DocKind, doc_comments};
use ljos_syntax::{Allocator, parse, parse_lowered};

const DIAL: &str = "\
/// A dial.
Item {
    property int mode: match (1) { when 1: 2; default: 3 }

    /// How full the dial is.
    /// @param unused not a parameter
    property real level: 0
}
";

#[test]
fn the_lowered_text_has_the_same_descriptions() {
    let allocator = Allocator::default();
    let written = parse(&allocator, DIAL);
    assert!(written.is_ok(), "{:?}", written.diagnostics);
    let from_written = doc_comments(DIAL, &written.document, &written.comments);

    let lowered = parse_lowered(&allocator, DIAL);
    assert!(lowered.parsed.is_ok(), "{:?}", lowered.parsed.diagnostics);
    assert_ne!(lowered.text, DIAL, "the file has a `match` to lower");
    let from_lowered = doc_comments(
        lowered.text,
        &lowered.parsed.document,
        &lowered.parsed.comments,
    );

    let texts = |found: &ljos_syntax::docs::DocComments, source: &str| {
        found
            .comments
            .iter()
            .map(|c| (c.target.clone(), c.texts(source).join("\n")))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        texts(&from_written, DIAL),
        texts(&from_lowered, lowered.text)
    );
    assert!(from_written.findings.is_empty());
    let level = &from_written.comments[1];
    assert_eq!(
        level.target.member,
        Some((DocKind::Property, "level".to_string()))
    );
    assert_eq!(
        level.texts(DIAL),
        ["How full the dial is.", "@param unused not a parameter"]
    );
}
