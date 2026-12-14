//! Tests of the non-visual core: `QtObject`, `Timer`, `Connections`,
//! `Binding`, and `Qt.labs.synchronizer`, whose `Synchronizer` `Ljos.Core`
//! has as it is.

use super::*;

#[test]
fn a_file_of_qtqml_alone_imports_ljos_core() {
    assert_eq!(
        lowered("import QtQml\nQtObject { }\n"),
        "pragma Scripts: JavaScript; import Ljos.Core\nObject { }\n"
    );
}

#[test]
fn a_type_of_qtqml_brings_ljos_core_onto_the_import_line() {
    assert_eq!(
        lowered("import QtQuick\nItem { Timer { } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\nItem { Timer { } }\n"
    );
    // An attached object of one is naming it too.
    assert_eq!(
        lowered("import QtQuick\nItem { Component.onCompleted: {} }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         Item { Component.onCompleted: {} }\n"
    );
    // A member of `Qt` whose home is Ljos.Core's brings it too.
    assert_eq!(
        lowered("import QtQuick\nItem { property color c: Qt.darker(\"red\") }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         Item { property color c: Color.of(\"red\").darker() }\n"
    );
}

/// `Font.DemiBold` beside `Qt.font` is read off the `Font` that `Font.of`
/// is, which has Qt's font enums; a script's own `Font` still keeps the
/// file.
#[test]
fn a_font_enum_beside_qt_font_is_the_font_type_s() {
    assert_eq!(
        lowered("import QtQuick\nItem { property font f: Qt.font({ weight: Font.DemiBold }) }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         Item { property font f: Font.of({ weight: Font.DemiBold }) }\n"
    );
    assert_eq!(
        kept_for("import QtQuick\nItem { function f() { const Font = 1; return Qt.font({}) } }\n"),
        "`Qt.font` needs `Font`, which the file names something else"
    );
}

#[test]
fn an_import_of_qtqml_beside_qtquick_becomes_ljos_core() {
    assert_eq!(
        lowered("import QtQuick\nimport QtQml\nItem { }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Core\nItem { }\n"
    );
}

#[test]
fn a_model_of_qtqml_is_had_from_ljos_models_not_ljos_core() {
    assert_eq!(
        lowered("import QtQuick\nItem { ListModel { } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Models\nItem { ListModel { } }\n"
    );
    // Beside a type of Ljos.Core, the file imports both.
    assert_eq!(
        lowered("import QtQuick\nItem { ListModel { } Timer { } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core; import Ljos.Models\nItem { ListModel { } Timer { } }\n"
    );
}

#[test]
fn a_file_of_qtqml_that_names_a_type_of_ljos_ui_imports_it_too() {
    // `QtQuick.Layouts` without `QtQuick`: its layout is Ljós.Ui's.
    let text = lowered(
        "import QtQml\nimport QtQuick.Layouts\n\
         RowLayout { Item { implicitWidth: 8; Layout.fillWidth: true } }\n",
    );
    assert!(
        text.starts_with("pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n"),
        "{text}"
    );
}

/// Only Qt's table has a type of `QtQml` that `Ljos.Core` has not: Ljós's
/// own describes no more of `QtQml` than `Ljos.Core` brings.
#[test]
fn a_type_of_qtqml_that_ljos_core_has_not_keeps_the_file() {
    if !qt_types::has_qt_table() {
        return;
    }
    let reason = kept_for("import QtQml\nLoggingCategory { name: \"a\" }\n");
    assert_eq!(reason, "`LoggingCategory` is not in Ljos.Core yet");
}

/// A type the file writes, of a property or a signal's argument, is one
/// it names as much as one it makes.
#[test]
fn a_type_of_qtqml_a_file_writes_brings_ljos_core() {
    assert_eq!(
        lowered(
            "import QtQuick\n\
             Item { property QtObject o; property Component c; property list<QtObject> xs }\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         Item { property Object o; property Component c; property list<Object> xs }\n"
    );
    assert_eq!(
        lowered("import QtQuick\nItem { signal picked(QtObject o) }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         Item { signal picked(Object o) }\n"
    );
    // A type of Ljos.Ui's is renamed where it is written too.
    assert_eq!(
        lowered("import QtQuick\nItem { property MouseArea area; property Item at }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui\n\
         Item { property PointerArea area; property Item at }\n"
    );
}

#[test]
fn a_member_of_qt_that_ljos_core_has_is_lowered_where_its_name_is_free() {
    assert_eq!(
        lowered("import QtQuick\nItem { x: Qt.platform.os.length; y: Qt.point(1, 2).y }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         Item { x: App.platform.os.length; y: point(1, 2).y }\n"
    );
    // A parameter called `Qt` is no global: its members are its own.
    assert_eq!(
        lowered("import QtQuick\nItem { function f(Qt) { return Qt.point(1, 2) } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui\n\
         Item { function f(Qt) { return Qt.point(1, 2) } }\n"
    );
}

/// A property of the home's name, a local of it, or a file beside it of
/// that name, is what the name is: a lowered file has no `Qt`, so a member
/// whose home is a name of `Ljos.Core` reads it through the name the file
/// imports the module under. One whose home is not, or a file that has
/// that name too, has nowhere to go, and the file is kept.
#[test]
fn a_member_of_qt_whose_home_the_file_hides_reads_it_through_the_module() {
    assert_eq!(
        lowered("import QtQuick\nItem { property int size: 1; width: Qt.size(1, 2).width }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core as LjosCore\n\
         Item { property int size: 1; width: LjosCore.size(1, 2).width }\n"
    );
    assert!(
        lowered("import QtQuick\nItem { function f(later) { Qt.callLater(later) } }\n")
            .contains("{ LjosCore.later(later) }"),
    );
    assert_eq!(
        kept_for(
            "import QtQuick\nItem { property int size: 1; width: Qt.size(1, 2).width\n function f() { var LjosCore } }\n"
        ),
        "`Qt.size` needs `size`, which a property of the file hides"
    );
    let app = |name: &str| (name == "App").then(|| root_of("Item", &[]));
    let Outcome::Kept(kept) = lower("import QtQuick\nItem { x: Qt.platform.os.length }\n", &app)
    else {
        panic!("lowered");
    };
    assert_eq!(
        kept.to_string(),
        "`Qt.platform` needs `App`, which a file beside it has"
    );
    // What a file it is built on declares is in sight too.
    let base = |name: &str| {
        (name == "Base").then(|| Root {
            declares: vec!["rgba".into()],
            ..root_of("Item", &[])
        })
    };
    let Outcome::Lowered(done) = lower(
        "import QtQuick\nBase { property color c: Qt.rgba(1, 0, 0, 1) }\n",
        &base,
    ) else {
        panic!("kept");
    };
    assert!(
        done.text.contains("c: LjosCore.rgba(1, 0, 0, 1)"),
        "{}",
        done.text
    );
}

/// A member of a type the file's objects are is in sight, though no other
/// word of the file is its name: in a `Component`'s handler, `url` is the
/// component's, so `Qt.resolvedUrl` reads `url` through the module's name.
#[test]
fn a_member_of_qt_whose_home_a_type_of_the_file_s_objects_has_reads_it_through_the_module() {
    assert!(
        lowered(
            "import QtQuick\nItem { Component { Component.onCompleted: console.log(Qt.resolvedUrl(\"a.png\")) } }\n"
        )
        .contains("console.log(LjosCore.url(\"a.png\"))")
    );
    // Where no object's type has it, the name is free.
    assert_eq!(
        lowered("import QtQuick\nItem { Item { x: Qt.point(1, 2).x } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         Item { Item { x: point(1, 2).x } }\n"
    );
}

#[test]
fn a_member_of_qt_whose_home_a_directory_imported_by_path_may_be_keeps_the_file() {
    // `qml/App.qml` is not beside the file: what a directory imported by
    // path has is not in sight of the pass.
    assert_eq!(
        kept_for(
            "import QtQuick\nimport \"qml\"\nItem { x: Qt.platform.os.length; y: Qt.point(1, 2).y }\n"
        ),
        "`Qt.platform` needs `App`, which a type of a directory the file imports could be"
    );
    // Under a name, the directory's types are that name's.
    assert_eq!(
        lowered("import QtQuick\nimport \"qml\" as Q\nItem { x: Qt.platform.os.length }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         import \"qml\" as Q\nItem { x: App.platform.os.length }\n"
    );
}

#[test]
fn qt_resolved_url_given_a_context_keeps_the_file() {
    // Qt 6 resolves against the file of the second argument's component;
    // `url` takes one.
    assert_eq!(
        lowered("import QtQuick\nItem { property url a: Qt.resolvedUrl(\"a.png\") }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         Item { property url a: url(\"a.png\") }\n"
    );
    assert_eq!(
        kept_for("import QtQuick\nItem { property url b: Qt.resolvedUrl(\"b.png\", this) }\n"),
        "`Qt.resolvedUrl` given an object to resolve against has no home in Ljós's API yet"
    );
}

#[test]
fn qt_resolved_url_given_a_spread_keeps_the_file() {
    // A spread may carry the context too, so it counts as more than one.
    assert_eq!(
        kept_for("import QtQuick\nItem { property url c: Qt.resolvedUrl(...[\"c.png\", this]) }\n"),
        "`Qt.resolvedUrl` given an object to resolve against has no home in Ljós's API yet"
    );
}

#[test]
fn qt_resolved_url_not_called_with_one_argument_keeps_the_file() {
    // `.call`, `.apply` and the bare function may pass a context `url` drops.
    for written in [
        "Qt.resolvedUrl.call(null, \"c.png\", this)",
        "Qt.resolvedUrl.apply(null, [\"d.png\", this])",
        "Qt.resolvedUrl",
    ] {
        assert_eq!(
            kept_for(&format!(
                "import QtQuick\nItem {{ property var c: {written} }}\n"
            )),
            "`Qt.resolvedUrl` has no home in Ljós's API yet",
            "{written}"
        );
    }
}

/// A `Connections` is aimed at its target only through its handlers: one of
/// an id's renamed signal is renamed, its own members are not, and one it
/// cannot follow keeps the file.
#[test]
fn a_connections_renames_the_handlers_of_its_target() {
    let at = |connections: &str| {
        format!("import QtQuick\nItem {{ Rectangle {{ id: r }} {connections} }}\n")
    };
    for (handler, lowered_as) in [
        (
            "function onColorChanged() { }",
            "function onFillChanged() { }",
        ),
        ("onColorChanged: { }", "onFillChanged: { }"),
        (
            "function onWidthChanged() { }",
            "function onWidthChanged() { }",
        ),
    ] {
        let text = lowered(&at(&format!(
            "Connections {{ target: r; enabled: true; {handler} }}"
        )));
        assert!(
            text.contains(&format!(
                "Connections {{ target: r; enabled: true; {lowered_as} }}"
            )),
            "{text}"
        );
    }
    // A target that is not an id, or none, is not followed.
    for connections in [
        "Connections { target: parent; function onColorChanged() { } }",
        "Connections { function onColorChanged() { } }",
    ] {
        assert_eq!(
            cause_of(&at(connections)),
            Cause::HandlerOnUnknown {
                handler: "onColorChanged".into()
            },
            "{connections}"
        );
    }
}

#[test]
fn qt_application_is_lowered_only_where_a_member_is_read_off_it() {
    // `App` is the application's members, not its object.
    assert_eq!(
        lowered(
            "import QtQuick\nItem { property string n: Qt.application.name\n\
             Component.onCompleted: Qt.application.name = \"x\" }\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         Item { property string n: App.name\n\
         Component.onCompleted: App.name = \"x\" }\n"
    );
    for written in [
        "Connections { target: Qt.application; function onAboutToQuit() {} }",
        "property var app: Qt.application",
    ] {
        assert_eq!(
            kept_for(&format!("import QtQuick\nItem {{ {written} }}\n")),
            "`Qt.application` handed on whole has no home in Ljós's API yet: `App` is read member by member",
            "{written}"
        );
    }
}

#[test]
fn qt_exit_is_lowered_only_with_a_code_of_0() {
    // `App.exit` quits as `quit()` does; the code does not reach the process.
    assert_eq!(
        lowered("import QtQuick\nItem { function done() { Qt.exit(0) } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         Item { function done() { App.exit(0) } }\n"
    );
    for written in [
        "Qt.exit(1)",
        "Qt.exit(code)",
        "Qt.exit()",
        "Qt.exit(...codes)",
    ] {
        assert_eq!(
            kept_for(&format!(
                "import QtQuick\nItem {{ function fail(code, codes) {{ {written} }} }}\n"
            )),
            "`Qt.exit` with a code other than 0 has no home in Ljós's API yet: `App.exit` does not carry the code to the process",
            "{written}"
        );
    }
}

/// The import takes `Ljos.Core`'s line, and nothing of the synchronizer
/// changes.
#[test]
fn a_synchronizer_lowers_to_ljos_core_as_it_is() {
    let body = "Item {\n\
    id: root\n\
    property int a: 1\n\
    property int b: 2\n\
    Synchronizer { sourceObject: root; sourceProperty: \"a\"; targetObject: root; targetProperty: \"b\" }\n\
}\n";
    assert_eq!(
        lowered(&format!(
            "import QtQuick\nimport Qt.labs.synchronizer\n{body}"
        )),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport {CORE}\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport Qt.labs.synchronizer as S\nItem { S.Synchronizer { } }\n"),
        lowered("import QtQuick\nimport Qt.labs.synchronizer\nItem { Synchronizer { } }\n")
    );
    assert_eq!(crate::ljos_module_for("Qt.labs.synchronizer"), Some(CORE));
    assert_eq!(crate::ljos_module_as_is("Qt.labs.synchronizer"), Some(CORE));
}

/// Beside `QtQml`, whose types are `Ljos.Core`'s too, one line imports
/// `Ljos.Core`: the last of the two imports'.
#[test]
fn a_synchronizer_beside_qtqml_shares_ljos_core_s_line() {
    let body = "QtObject {\n  Synchronizer { }\n  Timer { }\n}\n";
    let text = lowered(&format!(
        "import QtQml\nimport Qt.labs.synchronizer\n{body}"
    ));
    assert_eq!(text.matches("import Ljos.Core").count(), 1, "{text}");
    assert!(!text.contains("Qt.labs"), "{text}");
}

/// The declared `on` form is lowered as it is written.
#[test]
fn a_synchronizer_on_a_property_lowers() {
    let body = "Item {\n  id: root\n  property int p: 1\n  property int q: 2\n  Synchronizer on p { property alias source: root.q }\n}\n";
    assert_eq!(
        lowered(&format!(
            "import QtQuick\nimport Qt.labs.synchronizer\n{body}"
        )),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport {CORE}\n{body}")
    );
}

/// `sourceProperty` and `targetProperty` name members as strings, looked
/// up on `sourceObject` and `targetObject` by the names those have: where
/// Ljós renames the member (`color` is a `Rectangle`'s `fill`) the string
/// is renamed with it.
#[test]
fn a_synchronizer_s_names_are_its_objects_() {
    let text = lowered(
        "import QtQuick\nimport Qt.labs.synchronizer\nRectangle {\n    id: root\n    color: \"red\"\n    property color other: \"blue\"\n    Text { id: label }\n    Synchronizer { sourceObject: root; sourceProperty: \"color\"; targetObject: root; targetProperty: \"other\" }\n    Synchronizer { sourceObject: label; sourceProperty: \"color\"; targetObject: root; targetProperty: \"color\" }\n}\n",
    );
    assert!(
        text.contains("sourceObject: root; sourceProperty: \"fill\"; targetObject: root; targetProperty: \"other\""),
        "{text}"
    );
    // A `Text`'s `color` is `color` in Ljós too.
    assert!(
        text.contains("sourceObject: label; sourceProperty: \"color\"; targetObject: root; targetProperty: \"fill\""),
        "{text}"
    );
    // On a property, the member it is on is named as a value source's is.
    let text = lowered(
        "import QtQuick\nimport Qt.labs.synchronizer\nRectangle {\n    id: root\n    property color other\n    Synchronizer on color { property alias source: root.other }\n}\n",
    );
    assert!(text.contains("Synchronizer on fill {"), "{text}");
}

#[test]
fn a_synchronizer_whose_names_are_not_known_keeps_the_file() {
    // The name is made as it runs.
    assert_eq!(
        cause_of(
            "import QtQuick\nimport Qt.labs.synchronizer\nRectangle {\n    id: root\n    property string which: \"color\"\n    property color other\n    Synchronizer { sourceObject: root; sourceProperty: which; targetObject: root; targetProperty: \"other\" }\n}\n"
        ),
        Cause::Synchronized(Synchronized::Made {
            binding: "sourceProperty".into()
        })
    );
    for source in [
        // An object that is not an id of the file.
        "import QtQuick\nimport Qt.labs.synchronizer\nItem {\n    id: root\n    property Item box\n    property color c\n    Synchronizer { sourceObject: box; sourceProperty: \"color\"; targetObject: root; targetProperty: \"c\" }\n}\n",
        // No object.
        "import QtQuick\nimport Qt.labs.synchronizer\nItem {\n    id: root\n    property color c\n    Synchronizer { sourceProperty: \"color\"; targetObject: root; targetProperty: \"c\" }\n}\n",
    ] {
        assert_eq!(
            cause_of(source),
            Cause::Synchronized(Synchronized::Unknown {
                name: "color".into()
            }),
            "{source}"
        );
    }
    // An object the synchronizer may be given that is not the one it is
    // written with: through its id, or as the root of a type.
    assert_eq!(
        cause_of(
            "import QtQuick\nimport Qt.labs.synchronizer\nRectangle {\n    id: root\n    property color other\n    Text { id: label }\n    Synchronizer { id: sync; sourceObject: root; sourceProperty: \"color\"; targetObject: root; targetProperty: \"other\" }\n    Component.onCompleted: sync.sourceObject = label\n}\n"
        ),
        Cause::Synchronized(Synchronized::Reached {
            id: Some("sync".into())
        })
    );
    assert_eq!(
        cause_of(
            "import QtQuick\nimport Qt.labs.synchronizer\nRectangle {\n    id: root\n    property color other\n    component Follow: Synchronizer { sourceObject: root; sourceProperty: \"color\"; targetObject: root; targetProperty: \"other\" }\n}\n"
        ),
        Cause::Synchronized(Synchronized::Reached { id: None })
    );
    // A name it keeps is right on any object.
    lowered(
        "import QtQuick\nimport Qt.labs.synchronizer\nItem {\n    id: root\n    property real other\n    Text { id: label }\n    Synchronizer { id: sync; sourceObject: root; sourceProperty: \"width\"; targetObject: root; targetProperty: \"other\" }\n    Component.onCompleted: sync.sourceObject = label\n}\n",
    );
    // A name written with escapes is another text than the one it is.
    for (binding, source) in [
        (
            "sourceProperty",
            "import QtQuick\nimport Qt.labs.synchronizer\nRectangle {\n    id: root\n    property color other\n    Synchronizer { sourceObject: root; sourceProperty: \"c\\u006flor\"; targetObject: root; targetProperty: \"other\" }\n}\n",
        ),
        (
            "targetProperty",
            "import QtQuick\nimport Qt.labs.synchronizer\nRectangle {\n    id: root\n    property color other\n    Synchronizer { sourceObject: root; sourceProperty: \"other\"; targetObject: root; targetProperty: \"c\\u006flor\" }\n}\n",
        ),
    ] {
        assert_eq!(
            cause_of(source),
            Cause::Synchronized(Synchronized::Escaped {
                binding: binding.into()
            }),
            "{source}"
        );
    }
}

/// A type of the project's whose name `Ljos.Core` has (`Task`) is found in
/// `Ljos.Core` first once the file imports it, as a synchronizer's does.
#[test]
fn a_type_of_the_project_that_ljos_core_has_keeps_the_file() {
    let tasks = |name: &str| (name == "Task").then(|| root_of("Item", &[]));
    match lower(
        "import QtQuick\nimport Qt.labs.synchronizer\nItem { Task { } Synchronizer { } }\n",
        &tasks,
    ) {
        Outcome::Kept(kept) => assert_eq!(
            kept.cause,
            Cause::FoundFirst {
                name: "Task".into(),
                is: Some(Owner::Project),
                module: CORE
            }
        ),
        other => panic!("lowered: {other:?}"),
    }
}

/// A file that imports only `QtQuick` and names none of `Ljos.Core`'s types
/// has no `Ljos.Core` once lowered, so the project's `Clock` is still its
/// own there.
#[test]
fn a_type_of_the_project_that_ljos_core_has_lowers_without_core() {
    let clocks = |name: &str| (name == "Clock").then(|| root_of("Item", &[]));
    match lower("import QtQuick\nItem { Clock { } }\n", &clocks) {
        Outcome::Lowered(_) => {}
        other => panic!("kept: {other:?}"),
    }
}

/// Naming one of `Ljos.Core`'s types brings `Ljos.Core` into the lowered
/// file, and the project's `Clock` would be found in it first: before the
/// `Timer` or after it, or where `Qt.darker(…)` brings Core in as the file
/// settles.
#[test]
fn a_type_of_the_project_that_ljos_core_has_keeps_a_file_that_names_core() {
    let clocks = |name: &str| (name == "Clock").then(|| root_of("Item", &[]));
    for source in [
        "import QtQuick\nItem { Timer { } Clock { } }\n",
        "import QtQuick\nItem { Clock { } Timer { } }\n",
        "import QtQuick\nRectangle { color: Qt.darker(\"red\"); Clock { } }\n",
    ] {
        match lower(source, &clocks) {
            Outcome::Kept(kept) => assert_eq!(
                kept.cause,
                Cause::FoundFirst {
                    name: "Clock".into(),
                    is: Some(Owner::Project),
                    module: CORE
                },
                "{source}"
            ),
            other => panic!("lowered {source}: {other:?}"),
        }
    }
}

/// A script's `Object.assign` is JavaScript's in Qt's file, and in the
/// lowered one too, beside Ljos.Core's `Object` type: the file is lowered.
/// So for each of JavaScript's globals, which a type of Ljós's may share a
/// name with.
#[test]
fn a_script_global_beside_a_type_of_ljos_core_of_its_name_is_lowered() {
    assert_eq!(
        lowered(
            "import QtQuick\nItem { Timer { }\n  property var m: Object.assign({}, { a: 1 })\n  \
             property int n: Object.keys(m).length + Math.max(1, 2) }\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\nItem { Timer { }\n  \
         property unknown m: Object.assign({}, { a: 1 })\n  \
         property int n: Object.keys(m).length + Math.max(1, 2) }\n"
    );
    // Read before anything brings Ljos.Core in, it is no less the global.
    assert_eq!(
        lowered("import QtQuick\nItem { property var k: Object.keys({}); Timer { } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Core\n\
         Item { property unknown k: Object.keys({}); Timer { } }\n"
    );
    // A file of the project called `Object` is what Qt's file reads.
    let objects = |name: &str| (name == "Object").then(|| root_of("Item", &[]));
    match lower(
        "import QtQuick\nItem { Timer { }\n  property var o: Object }\n",
        &objects,
    ) {
        Outcome::Kept(kept) => assert_eq!(
            kept.cause,
            Cause::FoundFirst {
                name: "Object".into(),
                is: Some(Owner::Project),
                module: "Ljos.Core"
            }
        ),
        other => panic!("lowered: {other:?}"),
    }
}

/// A word of a string or a comment names nothing: `"Color scheme"` and a
/// comment about `Font` leave `Color` and `Font` free for what `Qt.alpha`
/// and `Qt.font` lower to; a name the code binds still keeps the file
/// (#1304).
#[test]
fn a_word_of_a_string_or_a_comment_hides_no_name() {
    let source = "import QtQuick\n\
Item {\n\
    // Color and Font, as the settings call them\n\
    property string label: qsTr(\"Color scheme\")\n\
    property string hint: `Font ${label} Component`\n\
    property color c: Qt.alpha(\"red\", 0.5)\n\
    property font f: Qt.font({ bold: true })\n\
}\n";
    let text = lowered(source);
    assert!(!text.contains("Qt."), "{text}");
    assert!(
        text.contains("qsTr(\"Color scheme\")") || text.contains("t`Color scheme`"),
        "{text}"
    );
    assert_eq!(
        kept_for(
            "import QtQuick\nItem { function f() { const Color = 1; return Qt.alpha(\"red\", 0.5) } }\n"
        ),
        "`Qt.alpha` needs `Color`, which the file names something else"
    );
    // A regular expression's quote, after `return`, opens no string that
    // would hide a parameter of that name later on its line.
    assert_eq!(
        kept_for(
            "import QtQuick\nItem { function f() { return /\"/ } \
             function g(Color) { return Qt.alpha(\"red\", 0.5) } }\n"
        ),
        "`Qt.alpha` needs `Color`, which the file names something else"
    );
}
