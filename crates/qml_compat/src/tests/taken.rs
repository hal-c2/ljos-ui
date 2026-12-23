//! A name of Ljós's the pass writes that is something else in the file.

use super::*;

/// What `source` is kept for first, and the text there.
fn kept_at(source: &str, locals: &dyn Fn(&str) -> Option<Root>) -> (Cause, String) {
    match lower(source, &locals) {
        Outcome::Kept(kept) => (kept.cause, source[kept.at..].to_owned()),
        other => panic!("lowered: {other:?}"),
    }
}

fn taken(name: &str, by: Taker) -> Cause {
    Cause::NameTaken {
        name: name.to_owned(),
        by,
    }
}

/// `component Row: RowLayout { }` would be a `Row` based on itself, and an
/// object of a type Ljós calls `Row` would be the component: whatever type
/// is lowered to the name, and wherever the pass writes it (#1660).
#[test]
fn a_new_name_an_inline_component_has_keeps_the_file() {
    for (objects, name, at) in [
        (
            "component Row: RowLayout { Item { Layout.fillWidth: true } }",
            "Row",
            "RowLayout",
        ),
        (
            "component Column: ColumnLayout { Item { Layout.fillHeight: true } }",
            "Column",
            "ColumnLayout",
        ),
        ("component Tap: TapHandler { }", "Tap", "TapHandler"),
        ("component Object: QtObject { }", "Object", "QtObject"),
        // Not the component's own base: another object would be made one.
        (
            "component Grid: Item { } GridLayout { }",
            "Grid",
            "GridLayout",
        ),
        // An attached object's type is found as any other is.
        (
            "component DragSource: Item { } Drag.active: true",
            "DragSource",
            "Drag.active",
        ),
        (
            "id: it; component DragSource: Item { } property bool d: it.Drag.active",
            "DragSource",
            "Drag.active",
        ),
        // A name a script reads.
        (
            "component Tap: Item { } property int p: TapHandler.ReleaseWithinBounds",
            "Tap",
            "TapHandler.ReleaseWithinBounds",
        ),
    ] {
        let source = format!("import QtQuick\nimport QtQuick.Layouts\nItem {{ {objects} }}\n");
        let (cause, text) = kept_at(&source, &no_locals);
        assert_eq!(cause, taken(name, Taker::Component), "{source}");
        assert!(text.starts_with(at), "{at} in {source}, not {text}");
    }
}

/// Text a rule adds names types as much as a rename does.
#[test]
fn a_name_a_rule_adds_that_an_inline_component_has_keeps_the_file() {
    let source = "import QtQuick\nimport QtQuick.Layouts\nItem { component Align: Item { }\n    RowLayout { Rectangle { implicitWidth: 5; implicitHeight: 5 } } }\n";
    let (cause, _) = kept_at(source, &no_locals);
    assert_eq!(cause, taken("Align", Taker::Component));
}

#[test]
fn a_new_name_the_file_imports_something_under_keeps_it() {
    let source =
        "import QtQuick\nimport QtQuick.Layouts\nimport \"parts\" as Row\nItem { RowLayout { } }\n";
    let (cause, text) = kept_at(source, &no_locals);
    assert_eq!(cause, taken("Row", Taker::Qualifier));
    assert!(text.starts_with("RowLayout"), "{text}");
}

#[test]
fn a_new_name_a_script_binds_keeps_the_file() {
    let source = "import QtQuick\nItem { function f() { const Tap = 1; return TapHandler.ReleaseWithinBounds + Tap } }\n";
    let (cause, text) = kept_at(source, &no_locals);
    assert_eq!(cause, taken("Tap", Taker::Local));
    assert!(text.starts_with("TapHandler"), "{text}");
}

/// Asked for every reason, each place is one.
#[test]
fn every_new_name_that_is_taken_is_said() {
    let source = "import QtQuick\nimport QtQuick.Layouts\nItem { component Row: RowLayout { Item { Layout.fillWidth: true } }\n    component Column: ColumnLayout { Item { Layout.fillHeight: true } } }\n";
    let why = |name: &str, at: &str| {
        format!(
            "{}: lowered, it names Ljós's `{name}` here, and `{name}` is an inline component of \
             the file: give that another name",
            source.find(at).unwrap()
        )
    };
    assert_eq!(
        said(source),
        [why("Row", "RowLayout"), why("Column", "ColumnLayout")]
    );
}

/// An inline component is what its name means before any import: one named
/// as a type of Qt's is not lowered as Qt's.
#[test]
fn an_inline_component_named_as_a_type_of_qts_is_the_files() {
    for objects in [
        "component Row: Item { }\n    Row { Item { x: 5; width: 5 } }",
        "component MouseArea: Item { }\n    MouseArea { }",
    ] {
        let text = lowered(&format!("import QtQuick\nItem {{ {objects} }}\n"));
        assert!(
            text.ends_with(&format!("\nItem {{ {objects} }}\n")),
            "{text}"
        );
    }
}

/// A file that does not import `QtQuick` finds a `Rectangle.qml` beside it,
/// and the lowered one, which imports Ljós's modules, would not.
#[test]
fn a_file_beside_is_found_where_qt_quick_is_not_imported() {
    let beside = |name: &str| (name == "Rectangle").then(|| root_of("Item", &[]));
    let (cause, _) = kept_at(
        "import QtQuick.Layouts\nRowLayout { Rectangle { Layout.fillWidth: true } }\n",
        &beside,
    );
    assert_eq!(
        cause,
        Cause::FoundFirst {
            name: "Rectangle".into(),
            is: Some(Owner::Project),
            module: MODULE
        }
    );
}
