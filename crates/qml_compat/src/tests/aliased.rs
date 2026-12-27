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
    // A value type the running script reads; one that only says what a
    // parameter is has no such name to find.
    for read in ["m as Q.color", "Q.color"] {
        let source = format!("import QtQuick as Q\nQ.Item {{ property var m: {read} }}\n");
        assert_eq!(
            aliased_cause(&source).0,
            Aliased::ValueType {
                qualifier: "Q".into(),
                name: "color".into()
            }
        );
    }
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
    let root = root(
        "import QtQuick as Q\nQ.Rectangle { }\n",
        ljos_syntax::Scripts::Qml,
    )
    .expect("a root");
    assert_eq!(root.type_name, "Rectangle");
    assert_eq!(root.imports, ["QtQuick"]);
}

/// What the `.ljos` file of `source`, a file in Ljós's API in a project
/// `locals` says of, is kept for, and where.
fn in_ljos_api_cause(source: &str, locals: &dyn Locals) -> (Aliased, usize) {
    match crate::without_qt_names(source, locals) {
        Some(Err(Kept {
            cause: Cause::Aliased(aliased),
            at,
        })) => (aliased, at),
        other => panic!("{source}: {other:?}"),
    }
}

/// `source`, a file in Ljós's API, as its `.ljos` file, and its edits.
fn in_ljos_api(source: &str, locals: &dyn Locals) -> (String, usize) {
    match crate::without_qt_names(source, locals) {
        Some(Ok(done)) => done,
        other => panic!("{source}: {other:?}"),
    }
}

/// A file in Ljós's API that imports Qt's module under a name too names
/// bare what Ljós's API gives it, and each `Q.Name` is kept for what Ljós's
/// API has no name for, saying why (docs/DIALECT.md §6).
#[test]
fn a_file_in_ljos_api_is_kept_for_the_qt_type_it_names_under_a_name() {
    let source =
        "import Ljos.Ui\nimport QtQuick as Q\nItem {\n  Rectangle { }\n  Q.WorkerScript { }\n}\n";
    assert_eq!(
        in_ljos_api_cause(source, &no_locals),
        (
            Aliased::Unnamed {
                qualifier: "Q".into(),
                name: "WorkerScript".into(),
                why: "a `Worker` takes its place, \
                      whose module answers with what its `onMessage` returns, so \
                      the script is ported by hand"
            },
            source.find("Q.WorkerScript").unwrap()
        )
    );
    assert_eq!(
        Cause::Aliased(in_ljos_api_cause(source, &no_locals).0).to_string(),
        "it names `Q.WorkerScript`, which has no name in Ljós's API: a `Worker` takes its place, \
         whose module answers with what its `onMessage` returns, so the script is ported by hand; \
         a `.qml` file of Qt's API of its own can hold it, for this file to name"
    );
    assert_eq!(
        in_ljos_api_cause(
            "import Ljos.Ui\nimport QtQuick as Q\nItem { Q.Rectangle { } }\n",
            &no_locals
        )
        .0,
        Aliased::OwnType {
            qualifier: "Q".into(),
            name: "Rectangle".into(),
            ljos: "Ljos.Ui".into()
        }
    );
    assert_eq!(
        in_ljos_api_cause(
            "import Ljos.Ui\nimport QtQuick as Q\nItem { Q.Timer { } }\n",
            &no_locals
        )
        .0,
        Aliased::NotImported {
            qualifier: "Q".into(),
            name: "Timer".into(),
            ljos: "Ljos.Core".into()
        }
    );
}

/// A type Ljós has not built is one Ljós's API lacks yet. Only Qt's table
/// has such a type.
#[test]
fn a_file_in_ljos_api_is_kept_for_the_qt_type_ljos_has_not_built() {
    if !qt_types::test_has_qt_table("a_file_in_ljos_api_is_kept_for_the_qt_type_ljos_has_not_built")
    {
        return;
    }
    let source = "import Ljos.Ui\nimport QtQml as Q\nItem { Q.LoggingCategory { name: \"a\" } }\n";
    let (aliased, at) = in_ljos_api_cause(source, &no_locals);
    assert_eq!(
        aliased,
        Aliased::Missing {
            qualifier: "Q".into(),
            name: "LoggingCategory".into()
        }
    );
    assert_eq!(at, source.find("Q.LoggingCategory").unwrap());
    assert_eq!(
        Cause::Aliased(aliased).to_string(),
        "it names `Q.LoggingCategory`, which is not lowered yet: Ljós's API has no LoggingCategory yet; \
         until it is, a `.qml` file of Qt's API of its own can hold it, for this file to name"
    );
}

