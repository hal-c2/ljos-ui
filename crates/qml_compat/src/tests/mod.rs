use super::*;

mod aliased;
mod built;
mod controls;
mod core;
mod dialogs;
mod effects;
mod gestures;
mod groups;
mod layout;
mod loader;
mod local_storage;
mod lottie;
mod media;
mod models;
mod natives;
mod network;
mod particles;
mod pdf;
mod platform;
mod positioning;
mod scene3d;
mod sensors;
mod shapes;
mod states;
mod text;
mod timeline;
mod tools;
mod types;
mod ui;
mod window;

fn root_of(type_name: &str, bindings: &[&str]) -> Root {
    Root {
        type_name: type_name.to_string(),
        bindings: bindings.iter().map(ToString::to_string).collect(),
        // A file of the project imports the module its root's type is of.
        imports: vec!["QtQuick".to_owned()],
        ..Root::default()
    }
}

fn lowered(source: &str) -> String {
    match lower(source, &no_locals) {
        Outcome::Lowered(lowered) => lowered.text,
        other => panic!("not lowered: {other:?}"),
    }
}

fn kept_for(source: &str) -> String {
    match lower(source, &no_locals) {
        Outcome::Kept(kept) => kept.to_string(),
        other => panic!("lowered: {other:?}"),
    }
}

/// Every rename in the table says what `Ljos.Ui` has: the new name is
/// there (or in `Ljos.Core`, as `QtObject`'s `Object` is) and the old one is
/// not, so the table and the runtime cannot drift.
#[test]
fn the_renames_are_what_ljos_ui_has() {
    let ui = qt_types::module(MODULE).expect("Ljos.Ui is described");
    let core = qt_types::module("Ljos.Core").expect("Ljos.Core is described");
    for (old, new) in type_renames() {
        assert!(
            ui.type_named(new)
                .or_else(|| core.type_named(new))
                .is_some(),
            "{new}"
        );
        // An old name is gone, unless another type now has it: Qt's
        // `DragHandler` is `Drag`, and Qt's `Drag` `DragSource`.
        assert!(
            ui.type_named(old).is_none() || type_renames().any(|(_, n)| n == old),
            "{old}"
        );
    }
    // Each type Ljos.Ui has of a Qt type that renames members, by the name
    // it has there; every entry of the table is some such type's.
    let quick = qt_types::module("QtQuick").expect("QtQuick is described");
    let names = member_renames().map(|(name, _)| (name, name));
    let mut seen = Vec::new();
    for (qt, name) in type_renames().copied().chain(names) {
        let (Some(qt), Some(ty)) = (quick.type_named(qt), ui.type_named(name)) else {
            continue;
        };
        let Some(renames) = renames_of(qt) else {
            continue;
        };
        // The entry that renames for it: its own, or its nearest ancestor's.
        let mut at = Some(qt);
        while let Some(ty) = at {
            if member_renames().any(|(name, _)| name == ty.name) {
                seen.push(ty.name);
                break;
            }
            at = ty.prototype();
        }
        for (old, new) in renames {
            assert!(ty.property(new).is_some(), "{}.{new}", ty.name);
            assert!(ty.property(old).is_none(), "{}.{old}", ty.name);
            assert!(
                ty.signal(&format!("{new}Changed")).is_some(),
                "{new}Changed"
            );
        }
    }
    for (name, _) in member_renames() {
        assert!(seen.contains(&name), "no type of Ljos.Ui is a {name}");
    }
}

#[test]
fn a_file_without_qt_imports_is_unchanged() {
    assert_eq!(lower("Item { }\n", &no_locals), Outcome::Unchanged);
}

/// A Qt module imported twice is one Ljós module's line, the last import's,
/// and the other import is emptied: the lowered file imports nothing of Qt.
#[test]
fn a_module_imported_twice_is_lowered_once() {
    assert_eq!(
        lowered("import QtQuick\nimport QtQuick\nItem { }\n"),
        "\npragma Scripts: JavaScript; import Ljos.Ui\nItem { }\n"
    );
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Layouts\nimport QtQuick.Layouts\n\
             Item { RowLayout { } }\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\n\nimport Ljos.Layout\n\
         Item { Row { spacing: 5; } }\n"
    );
}

