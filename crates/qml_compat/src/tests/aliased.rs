//! A module of Qt's imported under a name (`import QtQuick as Q`) is
//! lowered as the same file imported without it: `Q.Item` is `Item`
//! (docs/DIALECT.md §6.3). Verified on Qt 6.11.2: `Q.Text.AlignRight` is 2,
//! `x instanceof Q.Item` is true, `Q.Qt` is `Qt`, and a file that imports
//! `QtQuick` under a name alone and names `Text` or `Component` bare does
//! not load.

use super::*;

/// `aliased` lowers to what `plain` does, with edits of `aliased` that
/// each keep to a line.
fn same(aliased: &str, plain: &str) {
    let Outcome::Lowered(lowered) = lower(aliased, &no_locals) else {
        panic!("not lowered: {:?}", lower(aliased, &no_locals));
    };
    let expected = match lower(plain, &no_locals) {
        Outcome::Lowered(lowered) => lowered.text,
        other => panic!("{plain} is not lowered: {other:?}"),
    };
    assert_eq!(lowered.text, expected, "{aliased}");
    assert_eq!(ljos_edit::splice(aliased, &lowered.changes), lowered.text);
    for pair in lowered.changes.windows(2) {
        assert!(
            pair[0].range.end <= pair[1].range.start,
            "{:?}",
            lowered.changes
        );
    }
    for change in &lowered.changes {
        assert!(!aliased[change.range.clone()].contains('\n'), "{change:?}");
    }
}

#[test]
fn types_made_under_a_name_are_lowered_as_without_it() {
    same(
        "import QtQuick as Q\nQ.Item { }\n",
        "import QtQuick\nItem { }\n",
    );
    same(
        "import QtQuick 2.15 as Q\nQ.Rectangle {\n  color: \"red\"\n  Q.Text { text: \"a\"; color: \"blue\" }\n  Q.MouseArea { anchors.fill: parent }\n  Q.Timer { interval: 10 }\n}\n",
        "import QtQuick 2.15\nRectangle {\n  color: \"red\"\n  Text { text: \"a\"; color: \"blue\" }\n  MouseArea { anchors.fill: parent }\n  Timer { interval: 10 }\n}\n",
    );
}

#[test]
fn property_and_parameter_types_under_a_name_are_lowered_as_without_it() {
    same(
        "import QtQuick as Q\nQ.Item {\n  property Q.Item p\n  property list<Q.Item> ps\n  signal moved(Q.Item to)\n}\n",
        "import QtQuick\nItem {\n  property Item p\n  property list<Item> ps\n  signal moved(Item to)\n}\n",
    );
}

#[test]
fn attached_and_enum_uses_under_a_name_are_lowered_as_without_it() {
    same(
        "import QtQuick as Q\nQ.Item {\n  Q.Keys.onPressed: (event) => event.accepted = true\n  Q.Component.onCompleted: console.log(\"up\")\n  Q.Text {\n    horizontalAlignment: Q.Text.AlignRight\n    color: Q.Qt.rgba(1, 0, 0, 1)\n  }\n}\n",
        "import QtQuick\nItem {\n  Keys.onPressed: (event) => event.accepted = true\n  Component.onCompleted: console.log(\"up\")\n  Text {\n    horizontalAlignment: Text.AlignRight\n    color: Qt.rgba(1, 0, 0, 1)\n  }\n}\n",
    );
}

#[test]
fn a_script_that_asks_instanceof_under_a_name_is_lowered_as_without_it() {
    same(
        "import QtQuick as Q\nQ.Item {\n  Q.Text { id: label }\n  function isItem(x) { return x instanceof Q.Item }\n  property bool text: label instanceof Q.Text\n}\n",
        "import QtQuick\nItem {\n  Text { id: label }\n  function isItem(x) { return x instanceof Item }\n  property bool text: label instanceof Text\n}\n",
    );
}