/// Where each `Q.Name` is Qt's type in Ljós's API, its `.ljos` file names
/// it bare and does not import Qt's module.
#[test]
fn a_file_in_ljos_api_drops_the_qt_import_whose_types_ljos_api_has() {
    let source = "import Ljos.Ui\nimport QtQuick as Q\n\nItem {\n  transformOrigin: Q.Item.TopLeft\n  Rectangle { }\n}\n";
    assert_eq!(
        in_ljos_api(source, &no_locals),
        (
            "import Ljos.Ui\n\nItem {\n  transformOrigin: Item.TopLeft\n  Rectangle { }\n}\n"
                .to_owned(),
            2
        )
    );
    // Without Ljós's API it is Qt's file, which the pass lowers whole.
    assert_eq!(
        crate::without_qt_names("import QtQuick as Q\nQ.Item { }\n", &no_locals).map(|d| d.is_ok()),
        None
    );
}

/// The `//` lines right above an import taken out say why it is there:
/// they go with it, their lines left empty in Qt's file as the pass keeps
/// every line. Those above the first import are the file's own (a licence).
#[test]
fn the_comment_above_an_import_taken_out_goes_with_it() {
    let source = "import QtQuick\n// Q is for the animations below\nimport QtQuick as Q\n\nRectangle {\n    Behavior on x { Q.NumberAnimation { duration: 200 } }\n}\n";
    let Outcome::Lowered(lowered) = lower(source, &no_locals) else {
        panic!("not lowered: {:?}", lower(source, &no_locals));
    };
    assert_eq!(lowered.text.lines().nth(1), Some(""), "{}", lowered.text);
    assert_eq!(lowered.text.lines().count(), source.lines().count());
    assert_eq!(ljos_edit::splice(source, &lowered.changes), lowered.text);

    let source = "// A licence.\nimport QtQuick as Q\nimport QtQuick\nRectangle { Behavior on x { Q.NumberAnimation { } } }\n";
    let Outcome::Lowered(lowered) = lower(source, &no_locals) else {
        panic!("not lowered: {:?}", lower(source, &no_locals));
    };
    assert!(
        lowered.text.starts_with("// A licence.\n"),
        "{}",
        lowered.text
    );

    assert_eq!(
        in_ljos_api(
            "import Ljos.Ui\n// For Q.Item's origins\nimport QtQuick as Q\n\nItem { transformOrigin: Q.Item.TopLeft }\n",
            &no_locals
        ),
        (
            "import Ljos.Ui\n\nItem { transformOrigin: Item.TopLeft }\n".to_owned(),
            2
        )
    );
}

/// Qt's import under a name that shares its line with another import goes
/// alone: the import before it on the line stays.
#[test]
fn a_qt_import_under_a_name_goes_alone_from_a_line_it_shares() {
    assert_eq!(
        in_ljos_api(
            "import Ljos.Ui; import QtQuick as Q\nItem { transformOrigin: Q.Item.TopLeft }\n",
            &no_locals
        ),
        (
            "import Ljos.Ui;\nItem { transformOrigin: Item.TopLeft }\n".to_owned(),
            2
        )
    );
    assert_eq!(
        in_ljos_api(
            "import QtQuick as Q; import Ljos.Ui\nItem { transformOrigin: Q.Item.TopLeft }\n",
            &no_locals
        ),
        (
            "import Ljos.Ui\nItem { transformOrigin: Item.TopLeft }\n".to_owned(),
            2
        )
    );
}

/// A Qt file that imports a module of Ljós's API of its own beside Qt's
/// under a name is lowered as it is without the name: `Ljos.Blocks` need
/// not have `Rectangle`, which the lowered file's `Ljos.Ui` gives.
#[test]
fn a_qt_file_beside_a_module_of_ljos_api_is_lowered_as_without_the_name() {
    same(
        "import QtQuick as Q\nimport Ljos.Blocks\nQ.Rectangle { color: \"red\" }\n",
        "import QtQuick\nimport Ljos.Blocks\nRectangle { color: \"red\" }\n",
    );
}

/// A script's name (`import "utils.js" as Item`) is found before a type:
/// `Q.Item.TopLeft` written `Item.TopLeft` would read the script, so the
/// file is kept, in Qt's API and in Ljós's.
#[test]
fn a_name_another_import_is_under_keeps_the_file() {
    let shadowed = Aliased::Shadowed {
        name: "Item".into(),
        qualifier: "Q".into(),
    };
    let source = "import \"utils.js\" as Item\nimport QtQuick as Q\nQ.Rectangle { transformOrigin: Q.Item.TopLeft }\n";
    assert_eq!(
        aliased_cause(source),
        (shadowed.clone(), source.find("Q.Item").unwrap())
    );
    let source = "import Ljos.Ui\nimport \"utils.js\" as Item\nimport QtQuick as Q\nRectangle { transformOrigin: Q.Item.TopLeft }\n";
    assert_eq!(
        in_ljos_api_cause(source, &no_locals),
        (shadowed, source.find("Q.Item").unwrap())
    );
}

