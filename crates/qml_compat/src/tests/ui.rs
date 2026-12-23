//! Tests of the core visual types: `Item`, `Rectangle`, member renames.

use super::*;

/// An import written over two lines, by itself or with the name it brings
/// its types under below it, lowers to as many: an error in the lowered
/// file is on the line it is on in the file as written.
#[test]
fn an_import_over_two_lines_keeps_the_lines_below() {
    assert_eq!(
        lowered("import\n  QtQuick // items\nimport\n  QtQuick.Layouts\nItem { }\n"),
        "\npragma Scripts: JavaScript; import Ljos.Ui // items\n\nimport Ljos.Layout\nItem { }\n"
    );
}

/// What the `;` of an import keeps off its line's next statement is kept
/// off the import written for it.
#[test]
fn an_import_keeps_its_semicolon_before_more_on_its_line() {
    for (source, now) in [
        (
            "import QtQuick; import QtQuick.Layouts\nItem { }\n",
            "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout\nItem { }\n",
        ),
        (
            "import QtQuick; Item { }\n",
            "pragma Scripts: JavaScript; import Ljos.Ui; Item { }\n",
        ),
        (
            "import QtQuick 2.15;\nItem { }\n",
            "pragma Scripts: JavaScript; import Ljos.Ui\nItem { }\n",
        ),
        (
            "import QtQuick\n  2.15; Item { }\n",
            "\npragma Scripts: JavaScript; import Ljos.Ui; Item { }\n",
        ),
    ] {
        assert_eq!(lowered(source), now);
    }
}

#[test]
fn a_script_reads_the_new_name_off_an_id() {
    let text = lowered(
        "import QtQuick\nItem {\n    Rectangle { id: r }\n    Text { id: t }\n    \
         Component.onCompleted: { t.color = r.color; r.colorChanged.connect(f) }\n    \
         function f() {}\n}\n",
    );
    assert!(
        text.contains("t.color = r.fill; r.fillChanged.connect(f)"),
        "{text}"
    );
}

#[test]
fn an_unqualified_member_is_the_scope_objects() {
    let text = lowered(
        "import QtQuick\nRectangle {\n    width: 10\n    onColorChanged: console.log(color)\n    \
         Item { height: color.r }\n    Text { width: color.r }\n}\n",
    );
    assert!(text.contains("onFillChanged: console.log(fill)"), "{text}");
    // An Item has no colour: it is the root's.
    assert!(text.contains("Item { height: fill.r }"), "{text}");
    assert!(text.contains("Text { width: color.r }"), "{text}");
}

/// Ljós refuses a declaration that overrides one of `Item`'s final members,
/// so a file declaring one is kept rather than written for `ljos check` to
/// refuse.
#[test]
fn a_property_named_as_a_final_member_keeps_the_file() {
    let item = qt_types::module(MODULE)
        .and_then(|m| m.type_named("Item"))
        .expect("Ljos.Ui has Item");
    let finals: Vec<_> = item
        .properties
        .iter()
        .filter(|p| item.is_final_property(p.name))
        .map(|p| p.name)
        .collect();
    assert!(finals.contains(&"right"), "{finals:?}");
    for name in finals {
        for root in ["Item", "Rectangle", "Text"] {
            let source = format!("import QtQuick\n{root} {{ property int {name}: 0 }}\n");
            let Outcome::Kept(kept) = lower(&source, &no_locals) else {
                panic!("lowered: {source}");
            };
            assert_eq!(
                kept.to_string(),
                format!(
                    "it declares `{name}`, which Ljós's `Item` has as a final member: give it \
                     another name"
                ),
                "{source}"
            );
            assert_eq!(kept.at, source.find("property").unwrap(), "{source}");
        }
    }
    // On an object inside the root too.
    assert!(
        kept_for("import QtQuick\nItem {\n    Rectangle { property real top: 4 }\n}\n")
            .contains("it declares `top`, which Ljós's `Item`")
    );
}

/// A name no final member has, and `required` marking an inherited member,
/// are lowered.
#[test]
fn a_property_of_another_name_is_lowered() {
    assert!(
        lowered("import QtQuick\nItem { property int rightEdge: 0 }\n")
            .contains("property int rightEdge: 0")
    );
    lowered("import QtQuick\nItem { required width }\n");
}

/// A file of the project, lowered or kept in Qt's QML, is read by Ljós as
/// built on what its root is, whose final members it has, through as many
/// files as it takes to reach one of Qt's types.
#[test]
fn a_final_member_of_what_a_file_of_the_project_is_built_on_keeps_the_file() {
    for kept in [false, true] {
        let locals = |name: &str| match name {
            "Facets" => Some(Root {
                kept,
                ..root_of("Item", &[])
            }),
            "Panel" => Some(Root {
                kept,
                ..root_of("Facets", &[])
            }),
            _ => None,
        };
        for of in ["Facets", "Panel"] {
            let source =
                format!("import QtQuick\nRectangle {{\n    {of} {{ property real top: 4 }}\n}}\n");
            let Outcome::Kept(found) = lower(&source, &locals) else {
                panic!("lowered: {of}, kept {kept}");
            };
            assert_eq!(
                found.to_string(),
                "it declares `top`, which Ljós's `Item` has as a final member: give it another name",
                "{of}, kept {kept}"
            );
            assert_eq!(found.at, source.find("property").unwrap());
            let other = source.replace("top", "inset");
            let Outcome::Lowered(_) = lower(&other, &locals) else {
                panic!("kept: {of}, kept {kept}");
            };
        }
    }
}
