//! A `.ljos` file's `///` comments (docs/DIALECT.md §4.26): the IR's
//! section of descriptions, and the warnings about a comment's form.

use ljos_compiler::{Code, Compiled, Diagnostic, Project, Severity, compile_file};
use ljos_ir::docs::MemberKind;
use oracle::Runtime;

use crate::oracle;

fn compiled(project: &Project<Runtime>, key: &str) -> Compiled {
    compile_file(project, key).unwrap_or_else(|diagnostics| panic!("{diagnostics:#?}"))
}

fn of(compiled: &Compiled, code: Code) -> Vec<&Diagnostic> {
    compiled
        .diagnostics
        .iter()
        .filter(|d| d.code == code)
        .collect()
}

const DIAL: &str = "\
/// A dial that shows a level between 0 and 1.
Item {
    /// How full the dial is, from 0 to 1.
    ///
    /// A value outside the range is clamped.
    property real level: 0

    /// The user let go at a new level.
    /// @param level the level the dial was left at
    signal released(level: real)

    /// @deprecated use `level`
    property real value: level

    /// Moves the dial.
    function nudge(by: real): void { level = level + by }

    /// What the dial shows.
    enum Shown { Level, Value }

    /// A tick on the dial.
    component Tick: Item {
        /// Where it stands.
        property real at: 0
    }
}
";

#[test]
fn the_descriptions_are_a_section_of_the_ir() {
    let mut project = Project::new(Runtime::new());
    project.add_ljos("Dial", DIAL);
    let compiled = compiled(&project, "Dial");
    let warnings: Vec<_> = compiled
        .diagnostics
        .iter()
        .filter(|d| matches!(d.code, Code::DocDetached | Code::DocTag | Code::DocStyle))
        .collect();
    assert!(warnings.is_empty(), "{warnings:#?}");

    let docs = &compiled.file.docs;
    assert_eq!(docs.entries.len(), 8, "{docs:#?}");
    assert_eq!(
        docs.component(None).map(|t| t.summary()).as_deref(),
        Some("A dial that shows a level between 0 and 1.")
    );
    let level = docs.member(None, "level").expect("level is described");
    assert_eq!(level.summary(), "How full the dial is, from 0 to 1.");
    assert_eq!(
        level.description,
        "How full the dial is, from 0 to 1.\n\nA value outside the range is clamped."
    );
    let released = docs
        .member(None, "released")
        .expect("released is described");
    assert_eq!(released.params[0].name, "level");
    assert_eq!(released.params[0].text, "the level the dial was left at");
    let value = docs.member(None, "value").expect("value is described");
    assert_eq!(value.description, "");
    assert_eq!(value.deprecated.as_deref(), Some("use `level`"));
    assert!(docs.member(None, "nudge").is_some());
    assert!(docs.member(None, "Shown").is_some());
    assert_eq!(
        docs.component(Some("Tick")).map(|t| t.summary()).as_deref(),
        Some("A tick on the dial.")
    );
    let at = docs
        .entries
        .iter()
        .find(|d| d.component.as_deref() == Some("Tick") && d.member.is_some())
        .expect("Tick's property is described");
    assert_eq!(
        at.member.as_ref().map(|m| m.kind),
        Some(MemberKind::Property)
    );
}

#[test]
fn a_qml_file_keeps_its_comments_as_comments() {
    let mut project = Project::new(Runtime::new());
    project.add(
        "Dial",
        "import QtQuick\nItem {\n    /// How full.\n\n    property real level: 0\n    /** Old style. */\n    property real other: 0\n}\n",
    );
    let compiled = compiled(&project, "Dial");
    assert!(compiled.file.docs.is_empty());
    assert!(of(&compiled, Code::DocDetached).is_empty());
    assert!(of(&compiled, Code::DocStyle).is_empty());
}