/// A project whose directory `parts` has a type `Item`, and whose
/// directory `other` has none.
struct Parts;

impl Locals for Parts {
    fn root(&self, _: &str) -> Option<Root> {
        None
    }

    fn imports_type(&self, from: Imported<'_>, name: &str) -> Option<bool> {
        match from {
            Imported::Dir("parts") => Some(name == "Item"),
            Imported::Dir("other") => Some(false),
            _ => None,
        }
    }
}

/// An import after the module of Ljós's API that has `Name` takes it where
/// it has a type of that name, as the loader takes the last: `Q.Name`
/// written `Name` would be that import's, so the file is kept. One that has
/// none, or one before the module, leaves the name the module's.
#[test]
fn a_file_in_ljos_api_is_kept_where_an_import_after_it_has_the_name() {
    let source = "import Ljos.Ui\nimport \"parts\"\nimport QtQuick as Q\nQ.Item { }\n";
    assert_eq!(
        in_ljos_api_cause(source, &Parts),
        (
            Aliased::Shadowed {
                name: "Item".into(),
                qualifier: "Q".into()
            },
            source.find("Q.Item").unwrap()
        )
    );
    // What the project's directory has is not known: it may have one.
    assert_eq!(
        in_ljos_api_cause(source, &no_locals).0,
        Aliased::Shadowed {
            name: "Item".into(),
            qualifier: "Q".into()
        }
    );
    assert_eq!(
        in_ljos_api(
            "import Ljos.Ui\nimport \"other\"\nimport QtQuick as Q\nQ.Item { }\n",
            &Parts
        ),
        ("import Ljos.Ui\nimport \"other\"\nItem { }\n".to_owned(), 2)
    );
    assert_eq!(
        in_ljos_api(
            "import \"parts\"\nimport Ljos.Ui\nimport QtQuick as Q\nQ.Item { }\n",
            &Parts
        ),
        ("import \"parts\"\nimport Ljos.Ui\nItem { }\n".to_owned(), 2)
    );
}

/// `aliased` lowers to what `plain` does with the controls' import named
/// `name` and each of `types` qualified by it, with edits of `aliased` that
/// each keep to a line.
fn named(aliased: &str, plain: &str, name: &str, types: &[&str]) {
    let Outcome::Lowered(lowered) = lower(aliased, &no_locals) else {
        panic!("not lowered: {:?}", lower(aliased, &no_locals));
    };
    let mut expected = match lower(plain, &no_locals) {
        Outcome::Lowered(lowered) => lowered.text,
        other => panic!("{plain} is not lowered: {other:?}"),
    };
    expected = expected.replace(
        "import Ljos.Controls.Basic\n",
        &format!("import Ljos.Controls.Basic as {name}\n"),
    );
    for ty in types {
        for before in [" ", "\n"] {
            expected =
                expected.replace(&format!("{before}{ty} "), &format!("{before}{name}.{ty} "));
        }
    }
    assert_eq!(lowered.text, expected, "{aliased}");
    assert_eq!(ljos_edit::splice(aliased, &lowered.changes), lowered.text);
    for change in &lowered.changes {
        assert!(!aliased[change.range.clone()].contains('\n'), "{change:?}");
    }
}

/// Qt's controls lower to one Ljós module, so the name they are imported
/// under holds what it held, and the lowered file keeps it as a person
/// writes it (#1095).
#[test]
fn the_controls_under_a_name_keep_it() {
    named(
        "import QtQuick\nimport QtQuick.Controls.Basic as C\nC.Button { text: \"a\" }\n",
        "import QtQuick\nimport QtQuick.Controls.Basic\nButton { text: \"a\" }\n",
        "C",
        &["Button"],
    );
    named(
        "import QtQuick\nimport QtQuick.Controls.Basic as Controls\nItem {\n  \
         width: 200; height: 80\n  Controls.Button { text: \"Apply\" }\n  \
         Controls.Label { text: \"b\" }\n  property Controls.Button chosen\n}\n",
        "import QtQuick\nimport QtQuick.Controls.Basic\nItem {\n  \
         width: 200; height: 80\n  Button { text: \"Apply\" }\n  \
         Label { text: \"b\" }\n  property Button chosen\n}\n",
        "Controls",
        &["Button", "Label"],
    );
    // In a program of the Basic style `QtQuick.Controls` is those controls.
    let Outcome::Lowered(lowered) = in_style(
        "import QtQuick\nimport QtQuick.Controls as Controls\nItem { Controls.Button { } }\n",
        "Basic",
    ) else {
        panic!("not lowered");
    };
    assert!(
        lowered
            .text
            .contains("import Ljos.Controls.Basic as Controls\nItem { Controls.Button { } }"),
        "{}",
        lowered.text
    );
}

