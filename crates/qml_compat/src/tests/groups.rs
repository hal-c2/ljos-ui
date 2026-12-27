//! Tests of groups: files of a project that name one another.

use ljos_syntax::Scripts;

use super::*;

/// A file kept for making objects from text: what it uses, no one can see
/// it binds, so it keeps all of it.
const KEPT_FOR_TEXT_PANEL: &str =
    "import QtQuick\nItem { function f(q) { q.createQmlObject(\"\", this) } Panel { } }\n";

#[test]
fn a_file_of_the_project_is_the_type_its_root_is() {
    let locals = |name: &str| (name == "Swatch").then(|| root_of("Rectangle", &[]));
    let Outcome::Lowered(lowered) = lower(
        "import QtQuick\nItem { Swatch { id: s; color: \"red\" } Text { color: s.color } }\n",
        &locals,
    ) else {
        panic!("not lowered");
    };
    assert!(
        lowered
            .text
            .contains("Swatch { id: s; fill: \"red\" } Text { color: s.fill }"),
        "{}",
        lowered.text
    );
}

/// `property color color` on an `Item` is the file's own `color`, not a
/// `Rectangle`'s that Ljós calls `fill`: an object of its type, or of a
/// file built on it, sets it as it is written.
#[test]
fn a_member_a_file_declares_is_its_types_own() {
    let locals = |name: &str| match name {
        "Arrow" => Some(Root {
            declares: vec!["color".to_owned()],
            ..root_of("Item", &[])
        }),
        "Chevron" => Some(root_of("Arrow", &[])),
        "Blank" => Some(root_of("Item", &[])),
        _ => None,
    };
    for body in [
        "Arrow { color: \"red\" }",
        "Chevron { color: \"red\"; onColorChanged: {} }",
    ] {
        let source = format!("import QtQuick\nItem {{ {body} }}\n");
        let Outcome::Lowered(lowered) = lower(&source, &locals) else {
            panic!("not lowered: {body}");
        };
        assert!(lowered.text.contains(body), "{}", lowered.text);
    }
    let Outcome::Kept(kept) = lower(
        "import QtQuick\nItem { Blank { color: \"red\" } }\n",
        &locals,
    ) else {
        panic!("lowered");
    };
    assert!(
        kept.to_string()
            .contains("`color` is set on the object, whose type is not known"),
        "{kept}"
    );
}

#[test]
fn a_file_names_the_files_of_the_project_it_may_use() {
    let refs = references(
        "import QtQuick\nimport \"parts\"\nimport \"lib.js\" as Lib\nItem {\n    property Swatch s\n    \
         Button { }\n    Loader { source: \"panels/Side.qml\" }\n    \
         function f() { return Qt.createComponent(\"Pop.qml\") }\n}\n",
    );
    assert_eq!(refs.dirs, ["parts"]);
    assert_eq!(refs.files, ["Pop.qml", "panels/Side.qml"]);
    for ty in ["Item", "Swatch", "Button", "Loader", "Qt"] {
        assert!(refs.types.iter().any(|t| t == ty), "{ty}: {:?}", refs.types);
    }
}

/// `P.Card` of `import "Parts" as P` is `Parts/Card.qml`, not the
/// `Card.qml` beside the file.
#[test]
fn a_type_of_a_directory_imported_as_a_namespace_is_that_directorys() {
    let files = std::collections::BTreeMap::from([
        (
            "app/Main".to_string(),
            // Kept: it makes objects from text, whose uses no one sees.
            alone(KEPT_FOR_TEXT_PANEL),
        ),
        (
            "app/Panel".to_string(),
            alone("import QtQuick\nimport \"Parts\" as P\nItem { P.Card { } }\n"),
        ),
        (
            "app/Card".to_string(),
            alone("import QtQuick\nRectangle { color: \"red\" }\n"),
        ),
        (
            "app/Parts/Card".to_string(),
            alone("import QtQuick\nRectangle { color: \"blue\" }\n"),
        ),
    ]);
    let outcomes = group(&files);
    assert!(
        matches!(outcomes["app/Card"], Outcome::Lowered(_)),
        "{:?}",
        outcomes["app/Card"]
    );
    assert!(
        matches!(outcomes["app/Parts/Card"], Outcome::Kept(_)),
        "{:?}",
        outcomes["app/Parts/Card"]
    );
}

/// A kept file that sets `color` on a lowered `Button` would find a `fill`.
#[test]
fn a_kept_file_keeps_the_files_it_binds_a_renamed_name_on() {
    let button = "import QtQuick\nRectangle { color: \"red\" }\n";
    let files = std::collections::BTreeMap::from([
        ("app/Button".to_string(), alone(button)),
        (
            "app/Main".to_string(),
            // Kept: `WorkerScript` has no name in Ljós's API.
            alone("import QtQuick\nItem { WorkerScript { } Button { color: \"blue\" } }\n"),
        ),
        ("other/Lone".to_string(), alone(button)),
        // Uses the kept file, which keeps nothing it does not use.
        (
            "app/Window".to_string(),
            alone("import QtQuick\nItem { Main { } }\n"),
        ),
    ]);
    let outcomes = group(&files);
    let Outcome::Kept(kept) = &outcomes["app/Button"] else {
        panic!("{:?}", outcomes["app/Button"]);
    };
    assert!(
        kept.to_string()
            .contains("`Main.qml` is left as it is and binds `color` on it"),
        "{}",
        kept
    );
    assert!(matches!(outcomes["app/Main"], Outcome::Kept(_)));
    assert!(matches!(outcomes["other/Lone"], Outcome::Lowered(_)));
    assert!(
        matches!(outcomes["app/Window"], Outcome::Lowered(_)),
        "{:?}",
        outcomes["app/Window"]
    );
}