#[test]
fn a_blank_line_detaches_a_comment() {
    let mut project = Project::new(Runtime::new());
    project.add_ljos(
        "Dial",
        "Item {\n  /// How full the dial is.\n\n  property real level: 0\n}\n",
    );
    let compiled = compiled(&project, "Dial");
    assert!(compiled.file.docs.is_empty());
    let found = of(&compiled, Code::DocDetached);
    assert_eq!(found.len(), 1, "{:#?}", compiled.diagnostics);
    assert_eq!(found[0].severity, Severity::Warning);
    assert_eq!((found[0].span.line, found[0].span.column), (2, 3));
    assert_eq!(
        found[0].message,
        "a `///` comment describes the declaration right after it; a blank line keeps this \
         one from `level`"
    );
    assert_eq!(Code::DocDetached.as_str(), "doc-detached");
}

#[test]
fn a_jsdoc_block_is_the_wrong_form() {
    let mut project = Project::new(Runtime::new());
    project.add_ljos(
        "Dial",
        "Item {\n  /** How full the dial is. */\n  property real level: 0\n}\n",
    );
    let compiled = compiled(&project, "Dial");
    let found = of(&compiled, Code::DocStyle);
    assert_eq!(found.len(), 1, "{:#?}", compiled.diagnostics);
    assert_eq!(found[0].severity, Severity::Warning);
    assert_eq!((found[0].span.line, found[0].span.column), (2, 3));
    assert_eq!(
        found[0].message,
        "a `.ljos` file describes a declaration with `///` lines"
    );
    assert_eq!(Code::DocStyle.as_str(), "doc-style");
}

#[test]
fn another_tag_is_a_warning_at_its_at_sign() {
    let mut project = Project::new(Runtime::new());
    project.add_ljos(
        "Dial",
        "Item {\n  /// How full the dial is.\n  /// @since 2.1\n  property real level: 0\n}\n",
    );
    let compiled = compiled(&project, "Dial");
    let found = of(&compiled, Code::DocTag);
    assert_eq!(found.len(), 1, "{:#?}", compiled.diagnostics);
    assert_eq!(found[0].severity, Severity::Warning);
    assert_eq!((found[0].span.line, found[0].span.column), (3, 7));
    assert_eq!(
        found[0].message,
        "`@since` is not a tag Ljós reads; it reads `@param`, `@deprecated` and `@example`"
    );
    assert_eq!(Code::DocTag.as_str(), "doc-tag");
    // The tag's line is still the description's.
    let level = compiled.file.docs.member(None, "level").expect("described");
    assert_eq!(level.description, "How full the dial is.\n@since 2.1");
}

#[test]
fn a_triple_slash_directive_is_forbidden() {
    let mut project = Project::new(Runtime::new());
    project.add_ljos("Dial", "/// <reference path=\"dial.d.ts\" />\nItem {\n}\n");
    let said = match compile_file(&project, "Dial") {
        Ok(compiled) => compiled.diagnostics,
        Err(diagnostics) => diagnostics,
    };
    let found: Vec<_> = said
        .iter()
        .filter(|d| d.code == Code::TsForbidden)
        .collect();
    assert_eq!(found.len(), 1, "{said:#?}");
    assert_eq!(found[0].severity, Severity::Error);
    assert_eq!((found[0].span.line, found[0].span.column), (1, 1));
}

#[test]
fn a_file_lowered_with_match_has_its_descriptions_where_written() {
    let mut project = Project::new(Runtime::new());
    project.add_ljos(
        "Dial",
        "Item {\n  property int mode: match (1) { when 1: 2; default: 3 }\n  /// How full.\n  /// @since 2.1\n  property real level: 0\n}\n",
    );
    let compiled = compiled(&project, "Dial");
    let found = of(&compiled, Code::DocTag);
    assert_eq!(found.len(), 1, "{:#?}", compiled.diagnostics);
    assert_eq!((found[0].span.line, found[0].span.column), (4, 7));
    assert_eq!(
        compiled
            .file
            .docs
            .member(None, "level")
            .map(|t| t.summary())
            .as_deref(),
        Some("How full. @since 2.1")
    );
}