/// A name that holds more than the controls is taken away as any other
/// is: what it held is in more than one Ljós module.
#[test]
fn a_name_of_the_controls_and_more_is_taken_away() {
    same(
        "import QtQuick as Q\nimport QtQuick.Controls.Basic as Q\nQ.Item { Q.Button { } }\n",
        "import QtQuick\nimport QtQuick.Controls.Basic\nItem { Button { } }\n",
    );
}

/// A name of the controls goes where a bare import of the controls is
/// beside it: `C.Button` and `Button` are then one type, and the name
/// says nothing the bare import does not.
#[test]
fn a_name_of_the_controls_beside_them_bare_is_taken_away() {
    same(
        "import QtQuick\nimport QtQuick.Controls.Basic as C\nimport QtQuick.Controls.Basic\nItem { C.Button { } Button { } }\n",
        "import QtQuick\nimport QtQuick.Controls.Basic\nimport QtQuick.Controls.Basic\nItem { Button { } Button { } }\n",
    );
}

/// A name of the controls goes where the lowering writes a use of them
/// itself: the `Hover` a filling `MouseArea` gives copies its `enabled`,
/// and the copy has no `C.` to keep.
#[test]
fn a_name_of_the_controls_goes_where_the_lowering_copies_a_use() {
    same(
        "import QtQuick\nimport QtQuick.Controls.Basic as C\nItem {\n    id: root\n    property var obj\n    MouseArea {\n        anchors.fill: parent\n        enabled: root.obj instanceof C.Button\n        cursorShape: Qt.PointingHandCursor\n        onClicked: {}\n    }\n}\n",
        "import QtQuick\nimport QtQuick.Controls.Basic\nItem {\n    id: root\n    property var obj\n    MouseArea {\n        anchors.fill: parent\n        enabled: root.obj instanceof Button\n        cursorShape: Qt.PointingHandCursor\n        onClicked: {}\n    }\n}\n",
    );
}

/// A line comment above an import is only that where it is not inside a
/// block comment: a block that ends above the import stays whole.
#[test]
fn a_block_comment_above_an_import_taken_out_stays() {
    assert_eq!(
        in_ljos_api(
            "import Ljos.Ui\n/*\n// keep this block */\nimport QtQuick as Q\nItem { transformOrigin: Q.Item.TopLeft }\n",
            &no_locals
        ),
        (
            "import Ljos.Ui\n/*\n// keep this block */\nItem { transformOrigin: Item.TopLeft }\n"
                .to_owned(),
            2
        )
    );
    let source = "import QtQuick\n/*\n// a block */\nimport QtQuick as Q\nRectangle { Behavior on x { Q.NumberAnimation { } } }\n";
    let Outcome::Lowered(lowered) = lower(source, &no_locals) else {
        panic!("not lowered: {:?}", lower(source, &no_locals));
    };
    assert!(
        lowered.text.contains("/*\n// a block */\n"),
        "{}",
        lowered.text
    );
}

/// The name may stand on lines below the import's; those lines stay.
#[test]
fn a_name_on_the_next_line_goes_and_its_line_stays() {
    for (aliased, plain) in [
        (
            "import QtQuick\n  as Q\nQ.Item { Q.Text { } }\n",
            "import QtQuick\n\nItem { Text { } }\n",
        ),
        (
            "import QtQuick as\n  Q\nQ.Item { Q.Text { } }\n",
            "import QtQuick\n  \nItem { Text { } }\n",
        ),
        (
            "import QtQuick as // as in Qt\n  /* a */ Q\nQ.Item { Q.Text { } }\n",
            "import QtQuick // as in Qt\n  /* a */ \nItem { Text { } }\n",
        ),
    ] {
        same(aliased, plain);
    }
    // The version's line is part of the import, which is written anew whole.
    assert_eq!(
        lowered("import QtQuick\n  2.15\n  as\n  Q\nQ.Item { Q.Text { } }\n"),
        lowered("import QtQuick\n  2.15\n\n  \nItem { Text { } }\n"),
    );
}