/// What a file kept for text it makes objects from uses, it keeps however
/// far: a file such a one uses keeps the files it uses in turn.
#[test]
fn a_kept_file_keeps_what_the_files_it_uses_use() {
    let files = std::collections::BTreeMap::from([
        ("app/Main".to_string(), alone(KEPT_FOR_TEXT_PANEL)),
        (
            "app/Panel".to_string(),
            alone("import QtQuick\nItem { Swatch { } }\n"),
        ),
        (
            "app/Swatch".to_string(),
            alone("import QtQuick\nRectangle { color: \"red\" }\n"),
        ),
    ]);
    let outcomes = group(&files);
    let Outcome::Kept(kept) = &outcomes["app/Swatch"] else {
        panic!("{:?}", outcomes["app/Swatch"]);
    };
    assert!(
        kept.to_string()
            .starts_with("it is used by `Main.qml`, which is kept"),
        "{kept}"
    );
}

/// A file left as it is, with no import the pass lowers, goes on in Qt's
/// names: what a kept file uses through it, it keeps.
#[test]
fn a_kept_file_keeps_what_it_uses_through_a_file_left_as_it_is() {
    let files = std::collections::BTreeMap::from([
        (
            "app/Main".to_string(),
            alone(
                "import QtQuick\nItem { function f(q) { q.createQmlObject(\"\", this) } Bridge { } }\n",
            ),
        ),
        ("app/Bridge".to_string(), alone("Swatch { width: 4 }\n")),
        (
            "app/Swatch".to_string(),
            alone("import QtQuick\nRectangle { color: \"red\" }\n"),
        ),
    ]);
    assert!(matches!(files["app/Bridge"].outcome, Outcome::Unchanged));
    let outcomes = group(&files);
    assert!(matches!(outcomes["app/Bridge"], Outcome::Unchanged));
    let Outcome::Kept(kept) = &outcomes["app/Swatch"] else {
        panic!("{:?}", outcomes["app/Swatch"]);
    };
    assert!(
        kept.to_string()
            .starts_with("it is used by `Main.qml`, which is kept"),
        "{kept}"
    );
}

/// A file lowered against a kept one binds Qt's names on it: lowering that
/// one later would rename them under it. What it binds that Ljós calls as
/// Qt does, and what the file declares, rename nothing.
#[test]
fn a_file_in_ljoss_api_keeps_the_file_it_binds_qts_names_on() {
    let dial = "import QtQuick\nRectangle { property real angle: 0 }\n";
    for (main, held) in [
        (
            "Dial { color: \"red\" }",
            Some("binds `color` on it, which Ljós's `Rectangle` calls `fill`"),
        ),
        (
            "Dial { onColorChanged: {} }",
            Some("binds `onColorChanged` on it, which Ljós's `Rectangle` calls `onFillChanged`"),
        ),
        ("Dial { width: 4; angle: 1 }", None),
        (
            "Dial { Behavior on color { ColorAnimation { } } }",
            Some("binds `color` on it, which Ljós's `Rectangle` calls `fill`"),
        ),
        (
            "Dial { id: dial } PropertyChanges { target: dial; color: \"red\" }",
            Some("binds `color` on it, which Ljós's `Rectangle` calls `fill`"),
        ),
        (
            "Dial { id: dial } PropertyChanges { dial.color: \"red\" }",
            Some("binds `color` on it, which Ljós's `Rectangle` calls `fill`"),
        ),
        (
            "Dial { id: dial } Binding { target: dial; property: \"color\"; value: \"red\" }",
            Some("binds `color` on it, which Ljós's `Rectangle` calls `fill`"),
        ),
        (
            "Dial { id: dial } Binding { target: (dial); property: \"color\"; value: \"red\" }",
            Some("binds `color` on it, which Ljós's `Rectangle` calls `fill`"),
        ),
        (
            "Dial { id: dial } Binding { dial.color: \"red\" }",
            Some("binds `color` on it, which Ljós's `Rectangle` calls `fill`"),
        ),
        (
            "Dial { id: dial } PropertyChanges { dial { color: \"red\" } }",
            Some("binds `color` on it, which Ljós's `Rectangle` calls `fill`"),
        ),
        (
            "Dial { id: dial } Connections { target: dial; function onColorChanged() {} }",
            Some("binds `onColorChanged` on it, which Ljós's `Rectangle` calls `onFillChanged`"),
        ),
        (
            "Dial { Connections { function onColorChanged() {} } }",
            Some("binds `onColorChanged` on it, which Ljós's `Rectangle` calls `onFillChanged`"),
        ),
        // An object a binding holds is the object's child too.
        (
            "Dial { data: [Connections { function onColorChanged() {} }] }",
            Some("binds `onColorChanged` on it, which Ljós's `Rectangle` calls `onFillChanged`"),
        ),
        (
            "Dial { property QtObject c: Connections { function onColorChanged() {} } }",
            Some("binds `onColorChanged` on it, which Ljós's `Rectangle` calls `onFillChanged`"),
        ),
        // An inline component's ids are its own.
        (
            "Dial { id: dial } component Other: Item { Item { id: dial } } \
             Binding { target: dial; property: \"color\"; value: \"red\" }",
            Some("binds `color` on it, which Ljós's `Rectangle` calls `fill`"),
        ),
        (
            "Dial { id: dial } PropertyChanges { target: dial; angle: 2; explicit: true }",
            None,
        ),
        // An inline component has its base's properties: what it does not
        // declare is bound on the dial.
        (
            "component LocalDial: Dial {} LocalDial { color: \"red\" }",
            Some("binds `color` on it, which Ljós's `Rectangle` calls `fill`"),
        ),
        (
            "component LocalDial: Dial {} component Big: LocalDial {} Big { onColorChanged: {} }",
            Some("binds `onColorChanged` on it, which Ljós's `Rectangle` calls `onFillChanged`"),
        ),
        (
            "component LocalDial: Dial { property color color } LocalDial { color: \"red\" }",
            None,
        ),
    ] {
        let main = format!("import Ljos.Ui\nRectangle {{ {main} }}\n");
        let files = std::collections::BTreeMap::from([
            ("app/Main".to_string(), alone(&main)),
            ("app/Dial".to_string(), alone(dial)),
        ]);
        assert!(matches!(files["app/Main"].outcome, Outcome::Unchanged));
        let outcomes = group(&files);
        match (held, &outcomes["app/Dial"]) {
            (Some(why), Outcome::Kept(kept)) => assert_eq!(
                kept.to_string(),
                format!(
                    "`Main.qml` is left as it is and {why}: rename it there as this file is lowered"
                )
            ),
            (None, Outcome::Lowered(_)) => {}
            (_, outcome) => panic!("{main}: {outcome:?}"),
        }
    }
    // Built on the dial, lowered with it, a file renames what the dial
    // does, and kept, it keeps the dial.
    let files = std::collections::BTreeMap::from([
        ("app/Dial".to_string(), alone(dial)),
        ("app/Big".to_string(), alone("import QtQuick\nDial { }\n")),
        (
            "app/Uses".to_string(),
            alone("import Ljos.Ui\nItem { Big { color: \"red\" } }\n"),
        ),
    ]);
    let outcomes = group(&files);
    let Outcome::Kept(kept) = &outcomes["app/Big"] else {
        panic!("{:?}", outcomes["app/Big"]);
    };
    assert!(
        kept.to_string()
            .starts_with("`Uses.qml` is left as it is and binds `color`"),
        "{kept}"
    );
    assert!(matches!(outcomes["app/Dial"], Outcome::Kept(_)));
}