/// The corpus is a submodule, not this repository's (CLEAN_ROOM.md): the
/// file is read where it is checked out, and the test says so where it is not.
fn corpus_file(path: &str) -> Option<String> {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/qtdoc")
        .join(path);
    let text = std::fs::read_to_string(&at).ok();
    if text.is_none() {
        eprintln!(
            "SKIPPED: no corpus at {} (`git submodule update --init corpus/qtdoc`)",
            at.display()
        );
    }
    text
}

/// The corpus button sizes its text in points through an alias that a script
/// reads and writes `.pointSize` of, which `Screen.points` cannot stand for;
/// the file is kept, and says where.
#[test]
fn the_corpus_button_is_kept_for_the_alias_of_its_point_size() {
    let Some(source) = corpus_file("examples/demos/hangman/qml/SimpleButton.qml") else {
        return;
    };
    assert_eq!(
        kept_for(&source),
        "`.pointSize` of a font is read or written, and Ljós's font has only a `size` in pixels"
    );
}

#[test]
fn var_is_unknown() {
    let text =
        lowered("import QtQuick\nItem {\n    property var model\n    property variant old: 1\n}\n");
    assert!(text.contains("property unknown model"));
    assert!(text.contains("property unknown old: 1"));
}

/// Qt's touch areas and what a state changes besides properties are
/// `Ljos.Ui`'s as they are (docs/DIALECT.md §4.9, §4.14), so a file that
/// has them loses only its import of `QtQuick`.
#[test]
fn the_touch_areas_and_what_a_state_changes_lower_as_they_are() {
    for ty in [
        "PinchArea",
        "MultiPointTouchArea",
        "TouchPoint",
        "StateGroup",
        "AnchorChanges",
        "ParentChange",
        "StateChangeScript",
        "AnchorAnimation",
        "ParentAnimation",
    ] {
        let text = lowered(&format!("import QtQuick\nItem {{ {ty} {{ }} }}\n"));
        assert!(text.contains("import Ljos.Ui\n"), "{ty}: {text}");
        assert!(
            text.ends_with(&format!("\nItem {{ {ty} {{ }} }}\n")),
            "{ty}: {text}"
        );
    }
}

/// A value source Ljos.Ui does not have keeps the file, though what it is
/// on is a member Ljós renames.
#[test]
fn a_type_outside_the_slice_keeps_the_file_whatever_it_is_on() {
    assert!(
        kept_for("import QtQuick\nRectangle {\n    OpacityAnimator on color { }\n}\n")
            .contains("`OpacityAnimator` is not in Ljos.Ui yet")
    );
}

#[test]
fn what_the_pass_cannot_type_keeps_the_file() {
    assert!(kept_for("import QtQuick\nItem { width: parent.color.r }\n").contains("`.color`"));
    assert!(
        kept_for("import QtQuick\nItem { OpacityAnimator { } }\n")
            .contains("`OpacityAnimator` is not in Ljos.Ui")
    );
    assert!(
        kept_for("import QtQuick\nItem { MyThing { color: \"red\" } }\n")
            .contains("whose type is not known")
    );
    assert!(
        kept_for("import QtQuick\nimport QtQuick.Controls\nItem { }\n")
            .contains("QtQuick.Controls")
    );
    assert!(kept_for("import QtQuick as Q\nQ.Item { Item { } }\n").contains("without `Q.`"));
    assert!(
        kept_for("import QtQuick\nRectangle { function f() { let color = 1; return color } }\n")
            .contains("a local is called `color`")
    );
}

fn alone(source: &str) -> Alone {
    let locals = |name: &str| (name == "Button").then(|| root_of("Rectangle", &["color"]));
    Alone {
        outcome: lower(source, &locals),
        references: references(source),
        uses: Vec::new(),
        described: false,
        ljos: false,
    }
}

/// What the pass makes of `source` in a program that starts with the
/// controls style `style`.
fn in_style(source: &str, style: &str) -> Outcome {
    lower(
        source,
        &Styled {
            locals: &no_locals,
            style,
            natives: None,
        },
    )
}

// What a kept file's cause is, as a value: a caller can tell one reason
// from another without reading its text.

fn cause_of(source: &str) -> Cause {
    match lower(source, &no_locals) {
        Outcome::Kept(kept) => kept.cause,
        other => panic!("lowered: {other:?}"),
    }
}