#[test]
fn the_modules_of_qts_that_ljos_keeps_are_lowered_under_a_name_too() {
    same(
        "import QtQuick\nimport QtQuick.Controls.Basic as C\nC.Button { text: \"a\" }\n",
        "import QtQuick\nimport QtQuick.Controls.Basic\nButton { text: \"a\" }\n",
    );
    same(
        "import QtQuick as Q\nimport QtQuick.Shapes as Q\nQ.Shape { Q.ShapePath { strokeColor: \"red\" } }\n",
        "import QtQuick\nimport QtQuick.Shapes\nShape { ShapePath { strokeColor: \"red\" } }\n",
    );
    same(
        "import QtQuick\nimport QtQml.Models as M\nItem { }\n",
        "import QtQuick\nimport QtQml.Models\nItem { }\n",
    );
}

/// A script's own `Q` is not the import's: it is read as it is.
#[test]
fn a_local_called_as_the_import_is_its_own() {
    same(
        "import QtQuick as Q\nQ.Item { function f(Q) { return Q.width } }\n",
        "import QtQuick\nItem { function f(Q) { return Q.width } }\n",
    );
}

#[test]
fn a_translated_text_under_a_name_is_where_the_file_has_it() {
    let source = "import QtQuick as Q\nQ.Text { text: qsTr(\"Hi\") }\n";
    let Outcome::Lowered(lowered) = lower(source, &no_locals) else {
        panic!("not lowered");
    };
    let at = source.find("qsTr").unwrap();
    assert_eq!(
        lowered.messages.iter().map(|m| m.at).collect::<Vec<_>>(),
        [at]
    );
}

fn aliased_cause(source: &str) -> (Aliased, usize) {
    match lower(source, &no_locals) {
        Outcome::Kept(Kept {
            cause: Cause::Aliased(aliased),
            at,
        }) => (aliased, at),
        other => panic!("{source}: {other:?}"),
    }
}

/// What the pass cannot write without `Q.` and mean the same keeps the
/// file, and says what and where.
#[test]
fn a_use_the_name_cannot_be_taken_from_keeps_the_file() {
    let source = "import QtQuick as Q\nQ.Item { Item { } }\n";
    assert_eq!(
        aliased_cause(source),
        (
            Aliased::Bare {
                name: "Item".into(),
                qualifier: "Q".into()
            },
            source.rfind("Item {").unwrap()
        )
    );
    assert!(matches!(
        aliased_cause("import QtQuick as Q\nQ.Item { Component.onCompleted: {} }\n").0,
        Aliased::Bare { name, .. } if name == "Component"
    ));
    assert!(matches!(
        aliased_cause("import QtQuick as Q\nQ.Item { property int a: Text.AlignLeft }\n").0,
        Aliased::Bare { name, .. } if name == "Text"
    ));
    assert_eq!(
        aliased_cause("import QtQuick as Q\nQ.Item { Q.Nope { } }\n").0,
        Aliased::NotAType {
            qualifier: "Q".into(),
            name: "Nope".into()
        }
    );
    assert_eq!(
        aliased_cause("import QtQuick as Q\nQ.Item { property var m: Q }\n").0,
        Aliased::Read {
            qualifier: "Q".into()
        }
    );
    assert_eq!(
        aliased_cause(
            "import QtQuick as Q\nQ.Item { function f() { let Text = 1; return Q.Text.AlignLeft } }\n"
        )
        .0,
        Aliased::Local {
            name: "Text".into()
        }
    );
    // A function of the file's objects is a name of its scripts too.
    let source = "import QtQuick as Q\nQ.Item {\n  function Text() { }\n  property int a: Q.Text.AlignLeft\n}\n";
    assert_eq!(
        aliased_cause(source),
        (
            Aliased::Local {
                name: "Text".into()
            },
            source.find("Q.Text").unwrap()
        )
    );
    // Without `Q.` the two lines would be one.
    let source = "import QtQuick as Q\nQ.Item { property int a: Q.\n  Text.AlignLeft }\n";
    assert_eq!(
        aliased_cause(source),
        (
            Aliased::Read {
                qualifier: "Q".into()
            },
            source.find("Q.\n").unwrap()
        )
    );
    assert_eq!(
        aliased_cause("import QtQuick as Q\nimport \"parts\" as Q\nQ.Item { }\n").0,
        Aliased::Shared {
            qualifier: "Q".into(),
            uri: "parts".into()
        }
    );
    assert_eq!(
        aliased_cause("import QtQuick as Q\nQ.Item { component Text: Q.Item { } Q.Text { } }\n").0,
        Aliased::Shadowed {
            name: "Text".into(),
            qualifier: "Q".into()
        }
    );
}