/// A file that imports no Qt module is left as it is too, and binds Qt's
/// names on what it uses as one in Ljós's API does.
#[test]
fn a_file_left_as_it_is_without_imports_keeps_the_file_it_binds_qts_names_on() {
    let files = std::collections::BTreeMap::from([
        (
            "app/Swatch".to_string(),
            alone("import QtQuick\nRectangle { }\n"),
        ),
        (
            "app/Bridge".to_string(),
            alone("Swatch { color: \"red\" }\n"),
        ),
    ]);
    assert!(matches!(files["app/Bridge"].outcome, Outcome::Unchanged));
    let outcomes = group(&files);
    let Outcome::Kept(kept) = &outcomes["app/Swatch"] else {
        panic!("{:?}", outcomes["app/Swatch"]);
    };
    assert_eq!(
        kept.to_string(),
        "`Bridge.qml` is left as it is and binds `color` on it, which Ljós's `Rectangle` \
         calls `fill`: rename it there as this file is lowered"
    );
}

/// An inline component of another file, named qualified by it
/// (`Kit.Dial`), is that file's: what is bound on it keeps the file, read
/// through the components it is built on to the type they end on.
#[test]
fn a_file_binding_on_an_inline_component_of_another_keeps_it() {
    let gauge = "import QtQuick\nRectangle { }\n";
    for (kit, main, held) in [
        (
            "Item { component Dial: Rectangle {} }",
            "Kit.Dial { color: \"red\" }",
            Some("`color`"),
        ),
        (
            "Item { component Dial: Rectangle {} }",
            "Kit.Dial { width: 4 }",
            None,
        ),
        (
            "Item { component Base: Rectangle {} component Dial: Base {} }",
            "Kit.Dial { onColorChanged: {} }",
            Some("`onColorChanged`"),
        ),
        (
            "Item { component Dial: Gauge {} }",
            "Kit.Dial { color: \"red\" }",
            Some("`color`"),
        ),
        (
            "Item { component Dial: Rectangle {} }",
            "Kit.Dial { id: dial } Binding { target: dial; property: \"color\"; value: \"red\" }",
            Some("`color`"),
        ),
    ] {
        let files = std::collections::BTreeMap::from([
            ("app/Gauge".to_string(), alone(gauge)),
            // A file named as the component is not what `Kit.Dial` names.
            ("app/Dial".to_string(), alone(gauge)),
            (
                "app/Kit".to_string(),
                alone(&format!("import QtQuick\n{kit}\n")),
            ),
            (
                "app/Main".to_string(),
                alone(&format!("import Ljos.Ui\nItem {{ {main} }}\n")),
            ),
        ]);
        assert!(
            matches!(files["app/Kit"].outcome, Outcome::Lowered(_)),
            "{kit}: {:?}",
            files["app/Kit"].outcome
        );
        let outcomes = group(&files);
        match (held, &outcomes["app/Kit"]) {
            (Some(name), Outcome::Kept(kept)) => assert!(
                kept.to_string().starts_with(&format!(
                    "`Main.qml` is left as it is and binds {name} on it"
                )),
                "{main}: {kept}"
            ),
            (None, Outcome::Lowered(_)) => {}
            (_, outcome) => panic!("{kit} / {main}: {outcome:?}"),
        }
        assert!(
            matches!(outcomes["app/Dial"], Outcome::Lowered(_)),
            "{main}: {:?}",
            outcomes["app/Dial"]
        );
    }
}

#[test]
fn a_file_reached_by_address_or_directory_is_of_the_group() {
    let lowers = "import QtQuick\nRectangle { color: \"red\" }\n";
    // Kept: it makes objects from text, whose uses no one sees.
    for (main, other) in [
        (
            "import QtQuick\nItem { function f(q) { q.createQmlObject(\"\", this) } Loader { source: \"../parts/Part.qml\" } }\n",
            "parts/Part",
        ),
        (
            "import QtQuick\nimport \"../parts\"\nItem { function f(q) { q.createQmlObject(\"\", this) } }\n",
            "parts/Part",
        ),
    ] {
        let files = std::collections::BTreeMap::from([
            ("app/Main".to_string(), alone(main)),
            (other.to_string(), alone(lowers)),
            ("app/Swatch".to_string(), alone(lowers)),
        ]);
        let outcomes = group(&files);
        assert!(matches!(outcomes[other], Outcome::Kept(_)), "{main}");
        // Named by nothing: alone.
        assert!(matches!(outcomes["app/Swatch"], Outcome::Lowered(_)));
    }
}