#[test]
fn a_file_is_kept_for_its_imports() {
    assert_eq!(cause_of("import QtQuick\nItem {\n"), Cause::Unparsed);
    assert_eq!(
        cause_of("import QtQuick as Q\nQ.Item { Item { } }\n"),
        Cause::Aliased(Aliased::Bare {
            name: "Item".into(),
            qualifier: "Q".into()
        })
    );
    assert_eq!(
        cause_of("import QtQuick\nimport QtQuick.Controls.Universal\nButton { }\n"),
        Cause::ModuleNotLowered {
            uri: "QtQuick.Controls.Universal".into()
        }
    );
    assert_eq!(
        cause_of("import QtQuick\nimport QtQuick.Controls\nItem { }\n"),
        Cause::ControlsStyle { style: None }
    );
}

/// A module whose name is not Qt's is the program's own: a file that
/// imports one with nothing describing it is kept saying so, never as
/// though it waited on Ljós. Qt's modules are told by their names, so the
/// answer is the same without Qt's type table.
#[test]
fn a_module_that_is_not_qts_is_the_programs_own() {
    for uri in ["Example 1.0", "io.qt.filenameprovider", "Qtopia"] {
        let name = uri.split(' ').next().unwrap();
        assert_eq!(
            cause_of(&format!("import QtQuick\nimport {uri}\nItem {{ }}\n")),
            Cause::ProgramModule { uri: name.into() },
            "{uri}"
        );
    }
    for uri in [
        "QtCharts",
        "Qt.labs.platform",
        "Qt5Compat.GraphicalEffects",
        "QtQuick.Controls.Material",
        "Ljos.Nowhere",
    ] {
        assert!(crate::modules::is_toolkit_s(uri), "{uri}");
    }
    for uri in ["Example", "io.qt.filenameprovider", "Qtopia", "QtyKit"] {
        assert!(!crate::modules::is_toolkit_s(uri), "{uri}");
    }
}

/// A module of Qt's whose API Ljós's has nothing of yet keeps the file,
/// saying what is missing, so a program knows what it waits for.
#[test]
fn a_module_ljos_has_no_api_for_says_what_is_missing() {
    assert_eq!(
        kept_for("import QtQuick\nimport QtLocation\nItem { }\n"),
        "it imports `QtLocation`, which is not lowered yet: Ljós's API has no module for maps yet"
    );
}

/// A file already in Ljós's API that also imports such a module has
/// nothing to lower: it is renamed `.ljos` with the import as it is, which
/// the checker lets a `.ljos` file have (#1006).
#[test]
fn a_file_in_ljos_api_beside_a_module_ljos_has_no_api_for_is_unchanged() {
    for source in [
        "import Ljos.Ui\nimport QtLocation\nItem { Map { } }\n",
        "import Ljos.Ui\nimport QtLocation as L\nItem { L.Map { } }\n",
    ] {
        assert_eq!(lower(source, &no_locals), Outcome::Unchanged, "{source}");
    }
    // Alone, the module still says what is missing.
    assert_eq!(
        kept_for("import QtLocation\nMap { }\n"),
        "it imports `QtLocation`, which is not lowered yet: Ljós's API has no module for maps yet"
    );
}

#[test]
fn a_file_is_kept_for_a_type_its_module_lacks() {
    assert_eq!(
        cause_of("import QtQuick\nItem { OpacityAnimator { } }\n"),
        Cause::NotInModule {
            name: "OpacityAnimator".into(),
            module: MODULE
        }
    );
}

#[test]
fn a_file_is_kept_for_what_its_scripts_read() {
    assert_eq!(
        cause_of("import QtQuick\nItem { function f(q) { q.createQmlObject(\"\", this) } }\n"),
        Cause::ComponentText
    );
    assert_eq!(
        cause_of("import QtQuick\nRectangle { function f() { let color = 1; return color } }\n"),
        Cause::LocalCalledRenamed {
            name: "color".into()
        }
    );
    assert_eq!(
        cause_of("import QtQuick\nItem { width: parent.color.r }\n"),
        Cause::ReadOffUnknown {
            name: "color".into()
        }
    );
}