/// The project's module after Qt's has `Rectangle` too: without `Q.` the
/// name would be the project's.
#[test]
fn a_name_an_import_after_it_has_keeps_the_file() {
    struct Parts;
    impl Locals for Parts {
        fn root(&self, _: &str) -> Option<Root> {
            None
        }
        fn module(&self, uri: &str) -> Option<ProjectModule> {
            (uri == "Parts").then_some(ProjectModule::Files)
        }
        fn imported(&self, from: Imported<'_>, name: &str) -> Option<Root> {
            (from == Imported::Module("Parts") && name == "Rectangle").then(|| root_of("Item", &[]))
        }
    }
    let source = "import QtQuick as Q\nimport Parts\nQ.Item { Q.Rectangle { } }\n";
    match lower(source, &Parts) {
        Outcome::Kept(Kept {
            cause: Cause::Aliased(Aliased::Shadowed { name, .. }),
            at,
        }) => {
            assert_eq!(name, "Rectangle");
            assert_eq!(at, source.find("Q.Rectangle").unwrap());
        }
        other => panic!("{other:?}"),
    }
}

/// A file of the project whose root is `Q.Rectangle` is a `Rectangle` to
/// the files that use it.
#[test]
fn a_root_under_a_name_is_the_type_without_it() {
    let root = root("import QtQuick as Q\nQ.Rectangle { }\n").expect("a root");
    assert_eq!(root.type_name, "Rectangle");
    assert_eq!(root.imports, ["QtQuick"]);
}

/// A file in Ljós's API that imports Qt's module under a name too names
/// bare what Ljós's API gives it, and each `Q.Name` is kept for what Ljós's
/// API lacks of it, by name (docs/DIALECT.md §6).
#[test]
fn a_file_in_ljos_api_is_kept_for_the_qt_type_it_names_under_a_name() {
    let source =
        "import Ljos.Ui\nimport QtQuick as Q\nItem {\n  Rectangle { }\n  Q.ShaderEffect { }\n}\n";
    assert_eq!(
        aliased_cause(source),
        (
            Aliased::Missing {
                qualifier: "Q".into(),
                name: "ShaderEffect".into()
            },
            source.find("Q.ShaderEffect").unwrap()
        )
    );
    assert_eq!(
        Cause::Aliased(aliased_cause(source).0).to_string(),
        "it names `Q.ShaderEffect`, which is not lowered yet: Ljós's API has no ShaderEffect yet"
    );
    assert_eq!(
        aliased_cause("import Ljos.Ui\nimport QtQuick as Q\nItem { Q.Rectangle { } }\n").0,
        Aliased::OwnType {
            qualifier: "Q".into(),
            name: "Rectangle".into(),
            ljos: "Ljos.Ui".into()
        }
    );
    assert_eq!(
        aliased_cause("import Ljos.Ui\nimport QtQuick as Q\nItem { Q.Timer { } }\n").0,
        Aliased::NotImported {
            qualifier: "Q".into(),
            name: "Timer".into(),
            ljos: "Ljos.Core".into()
        }
    );
}

/// Where each `Q.Name` is Qt's type in Ljós's API, its `.ljos` file names
/// it bare and does not import Qt's module.
#[test]
fn a_file_in_ljos_api_drops_the_qt_import_whose_types_ljos_api_has() {
    let source = "import Ljos.Ui\nimport QtQuick as Q\n\nItem {\n  transformOrigin: Q.Item.TopLeft\n  Rectangle { }\n}\n";
    assert_eq!(
        crate::without_qt_names(source).map(|done| done.map_err(|kept| kept.cause)),
        Some(Ok((
            "import Ljos.Ui\n\nItem {\n  transformOrigin: Item.TopLeft\n  Rectangle { }\n}\n"
                .to_owned(),
            2
        )))
    );
    // Without Ljós's API it is Qt's file, which the pass lowers whole.
    assert_eq!(
        crate::without_qt_names("import QtQuick as Q\nQ.Item { }\n").map(|d| d.is_ok()),
        None
    );
}