/// `import MyControls` keeps the importer; the module's `MyButton`, lowered
/// alone, would have a `fill` where the importer sets `color`.
#[test]
fn a_module_of_the_project_is_of_the_group_of_the_files_that_import_it() {
    let button = "import QtQuick\nRectangle { }\n";
    let main = "import QtQuick\nimport MyControls\nItem { MyButton { color: \"red\" } }\n";
    for module in ["app/MyControls/MyButton", "imports/MyControls/MyButton"] {
        let files = std::collections::BTreeMap::from([
            ("app/Main".to_string(), alone(main)),
            (module.to_string(), alone(button)),
            ("app/Lone".to_string(), alone(button)),
        ]);
        let outcomes = group(&files);
        assert!(matches!(outcomes["app/Main"], Outcome::Kept(_)));
        assert!(
            matches!(outcomes[module], Outcome::Kept(_)),
            "{module}: {:?}",
            outcomes[module]
        );
        assert!(matches!(outcomes["app/Lone"], Outcome::Lowered(_)));
    }
    // A dotted name is a directory per part.
    let dotted = "import QtQuick\nimport My.Controls\nItem { MyButton { color: \"red\" } }\n";
    let files = std::collections::BTreeMap::from([
        ("app/Main".to_string(), alone(dotted)),
        ("lib/My/Controls/MyButton".to_string(), alone(button)),
        ("lib/Controls/Other".to_string(), alone(button)),
    ]);
    let outcomes = group(&files);
    assert!(matches!(
        outcomes["lib/My/Controls/MyButton"],
        Outcome::Kept(_)
    ));
    assert!(matches!(
        outcomes["lib/Controls/Other"],
        Outcome::Lowered(_)
    ));
}

/// A project with a module `Gauges` of QML files (`Dial`, a `Rectangle`;
/// `Palette`, a singleton `QtObject`; `Text`, `Label` and `Timer`, types of
/// its own of Qt's names, and `App`, of Ljós's), a native module `Sensors`,
/// and a directory `parts` with `Swatch`. It knows every type of each.
struct Project;

impl Locals for Project {
    fn root(&self, _: &str) -> Option<Root> {
        None
    }

    fn module(&self, uri: &str) -> Option<ProjectModule> {
        match uri {
            "Gauges" => Some(ProjectModule::Files),
            "Sensors" => Some(ProjectModule::Native),
            _ => None,
        }
    }

    fn imported(&self, from: Imported<'_>, name: &str) -> Option<Root> {
        match (from, name) {
            (Imported::Module("Gauges"), "Dial") => Some(root_of("Rectangle", &[])),
            (Imported::Module("Gauges"), "Palette") => Some(root_of("QtObject", &[])),
            (Imported::Module("Gauges"), "Text") => Some(root_of("Rectangle", &[])),
            (Imported::Module("Gauges"), "Label") => Some(root_of("Rectangle", &[])),
            (Imported::Module("Gauges"), "Timer") => Some(root_of("Rectangle", &[])),
            (Imported::Module("Gauges"), "App") => Some(root_of("QtObject", &[])),
            (Imported::Dir("parts"), "Swatch") => Some(root_of("Rectangle", &[])),
            _ => None,
        }
    }

    fn imports_type(&self, from: Imported<'_>, name: &str) -> Option<bool> {
        Some(self.imported(from, name).is_some())
    }
}

/// A native module of the project is a reason, and the file is read on
/// past it (#1373).
#[test]
fn a_native_module_of_the_project_does_not_hide_the_reasons_after_it() {
    let source = "import QtQuick\nimport Sensors\nItem {\n    property string page: \"Page\"\n    Loader { source: page + \".qml\" }\n}\n";
    let reasons = crate::reasons(source, None, &Project);
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert_eq!(reasons[0].at, source.find("import Sensors").unwrap());
    assert_eq!(reasons[1].at, source.find("source:").unwrap());
}

fn lowered_in_project(source: &str) -> String {
    match lower(source, &Project) {
        Outcome::Lowered(lowered) => lowered.text,
        other => panic!("not lowered: {other:?}"),
    }
}

