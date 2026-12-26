//! What a program whose QML names no control has: a shaken build of it
//! registers `controls::WINDOW` and not the controls
//! (docs/research/14-tree-shaking.md §3). The scenarios in `features/` run
//! with everything registered, so only this sees what is missing without
//! them.

use ljos_controls::registration::{PLATFORM_MENUS, WINDOW};
use ljos_engine::{Engine, MapSource, ObjectId};

/// The engine of such a program, its root made from `source`.
fn made(source: &str) -> (Engine, ObjectId) {
    use ljos_compiler::{Project, compile_file};
    let e = Engine::new();
    ljos_quick::register(&e);
    e.register_part(&WINDOW);
    e.register_part(&PLATFORM_MENUS);
    e.take_log();
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", source);
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = MapSource::new();
    files.insert("Main", c.file);
    e.set_component_source(files);
    let root = e
        .create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|err| panic!("Main.qml: {err}"));
    let said: Vec<String> = e.take_log().iter().map(|l| l.line()).collect();
    assert!(said.is_empty(), "{said:#?}");
    (e, root)
}

fn text(e: &Engine, o: ObjectId, name: &str) -> String {
    e.to_js_string(&e.read_by_name(o, name)).to_string()
}

#[test]
fn the_controls_are_not_there() {
    let (e, _) = made("import QtQuick\nItem { }");
    assert!(
        !e.registered_types()
            .iter()
            .any(|t| t.module.starts_with("QtQuick.Controls") || t.module == "QtQuick.Templates"),
    );
}

#[test]
fn the_application_is_the_one_object_under_each_of_its_names() {
    let (e, root) = made(
        r#"
import QtQuick
Item {
  readonly property bool same: Qt.application === Application
  readonly property string state: typeof Qt.application.state
  readonly property string screens: typeof Application.screens.length
}
"#,
    );
    assert_eq!(text(&e, root, "same"), "true");
    assert_eq!(text(&e, root, "state"), "number");
    assert_eq!(text(&e, root, "screens"), "number");
}

#[test]
fn a_window_has_its_content_item_and_what_is_put_on_it() {
    let (e, root) = made(
        r#"
import QtQuick
Window {
  id: root
  readonly property bool holds: contentItem !== null && kid.parent === contentItem
  readonly property bool itsOwn: kid.Window.window === root
  contentItem.data: [ Item { id: kid } ]
}
"#,
    );
    assert_eq!(text(&e, root, "holds"), "true");
    assert_eq!(text(&e, root, "itsOwn"), "true");
}

#[test]
fn an_items_colours_reach_the_items_inside() {
    let (e, root) = made(
        r##"
import QtQuick
Item {
  readonly property string seen: inner.palette.button
  palette.button: "#ff0000"
  Item { Item { id: inner } }
  function change() { palette.button = "#0000ff" }
}
"##,
    );
    assert_eq!(text(&e, root, "seen"), "#ff0000");
    e.invoke_by_name(root, "change", &[]).unwrap();
    assert_eq!(text(&e, root, "seen"), "#0000ff");
}

#[test]
fn the_system_menus_are_made_without_a_control() {
    let (e, root) = made(
        r#"
import QtQuick
import Qt.labs.platform
Item {
  readonly property int menus: bar.menus.length
  MenuBar { id: bar; Menu { title: "File"; MenuItem { text: "Open" } } }
}
"#,
    );
    assert_eq!(text(&e, root, "menus"), "1");
}