#[test]
fn a_file_is_kept_for_its_fonts_loaders_rows_and_layouts() {
    assert_eq!(
        cause_of("import QtQuick\nText { font.pointSize: 12; font.pixelSize: 9 }\n"),
        Cause::Font(Font::PointAndPixelSize)
    );
    assert_eq!(
        cause_of("import QtQuick\nLoader { source: \"Pa\" + \"ge.qml\" }\n"),
        Cause::Loader(Loader::SourceMade)
    );
    assert_eq!(
        cause_of(
            "import QtQuick\nItem {\n  ListModel { id: zones; ListElement { city: \"a\" } }\n  \
             Repeater { model: zones; Text { text: { var model = 1; return model.city } } }\n}\n"
        ),
        Cause::Row(Row::LocalModel)
    );
    assert_eq!(
        cause_of("import QtQuick\nColumn { Rectangle { Layout.fillWidth: true } }\n"),
        Cause::Layout(Layout::Ignored {
            name: "Layout.fillWidth".into(),
            root: None,
            qt: "Column"
        })
    );
}

#[test]
fn a_file_of_a_kept_group_says_which_file_keeps_it() {
    let files = std::collections::BTreeMap::from([
        (
            "app/Button".to_string(),
            alone("import QtQuick\nRectangle { color: \"red\" }\n"),
        ),
        (
            "app/Main".to_string(),
            alone(
                "import QtQuick\nItem {\n    function f(q) { q.createQmlObject(\"\", this) }\n    Button { }\n}\n",
            ),
        ),
    ]);
    let outcomes = group(&files);
    let Outcome::Kept(kept) = &outcomes["app/Button"] else {
        panic!("{:?}", outcomes["app/Button"]);
    };
    assert_eq!(
        kept.cause,
        Cause::Group {
            with: "Main.qml".into(),
            cause: Box::new(Cause::ComponentText)
        }
    );
}

/// A file kept for a type Ljós lacks keeps only the files it binds a
/// renamed name on: the others are lowered, and it names them as `.ljos`
/// files (#1377).
#[test]
fn a_kept_file_keeps_only_the_files_it_binds_a_renamed_name_on() {
    let files = std::collections::BTreeMap::from([
        (
            "app/Badge".to_string(),
            alone("import QtQuick\nRectangle { color: \"red\" }\n"),
        ),
        (
            "app/Swatch".to_string(),
            alone("import QtQuick\nRectangle { color: \"red\" }\n"),
        ),
        (
            "app/Main".to_string(),
            alone(
                "import QtQuick\nItem {\n    OpacityAnimator { }\n    Badge { }\n    Swatch { color: \"blue\" }\n}\n",
            ),
        ),
    ]);
    let outcomes = group(&files);
    assert!(
        matches!(outcomes["app/Badge"], Outcome::Lowered(_)),
        "{:?}",
        outcomes["app/Badge"]
    );
    let Outcome::Kept(kept) = &outcomes["app/Swatch"] else {
        panic!("{:?}", outcomes["app/Swatch"]);
    };
    assert!(
        matches!(&kept.cause, Cause::BoundAsQt { by, name, .. } if by == "Main.qml" && name == "color"),
        "{:?}",
        kept.cause
    );
}

#[test]
fn a_file_is_kept_for_a_name_the_lowered_file_finds_first() {
    // Nothing the file imports, nor the project, has the name: Qt finds it
    // in the context, and the lowered file in one of Ljós's modules.
    assert_eq!(
        cause_of("import QtQuick\nItem { property var d: PointerArea }\n"),
        Cause::FoundFirst {
            name: "PointerArea".into(),
            is: None,
            module: MODULE
        }
    );
    let boxed = |name: &str| (name == "Box").then(|| root_of("Rectangle", &[]));
    match lower("import QtQuick\nItem { Box { } }\n", &boxed) {
        Outcome::Kept(kept) => assert_eq!(
            kept.cause,
            Cause::FoundFirst {
                name: "Box".into(),
                is: Some(Owner::Project),
                module: LAYOUT
            }
        ),
        other => panic!("lowered: {other:?}"),
    }
}

/// A `FontLoader` is `Ljos.Ui`'s as it is (#1295).
#[test]
fn a_font_loader_lowers_as_it_is() {
    let text = lowered(
        "import QtQuick\nText { FontLoader { id: face; source: \"Face.ttf\" }\n    font.family: face.name }\n",
    );
    assert!(
        text.starts_with("pragma Scripts: JavaScript; import Ljos.Ui\n"),
        "{text}"
    );
    assert!(
        text.contains("FontLoader { id: face; source: \"Face.ttf\" }"),
        "{text}"
    );
}