#[test]
fn a_module_of_the_project_is_lowered_and_its_types_are_their_roots() {
    let text = lowered_in_project(
        "import QtQuick\nimport Gauges\nItem { Dial { id: d; color: \"red\" } Rectangle { color: d.color } }\n",
    );
    assert_eq!(
        text,
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Gauges\n\
         Item { Dial { id: d; fill: \"red\" } Rectangle { fill: d.fill } }\n"
    );
}

#[test]
fn a_directory_imported_by_path_has_its_types_by_their_roots() {
    let text = lowered_in_project(
        "import QtQuick\nimport \"parts\"\nItem { Swatch { color: \"red\" } }\n",
    );
    assert!(text.contains("Swatch { fill: \"red\" }"), "{text}");
    // A script imported by path is no directory of types.
    let text = lowered_in_project(
        "import QtQuick\nimport \"lib.js\" as Lib\nItem { Rectangle { color: Lib.tint } }\n",
    );
    assert!(text.contains("fill: Lib.tint"), "{text}");
}

/// A module of the project that brings an `App` of its own leaves
/// `Qt.platform` nowhere to go, and keeps the file.
#[test]
fn a_member_of_qt_whose_home_a_module_of_the_project_may_name_keeps_the_file() {
    match lower(
        "import QtQuick\nimport Gauges\nItem { x: Qt.platform.os.length; y: Qt.point(1, 2).y }\n",
        &Project,
    ) {
        Outcome::Kept(kept) => assert_eq!(
            kept.to_string(),
            "`Qt.platform` needs `App`, which a type of a directory the file imports could be"
        ),
        other => panic!("lowered: {other:?}"),
    }
}

/// Where the project knows every type of what the file imports, and none
/// is `App`, `Qt.platform` is `App.platform`.
#[test]
fn a_member_of_qt_whose_home_no_type_the_file_imports_is_lowered() {
    let text =
        lowered_in_project("import QtQuick\nimport \"parts\"\nItem { x: Qt.platform.os.length }\n");
    assert!(text.contains("x: App.platform.os.length"), "{text}");
    assert!(text.contains("import Ljos.Core"), "{text}");
}

#[test]
fn a_singleton_of_the_project_is_read_as_its_root() {
    // A `QtObject` has no `fill`: its `color` is its own.
    let text =
        lowered_in_project("import QtQuick\nimport Gauges\nRectangle { color: Palette.color }\n");
    assert!(text.contains("fill: Palette.color"), "{text}");
}

#[test]
fn a_type_of_the_project_imported_after_qt_is_the_projects() {
    // `Text` of `Gauges` is a Rectangle: its `color` is a fill.
    let text =
        lowered_in_project("import QtQuick\nimport Gauges\nItem { Text { color: \"red\" } }\n");
    assert!(text.contains("Text { fill: \"red\" }"), "{text}");
    // Imported before Qt's, the name is Qt's `Text`.
    let text =
        lowered_in_project("import Gauges\nimport QtQuick\nItem { Text { color: \"red\" } }\n");
    assert!(text.contains("Text { color: \"red\" }"), "{text}");
}

#[test]
fn a_type_of_the_project_imported_after_qtqml_is_the_projects() {
    // `Timer` of `Gauges` is a Rectangle: its `color` is a fill, in a file
    // of QtQml alone as beside QtQuick.
    for qt in ["import QtQml", "import QtQuick\nimport QtQml"] {
        let text = lowered_in_project(&format!(
            "{qt}\nimport Gauges\nItem {{ Timer {{ color: \"red\" }} }}\n"
        ));
        assert!(text.contains("Timer { fill: \"red\" }"), "{text}");
    }
    // Imported before QtQml, the name is QtQml's `Timer`, whose members
    // keep their names.
    for qt in [
        "import Gauges\nimport QtQml",
        "import QtQuick\nimport Gauges\nimport QtQml",
    ] {
        let text = lowered_in_project(&format!("{qt}\nItem {{ Timer {{ color: \"red\" }} }}\n"));
        assert!(text.contains("Timer { color: \"red\" }"), "{text}");
    }
}

#[test]
fn a_module_the_project_does_not_have_as_files_keeps_the_file() {
    let kept = |source: &str| match lower(source, &Project) {
        Outcome::Kept(kept) => (kept.to_string(), kept.at),
        other => panic!("lowered: {other:?}"),
    };
    assert_eq!(
        kept("import QtQuick\nimport Sensors\nItem { }\n"),
        (
            "it imports `Sensors`, a module of the project whose types are native: they are not lowered"
                .to_string(),
            15
        )
    );
    assert_eq!(
        kept("import QtQuick\nimport Elsewhere\nItem { }\n").0,
        "it imports `Elsewhere`, a module of the program's own, not one of Qt's: neither a description of its types (`ljostypes.json`) nor the import path has it: the program's test writes one with `ljos::types::check_file`, run as `LJOS_TYPES=write cargo test --no-fail-fast`"
    );
    assert_eq!(
        kept("import QtQuick\nimport Gauges as G\nItem { G.Dial { } }\n").0,
        "it imports `Gauges` under a name"
    );
}

/// A file below a module's directory may be the module's, unless a
/// `qmldir` describes the directory it is in: then it is a module of its
/// own (`My/Controls/Material`), which `import My.Controls` does not bring.
#[test]
fn a_module_below_an_imported_one_is_not_of_its_group() {
    let button = "import QtQuick\nRectangle { }\n";
    let main = "import QtQuick\nimport My.Controls\nItem { MyButton { } }\n";
    let described = |source: &str| Alone {
        described: true,
        ..alone(source)
    };
    let files = std::collections::BTreeMap::from([
        // Kept for what it does with the files it uses, which the pass
        // cannot read: it keeps every file of its group.
        (
            "app/Main".to_string(),
            Alone {
                outcome: Outcome::Kept(Kept {
                    cause: Cause::ComponentText,
                    at: 0,
                }),
                ..alone(main)
            },
        ),
        ("lib/My/Controls/MyButton".to_string(), described(button)),
        ("lib/My/Controls/Basic/Card".to_string(), alone(button)),
        (
            "lib/My/Controls/Material/MyButton".to_string(),
            described(button),
        ),
        (
            "lib/My/Controls/Material/impl/Ink".to_string(),
            alone(button),
        ),
    ]);
    let outcomes = group(&files);
    for kept in ["lib/My/Controls/MyButton", "lib/My/Controls/Basic/Card"] {
        assert!(
            matches!(outcomes[kept], Outcome::Kept(_)),
            "{kept}: {:?}",
            outcomes[kept]
        );
    }
    for lowered in [
        "lib/My/Controls/Material/MyButton",
        "lib/My/Controls/Material/impl/Ink",
    ] {
        assert!(
            matches!(outcomes[lowered], Outcome::Lowered(_)),
            "{lowered}: {:?}",
            outcomes[lowered]
        );
    }
}

/// The project's loader says which files a module's import brings: they
/// are of the importer's group wherever they are.
#[test]
fn the_files_a_module_import_brings_are_of_the_group() {
    // Kept: it makes objects from text, whose uses no one sees.
    let main = "import QtQuick\nimport Gauges\nItem { function f(q) { q.createQmlObject(\"\", this) } Dial { } }\n";
    let importer = Alone {
        outcome: lower(main, &Project),
        references: references(main),
        uses: vec!["src/qml/Dial".to_string()],
        described: false,
        ljos: false,
    };
    assert!(matches!(importer.outcome, Outcome::Kept(_)));
    let files = std::collections::BTreeMap::from([
        ("app/Main".to_string(), importer),
        (
            "src/qml/Dial".to_string(),
            alone("import QtQuick\nRectangle { color: \"red\" }\n"),
        ),
    ]);
    let outcomes = group(&files);
    let Outcome::Kept(kept) = &outcomes["src/qml/Dial"] else {
        panic!("{:?}", outcomes["src/qml/Dial"]);
    };
    assert!(
        kept.to_string()
            .contains("used by `Main.qml`, which is kept"),
        "{}",
        kept
    );
}

#[test]
fn a_singleton_beside_the_file_is_read_as_its_root() {
    let tones = "pragma Singleton\nimport QtQml\nQtObject { property color color: \"#30a050\" }\n";
    assert_eq!(
        crate::root(tones, Scripts::Qml)
            .map(|root| root.type_name)
            .as_deref(),
        Some("QtObject")
    );
    let locals = |name: &str| {
        (name == "Tones")
            .then(|| crate::root(tones, Scripts::Qml))
            .flatten()
    };
    let source = "import QtQuick\nRectangle {\n  Rectangle { color: Tones.color }\n}\n";
    match lower(source, &locals) {
        Outcome::Lowered(lowered) => assert!(lowered.text.contains("fill: Tones.color")),
        other => panic!("not lowered: {other:?}"),
    }
}

/// A `.ljos` file's scripts are TypeScript, whose type arguments QML's
/// JavaScript does not read.
#[test]
fn a_file_s_root_is_read_as_its_scripts_are() {
    let counts = "Item {\n  function counted() { return new Map<string, number>() }\n}\n";
    let declares = |scripts| crate::root(counts, scripts).expect("a root").declares;
    assert_eq!(declares(Scripts::Typed), ["counted"]);
    assert!(declares(Scripts::Qml).is_empty());
}

/// The plain controls only bring their style's types, so the project's
/// `Label` is found before theirs wherever it is imported; a style's own
/// module has its types, and there the last import is the one.
#[test]
fn a_type_of_the_project_is_found_before_the_plain_controls() {
    let lower = |source: &str| {
        lower(
            source,
            &Styled {
                locals: &Project,
                style: CONTROLS_STYLE,
                natives: None,
            },
        )
    };
    let lowered = |source: &str| match lower(source) {
        Outcome::Lowered(lowered) => lowered.text,
        other => panic!("not lowered: {other:?}"),
    };
    // `Label` of `Gauges` is a Rectangle: its `color` is a fill.
    let text = lowered(
        "import QtQuick\nimport QtQuick.Controls\nimport Gauges\nItem { Label { color: \"red\" } }\n",
    );
    assert!(text.contains("Label { fill: \"red\" }"), "{text}");
    // Lowered, `Ljos.Controls.Basic` would be after it.
    let Outcome::Kept(kept) = lower(
        "import QtQuick\nimport Gauges\nimport QtQuick.Controls\nItem { Label { color: \"red\" } }\n",
    ) else {
        panic!("lowered");
    };
    assert_eq!(
        kept.to_string(),
        "`Label` is a file of the project, and Ljos.Controls.Basic, which the lowered file imports, has a `Label` that would be found first"
    );
    let text = lowered(
        "import QtQuick\nimport Gauges\nimport QtQuick.Controls.Basic\nItem { Label { color: \"red\" } }\n",
    );
    assert!(text.contains("Label { color: \"red\" }"), "{text}");
}

/// A type qualified by a namespace the file imports is that module's, by
/// its last name; one qualified by another name is an inline component of
/// the file of that name.
#[test]
fn a_namespace_qualifies_a_modules_type_and_a_file_name_its_component() {
    let found = crate::group::references(
        "import QtQuick as QQ\nimport QtQuick.Controls as C\n\
         QQ.Item { component Dial: QQ.Rectangle {} C.Button { text: \"a\" } Kit.Dial { color: \"red\" } }\n",
    );
    assert_eq!(found.components[0].base, "Rectangle");
    for bound in [("Button", "text"), ("Kit.Dial", "color")] {
        assert!(
            found
                .bound
                .contains(&(bound.0.to_string(), bound.1.to_string())),
            "{:?}",
            found.bound
        );
    }
    assert!(
        !found.bound.iter().any(|(on, _)| on == "Dial"),
        "{:?}",
        found.bound
    );
    for ty in ["Button", "Item", "Kit"] {
        assert!(
            found.types.iter().any(|t| t == ty),
            "{ty}: {:?}",
            found.types
        );
    }
    for ty in ["C", "QQ", "Dial"] {
        assert!(
            !found.types.iter().any(|t| t == ty),
            "{ty}: {:?}",
            found.types
        );
    }
}

/// A file left as it is that is built on a lowered one has its names: what
/// a file binds on it is bound on the lowered one, through any number of
/// such files, unless one declares the name itself.
#[test]
fn a_file_binding_on_a_wrapper_left_as_it_is_keeps_what_it_is_built_on() {
    for (wrappers, main, held) in [
        (
            vec![("Bridge", "Swatch { }")],
            "Bridge { color: \"red\" }",
            true,
        ),
        (
            vec![("Mid", "Swatch { }"), ("Bridge", "Mid { }")],
            "Bridge { onColorChanged: {} }",
            true,
        ),
        (vec![("Bridge", "Swatch { }")], "Bridge { width: 4 }", false),
        (
            vec![("Bridge", "Swatch { property color color }")],
            "Bridge { color: \"red\" }",
            false,
        ),
    ] {
        let mut files = std::collections::BTreeMap::from([
            (
                "app/Swatch".to_string(),
                alone("import QtQuick\nRectangle { }\n"),
            ),
            (
                "app/Main".to_string(),
                alone(&format!("import Ljos.Ui\nItem {{ {main} }}\n")),
            ),
        ]);
        for (name, source) in &wrappers {
            files.insert(format!("app/{name}"), alone(&format!("{source}\n")));
            assert!(
                matches!(files[&format!("app/{name}")].outcome, Outcome::Unchanged),
                "{source}"
            );
        }
        let outcomes = group(&files);
        match (held, &outcomes["app/Swatch"]) {
            (true, Outcome::Kept(kept)) => assert!(
                kept.to_string()
                    .starts_with("`Main.qml` is left as it is and binds `"),
                "{main}: {kept}"
            ),
            (false, Outcome::Lowered(_)) => {}
            (_, outcome) => panic!("{wrappers:?} / {main}: {outcome:?}"),
        }
    }
}

/// Where two files beside one may be its root, as two imported
/// directories have a file of that name, what either renames counts.
#[test]
fn a_root_two_files_may_be_is_read_through_either() {
    let files = std::collections::BTreeMap::from([
        (
            "app/a/Dial".to_string(),
            alone("import QtQuick\nItem { }\n"),
        ),
        (
            "app/b/Dial".to_string(),
            alone("import QtQuick\nRectangle { }\n"),
        ),
        (
            "app/Wrapper".to_string(),
            alone("import QtQuick\nimport \"a\"\nimport \"b\"\nDial { }\n"),
        ),
        (
            "app/Main".to_string(),
            alone("import Ljos.Ui\nItem { Wrapper { color: \"red\" } }\n"),
        ),
    ]);
    assert!(
        matches!(files["app/Wrapper"].outcome, Outcome::Lowered(_)),
        "{:?}",
        files["app/Wrapper"].outcome
    );
    let outcomes = group(&files);
    let Outcome::Kept(kept) = &outcomes["app/Wrapper"] else {
        panic!("{:?}", outcomes["app/Wrapper"]);
    };
    assert!(
        kept.to_string()
            .starts_with("`Main.qml` is left as it is and binds `color` on it"),
        "{kept}"
    );
}

/// A file kept for another reason still does with the files it uses what
/// the pass cannot read: the lowering stops at the first reason it finds,
/// and reads no further, but what the file hides is found apart from it.
#[test]
fn a_file_kept_for_another_reason_that_hides_its_uses_keeps_them() {
    let swatch = "import QtQuick\nRectangle { color: \"red\" }\n";
    // Each is kept first for `WorkerScript`, which has no name in Ljós's
    // API, and then hides what it does with `Swatch`.
    for (main, hides) in [
        (
            "WorkerScript { } Swatch { } function f(q) { q.createQmlObject(\"Swatch { color: 'blue' }\", this) }",
            "makes objects from QML text",
        ),
        (
            "WorkerScript { } Swatch { } function f(q) { q[\"createQmlObject\"](\"Swatch { color: 'blue' }\", this) }",
            "makes objects from QML text",
        ),
        (
            "WorkerScript { } Swatch { } function f() { Qt.createQmlObject(\"Swatch { color: 'blue' }\", this) }",
            "makes objects from QML text",
        ),
        (
            "WorkerScript { } Loader { id: l; source: \"Swatch.qml\" } function f() { l.source = \"Swatch.qml\" }",
            "a `Loader`'s `source`",
        ),
        (
            "WorkerScript { } Loader { source: \"Swatch.qml\"; onSourceChanged: {} }",
            "a `Loader`'s `source`",
        ),
        (
            "WorkerScript { } Loader { source: \"Swatch.qml\"; function f() { setSource(\"Swatch.qml\") } }",
            "a `Loader`'s `source`",
        ),
    ] {
        let files = std::collections::BTreeMap::from([
            (
                "app/Main".to_string(),
                alone(&format!("import QtQuick\nItem {{ {main} }}\n")),
            ),
            ("app/Swatch".to_string(), alone(swatch)),
        ]);
        let Outcome::Kept(first) = &files["app/Main"].outcome else {
            panic!("{main}: {:?}", files["app/Main"].outcome);
        };
        assert!(first.to_string().contains("WorkerScript"), "{first}");
        let outcomes = group(&files);
        let Outcome::Kept(kept) = &outcomes["app/Swatch"] else {
            panic!("{main}: {:?}", outcomes["app/Swatch"]);
        };
        let kept = kept.to_string();
        assert!(
            kept.starts_with("it is used by `Main.qml`, which is kept") && kept.contains(hides),
            "{main}: {kept}"
        );
    }
}

/// A kept file that reads a `Loader`'s `source` of its own, or names
/// `createQmlObject` nowhere, hides nothing: it keeps only what it binds
/// a renamed name on.
#[test]
fn a_kept_file_that_hides_nothing_keeps_only_what_it_binds_on() {
    let swatch = "import QtQuick\nRectangle { color: \"red\" }\n";
    for main in [
        "WorkerScript { } Swatch { }",
        "WorkerScript { } Loader { id: l; source: \"Swatch.qml\" } Item { property url source; function f() { source = \"x\" } }",
        "WorkerScript { } Swatch { } function f(o) { o.createObject(this) }",
    ] {
        let files = std::collections::BTreeMap::from([
            (
                "app/Main".to_string(),
                alone(&format!("import QtQuick\nItem {{ {main} }}\n")),
            ),
            ("app/Swatch".to_string(), alone(swatch)),
        ]);
        let outcomes = group(&files);
        assert!(
            matches!(outcomes["app/Swatch"], Outcome::Lowered(_)),
            "{main}: {:?}",
            outcomes["app/Swatch"]
        );
    }
}

/// What names a member of an object by a string (a `Synchronizer`'s
/// `sourceProperty` of its `sourceObject`, an animation's `property` or
/// `properties` of its `target` or `targets`) binds that name on the
/// object's type, as a `Binding`'s `property` does: lowered, the string
/// would name a member the object no longer has.
#[test]
fn a_kept_file_naming_a_member_by_a_string_keeps_the_file_it_renames() {
    let swatch = "import QtQuick\nRectangle { color: \"red\" }\n";
    let label = "import QtQuick\nText { color: \"red\" }\n";
    for (main, held) in [
        (
            "Swatch { id: s } Synchronizer { sourceObject: s; sourceProperty: \"color\" }",
            true,
        ),
        (
            "Swatch { id: s } Item { id: t; property color c } Synchronizer { sourceObject: t; sourceProperty: \"c\"; targetObject: s; targetProperty: \"color\" }",
            true,
        ),
        (
            "Swatch { id: s } ColorAnimation { target: s; property: \"color\" }",
            true,
        ),
        (
            "Swatch { id: s } NumberAnimation { targets: [s]; properties: \"x,color\" }",
            true,
        ),
        (
            "Swatch { id: s } PropertyAction { target: (s); property: \"color\" }",
            true,
        ),
        // `x` keeps its name.
        (
            "Swatch { id: s } Synchronizer { sourceObject: s; sourceProperty: \"x\" }",
            false,
        ),
        (
            "Swatch { id: s } NumberAnimation { target: s; properties: \"x, y\" }",
            false,
        ),
        // Text's `color` keeps its name.
        (
            "Label { id: s } Synchronizer { sourceObject: s; sourceProperty: \"color\" }",
            false,
        ),
    ] {
        let files = std::collections::BTreeMap::from([
            (
                "app/Main".to_string(),
                alone(&format!(
                    "import QtQuick\nimport Qt.labs.synchronizer\nItem {{ WorkerScript {{ }} {main} }}\n"
                )),
            ),
            ("app/Swatch".to_string(), alone(swatch)),
            ("app/Label".to_string(), alone(label)),
        ]);
        assert!(
            matches!(files["app/Main"].outcome, Outcome::Kept(_)),
            "{main}: {:?}",
            files["app/Main"].outcome
        );
        let outcomes = group(&files);
        let used = if main.starts_with("Label") {
            "app/Label"
        } else {
            "app/Swatch"
        };
        match (held, &outcomes[used]) {
            (true, Outcome::Kept(kept)) => assert!(
                kept.to_string()
                    .starts_with("`Main.qml` is left as it is and binds `color` on it"),
                "{main}: {kept}"
            ),
            (false, Outcome::Lowered(_)) => {}
            (_, outcome) => panic!("{main}: {outcome:?}"),
        }
    }
}

/// A `Loader` whose `source` is made as it runs may load any file beside
/// it: the file keeps every file it uses, whether that is the reason it
/// gives or one past it.
#[test]
fn a_kept_file_whose_loader_source_is_made_as_it_runs_keeps_what_it_uses() {
    let swatch = "import QtQuick\nRectangle { color: \"red\" }\n";
    let made = "property string page: \"Swatch\"; Loader { source: page + \".qml\" }";
    for main in [
        format!("Swatch {{ }} {made}"),
        format!("WorkerScript {{ }} Swatch {{ }} {made}"),
    ] {
        let files = std::collections::BTreeMap::from([
            (
                "app/Main".to_string(),
                alone(&format!("import QtQuick\nItem {{ {main} }}\n")),
            ),
            ("app/Swatch".to_string(), alone(swatch)),
        ]);
        let outcomes = group(&files);
        let Outcome::Kept(kept) = &outcomes["app/Swatch"] else {
            panic!("{main}: {:?}", outcomes["app/Swatch"]);
        };
        assert_eq!(
            kept.to_string(),
            "it is used by `Main.qml`, which is kept: a `Loader`'s `source` is made as it runs, so \
             what it loads is not known",
            "{main}"
        );
    }
}

/// A file of the project placed in Qt's layout whose size there the pass
/// does not know, or whose `Repeater` root makes what it does not read, is
/// laid out as Qt's: lowered, it would be Ljós's, so it is kept with the
/// file that places it, whatever that file is kept for first.
#[test]
fn a_file_placed_in_a_kept_layout_the_pass_cannot_size_is_kept() {
    let layouts = Root {
        type_name: "RowLayout".to_owned(),
        imports: vec!["QtQuick".to_owned(), "QtQuick.Layouts".to_owned()],
        ..Root::default()
    };
    let strip = "import QtQuick\nimport QtQuick.Layouts\nRowLayout { Rectangle { Layout.fillWidth: true; implicitWidth: 30; implicitHeight: 20 } }\n";
    let cells = "import QtQuick\nRepeater { model: 3; Rectangle { implicitWidth: 30; implicitHeight: 20 } }\n";
    for (name, file, root, says) in [
        (
            "Strip",
            strip,
            layouts,
            "whose size in a `ColumnLayout` the pass does not know",
        ),
        (
            "Cells",
            cells,
            root_of("Repeater", &[]),
            "whose root is a `Repeater`",
        ),
    ] {
        let locals = move |n: &str| (n == name).then(|| root.clone());
        for main in [
            format!("ColumnLayout {{ width: 200; {name} {{ }} }}"),
            format!("Item {{ WorkerScript {{ }} ColumnLayout {{ width: 200; {name} {{ }} }} }}"),
        ] {
            let source = format!("import QtQuick\nimport QtQuick.Layouts\n{main}\n");
            let files = std::collections::BTreeMap::from([
                ("app/Main".to_string(), alone_in(&source, &locals)),
                (format!("app/{name}"), alone_in(file, &no_locals)),
            ]);
            assert!(
                matches!(files[&format!("app/{name}")].outcome, Outcome::Lowered(_)),
                "{name} alone: {:?}",
                files[&format!("app/{name}")].outcome
            );
            let outcomes = group(&files);
            let Outcome::Kept(kept) = &outcomes[&format!("app/{name}")] else {
                panic!("{main}: {:?}", outcomes[&format!("app/{name}")]);
            };
            let kept = kept.to_string();
            assert!(
                kept.starts_with("it is used by `Main.qml`, which is kept: ")
                    && kept.contains(says),
                "{main}: {kept}"
            );
        }
    }
}

/// A file whose layout is lowered lays out what a file that stays Qt's
/// gives it otherwise, unless it is given nothing Ljós's needs told.
#[test]
fn a_kept_file_keeps_the_layout_it_gives_children() {
    let field = "import QtQuick\nimport QtQuick.Layouts\nItem {\n    \
                 default property alias content: row.data\n    RowLayout { id: row }\n}\n";
    let locals =
        |name: &str| (name == "Field").then(|| crate::root(field, Scripts::Qml).expect("a root"));
    let group = |main: &str| {
        group(&std::collections::BTreeMap::from([
            ("Field".to_owned(), alone_in(field, &locals)),
            ("Main".to_owned(), alone_in(main, &locals)),
        ]))
    };
    let kept = "import QtQuick\nItem { WorkerScript { } Field { Rectangle { } } }\n";
    let outcome = group(kept);
    let Outcome::Kept(why) = &outcome["Field"] else {
        panic!("{:?}", outcome["Field"]);
    };
    assert_eq!(
        why.to_string(),
        "`Main.qml` is kept and gives its `RowLayout` children written for Qt's, which Ljós's \
         `Row` would lay out otherwise"
    );
    // One that gives it nothing, and one that is lowered with it.
    for main in [
        "import QtQuick\nItem { WorkerScript { } Field { } }\n",
        "import QtQuick\nItem { Field { Rectangle { } } }\n",
    ] {
        let outcome = group(main);
        assert!(
            matches!(outcome["Field"], Outcome::Lowered(_)),
            "{main}: {:?}",
            outcome["Field"]
        );
    }
}
