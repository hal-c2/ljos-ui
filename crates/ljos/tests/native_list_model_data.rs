//! A list of records a Rust type sets on a `var` property, read through
//! a binding into a view: each delegate's `modelData` is its record,
//! however often the list is replaced.

use ljos::prelude::*;

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Source")]
pub struct Source {
    #[ljos(notify)]
    pub suggestions: serde_json::Value,
}

#[ljos_impl]
impl Source {}

const MAIN: &str = r#"
import QtQuick
import QtQuick.Controls
import Example
Item {
    id: root
    property alias source: s
    property string address: ""
    property alias repeated: rep.count
    property alias listed: list.count
    property string titles: ""
    property string listTitles: ""
    Source { id: s }
    Column {
        id: startColumn
        readonly property var offered: root.source !== null && root.address.length === 0 ? root.source.suggestions : []
        readonly property bool hasItems: offered.length > 0
        Repeater {
            id: rep
            model: startColumn.offered
            delegate: AbstractButton {
                id: suggestion
                required property var modelData
                required property int index
                readonly property bool recent: modelData.kind === "recent"
                text: modelData.title
                contentItem: Text { text: suggestion.modelData.title }
                Component.onCompleted: root.titles += index + ":" + modelData.title + (recent ? "*" : "") + " "
            }
        }
    }
    ListView {
        id: list
        width: 100; height: 100
        model: startColumn.offered
        delegate: Text {
            required property var modelData
            height: 10
            text: modelData.title
            Component.onCompleted: root.listTitles += modelData.title + " "
        }
    }
}
"#;

#[test]
fn native_records_are_each_delegates_model_data() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Main.qml"), MAIN).unwrap();
    let (engine, root) = ljos::App::new("Test")
        .register(|e| e.register_module(ljos::module!("Example" 1.0 => [Source])))
        .qml_dir(dir.path(), "Main")
        .unwrap()
        .build()
        .unwrap();
    let source = engine.read_by_name(root, "source").as_object().unwrap();
    let n = |name| engine.read_by_name(root, name).to_number();
    let text = |name| engine.read_by_name(root, name).to_js_string().to_string();
    let set = |v: serde_json::Value| {
        engine.set(source, Source::SUGGESTIONS, v).unwrap();
        engine.process_deferred_deletes();
    };

    set(serde_json::json!([]));
    assert_eq!(n("repeated"), 0.0);

    set(serde_json::json!([
        { "title": "a", "kind": "recent" },
        { "title": "b", "kind": "suggested" },
    ]));
    assert_eq!(n("repeated"), 2.0);
    assert_eq!(n("listed"), 2.0);
    assert_eq!(text("titles"), "0:a* 1:b ");
    assert_eq!(text("listTitles"), "a b ");

    set(serde_json::json!([{ "title": "c", "kind": "suggested" }]));
    assert_eq!(n("repeated"), 1.0);
    assert_eq!(n("listed"), 1.0);
    assert!(text("titles").ends_with("0:c "), "{}", text("titles"));

    let log: Vec<String> = engine
        .take_log()
        .into_iter()
        .filter(|e| e.level >= LogLevel::Warning)
        .map(|e| e.message)
        .collect();
    assert!(log.is_empty(), "{log:#?}");
}

/// As an application writes it: a read-only `Value` field the type sets
/// itself, on an object made in Rust and handed to QML afterwards.
#[derive(Debug, LjosObject)]
#[ljos(module = "Example", name = "Previews", uncreatable)]
pub struct Previews {
    #[ljos(readonly, notify)]
    suggestions: Value,
}

#[ljos_impl]
impl Previews {}

const LATE: &str = r#"
import QtQuick
import QtQuick.Controls
import Example
Item {
    id: root
    property var source: null
    property string address: ""
    property alias repeated: rep.count
    property alias listed: list.count
    property string titles: ""
    property string listTitles: ""
    Column {
        id: startColumn
        readonly property var offered: root.source !== null && root.address.length === 0 ? root.source.suggestions : []
        Repeater {
            id: rep
            model: startColumn.offered
            delegate: AbstractButton {
                id: suggestion
                required property var modelData
                required property int index
                readonly property bool recent: modelData.kind === "recent"
                text: modelData.title
                contentItem: Text { text: suggestion.modelData.title }
                Component.onCompleted: root.titles += index + ":" + modelData.title + (recent ? "*" : "") + " "
            }
        }
    }
    ListView {
        id: list
        width: 100; height: 100
        model: root.source?.suggestions ?? []
        delegate: Text {
            required property var modelData
            height: 10
            text: modelData.title
            Component.onCompleted: root.listTitles += modelData.title + " "
        }
    }
}
"#;

#[test]
fn records_a_type_sets_itself_are_model_data_too() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Main.qml"), LATE).unwrap();
    let (engine, root) = ljos::App::new("Test")
        .register(|e| e.register_module(ljos::module!("Example" 1.0 => [Previews])))
        .qml_dir(dir.path(), "Main")
        .unwrap()
        .build()
        .unwrap();
    let previews = engine
        .create_native(
            Previews {
                suggestions: Value::Undefined,
            },
            None,
        )
        .unwrap();
    let n = |name| engine.read_by_name(root, name).to_number();
    let text = |name| engine.read_by_name(root, name).to_js_string().to_string();
    let set = |v: serde_json::Value| {
        engine
            .set_internal(previews, Previews::SUGGESTIONS, v.to_value())
            .unwrap();
        engine.process_deferred_deletes();
    };

    set(serde_json::json!([]));
    engine
        .write_by_name(root, "source", Value::Object(previews))
        .unwrap();
    assert_eq!(n("repeated"), 0.0);

    set(serde_json::json!([
        { "url": "http://a", "title": "a", "kind": "recent", "visitedAt": 1_764_000_000_000_i64 },
        { "url": "http://b", "title": "b", "kind": "server" },
    ]));
    assert_eq!(n("repeated"), 2.0);
    assert_eq!(n("listed"), 2.0);
    assert_eq!(text("titles"), "0:a* 1:b ");
    assert_eq!(text("listTitles"), "a b ");

    set(serde_json::json!([{ "url": "http://c", "title": "c", "kind": "server" }]));
    assert_eq!(n("repeated"), 1.0);
    assert_eq!(n("listed"), 1.0);
    assert!(text("titles").ends_with("0:c "), "{}", text("titles"));

    let log: Vec<String> = engine
        .take_log()
        .into_iter()
        .filter(|e| e.level >= LogLevel::Warning)
        .map(|e| e.message)
        .collect();
    assert!(log.is_empty(), "{log:#?}");
}

const EARLY: &str = r#"
import QtQuick
import QtQuick.Controls
Item {
    id: root
    property var source: previews
    property string address: ""
    property bool on: false
    property string titles: ""
    readonly property int repeated: loader.item ? loader.item.repeated : -1
    Loader {
        id: loader
        active: root.on
        sourceComponent: Column {
            id: startColumn
            property alias repeated: rep.count
            readonly property var offered: root.source !== null && root.address.length === 0 ? root.source.suggestions : []
            Repeater {
                id: rep
                model: startColumn.offered
                delegate: AbstractButton {
                    id: suggestion
                    required property var modelData
                    required property int index
                    readonly property bool recent: modelData.kind === "recent"
                    text: modelData.title
                    contentItem: Text { text: suggestion.modelData.title }
                    Component.onCompleted: root.titles += index + ":" + modelData.title + " "
                }
            }
        }
    }
}
"#;

#[test]
fn records_set_before_the_view_exists_are_model_data_too() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Main.qml"), EARLY).unwrap();
    let engine = ljos::engine();
    engine.register_module(ljos::module!("Example" 1.0 => [Previews]));
    let previews = engine
        .create_native(
            Previews {
                suggestions: Value::Undefined,
            },
            None,
        )
        .unwrap();
    let set = |v: serde_json::Value| {
        engine
            .set_internal(previews, Previews::SUGGESTIONS, v.to_value())
            .unwrap();
        engine.process_deferred_deletes();
    };
    set(serde_json::json!([
        { "title": "a", "kind": "recent" },
        { "title": "b", "kind": "server" },
    ]));
    engine.set_context_property(engine.root_context(), "previews", Value::Object(previews));
    let source = ljos::dev::compile_dir_with(dir.path(), &engine).unwrap();
    let root = ljos::create_root(&engine, source, "Main").unwrap();
    let n = |name| engine.read_by_name(root, name).to_number();
    let text = |name| engine.read_by_name(root, name).to_js_string().to_string();

    engine.write_by_name(root, "on", Value::Bool(true)).unwrap();
    assert_eq!(n("repeated"), 2.0);
    assert_eq!(text("titles"), "0:a 1:b ");
    set(serde_json::json!([{ "title": "c", "kind": "server" }]));
    assert_eq!(n("repeated"), 1.0);
    set(serde_json::json!([]));
    assert_eq!(n("repeated"), 0.0);
    engine
        .write_by_name(root, "on", Value::Bool(false))
        .unwrap();
    set(
        serde_json::json!([{ "title": "d", "kind": "server" }, { "title": "e", "kind": "server" }]),
    );
    engine.write_by_name(root, "on", Value::Bool(true)).unwrap();
    assert_eq!(n("repeated"), 2.0);
    assert!(text("titles").ends_with("0:d 1:e "), "{}", text("titles"));

    let log: Vec<String> = engine
        .take_log()
        .into_iter()
        .filter(|e| e.level >= LogLevel::Warning)
        .map(|e| e.message)
        .collect();
    assert!(log.is_empty(), "{log:#?}");
}

const START_PAGE: &str = r#"
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
Rectangle {
    id: root
    width: 400; height: 400
    property var source: null
    property string url: ""
    readonly property string address: /^https?:/.test(url) ? url : ""
    property bool loading: false
    property string titles: ""
    property alias repeated: rep.count
    Rectangle {
        anchors.fill: parent
        visible: root.address.length === 0 && !root.loading
        Column {
            id: startColumn
            readonly property var offered: root.source !== null && root.address.length === 0 ? root.source.suggestions : []
            width: Math.min(parent.width - 48, 420)
            Text { text: startColumn.offered.length > 0 ? "Open a page" : "No preview yet" }
            Repeater {
                id: rep
                model: startColumn.offered
                delegate: AbstractButton {
                    id: suggestion
                    required property var modelData
                    required property int index
                    readonly property bool recent: modelData.kind === "recent"
                    readonly property string when: recent && modelData.visitedAt !== undefined ? String(modelData.visitedAt) : ""
                    objectName: "browserSuggestion-" + index
                    width: parent.width
                    implicitHeight: 44
                    text: modelData.title
                    Accessible.name: modelData.title === modelData.detail ? modelData.url : modelData.title + ", " + modelData.url
                    contentItem: RowLayout {
                        Column {
                            Layout.fillWidth: true
                            Text { text: suggestion.modelData.title }
                            Text { text: suggestion.when.length > 0 ? suggestion.modelData.detail + " · " + suggestion.when : suggestion.modelData.detail }
                        }
                        Button {
                            visible: suggestion.recent
                            Accessible.name: "Remove " + suggestion.modelData.title
                        }
                    }
                    Component.onCompleted: root.titles += index + ":" + modelData.title + " "
                }
            }
        }
    }
}
"#;

#[test]
fn a_start_page_shows_the_records_a_type_offers() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Main.qml"), START_PAGE).unwrap();
    let engine = ljos::engine();
    engine.register_module(ljos::module!("Example" 1.0 => [Previews]));
    let previews = engine
        .create_native(
            Previews {
                suggestions: Value::Undefined,
            },
            None,
        )
        .unwrap();
    let set = |v: serde_json::Value| {
        engine
            .set_internal(previews, Previews::SUGGESTIONS, v.to_value())
            .unwrap();
        engine.process_deferred_deletes();
    };
    // The application's type is a model of its tabs as well.
    engine
        .set_object_model(
            previews,
            Some(std::rc::Rc::new(ljos_engine::ObjectRows::default())),
        )
        .unwrap();
    set(serde_json::json!([]));
    let source = ljos::dev::compile_dir_with(dir.path(), &engine).unwrap();
    let root = ljos::create_root(&engine, source, "Main").unwrap();
    let n = |name| engine.read_by_name(root, name).to_number();
    let text = |name| engine.read_by_name(root, name).to_js_string().to_string();
    let w = |name: &str, v: Value| engine.write_by_name(root, name, v).unwrap();

    w("source", Value::Object(previews));
    w("loading", Value::Bool(true));
    let two = serde_json::json!([
        { "url": "http://localhost:3000", "label": "vite", "kind": "server", "title": "vite", "detail": "localhost:3000" },
        { "url": "http://localhost:4000/a", "label": "", "kind": "recent", "title": "A", "detail": "localhost:4000/a", "visitedAt": 1_764_000_000_000_i64 },
    ]);
    set(two.clone());
    w("loading", Value::Bool(false));
    assert_eq!(n("repeated"), 2.0);
    assert_eq!(text("titles"), "0:vite 1:A ");

    w("url", Value::from("http://localhost:3000"));
    assert_eq!(n("repeated"), 0.0);
    set(serde_json::json!([two[1].clone()]));
    w("url", Value::from(""));
    assert_eq!(n("repeated"), 1.0);
    set(two);
    assert_eq!(n("repeated"), 2.0);
    set(serde_json::json!([]));
    assert_eq!(n("repeated"), 0.0);

    let log: Vec<String> = engine
        .take_log()
        .into_iter()
        .filter(|e| e.level >= LogLevel::Warning)
        .map(|e| e.message)
        .collect();
    assert!(log.is_empty(), "{log:#?}");
}

const LOADS_THE_START_PAGE: &str = r#"
import QtQuick
import Ljos.Blocks
Item {
    width: 400; height: 400
    property alias loader: l
    ShellLoader { id: l; anchors.fill: parent; source: "Shell"; fallback: "Fallback" }
}
"#;

#[test]
fn a_shell_showing_the_records_a_type_offers_is_not_a_fault() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Main.qml"), LOADS_THE_START_PAGE).unwrap();
    std::fs::write(
        dir.path().join("Shell.qml"),
        START_PAGE.replace(
            "property var source: null",
            "objectName: \"shell\"\n    property var source: previews",
        ),
    )
    .unwrap();
    std::fs::write(
        dir.path().join("Fallback.qml"),
        "import QtQuick\nItem { objectName: \"fallback\" }\n",
    )
    .unwrap();
    let engine = ljos::engine();
    engine.register_module(ljos::module!("Example" 1.0 => [Previews]));
    let previews = engine
        .create_native(
            Previews {
                suggestions: Value::Undefined,
            },
            None,
        )
        .unwrap();
    engine
        .set_object_model(
            previews,
            Some(std::rc::Rc::new(ljos_engine::ObjectRows::default())),
        )
        .unwrap();
    let set = |v: serde_json::Value| {
        engine
            .set_internal(previews, Previews::SUGGESTIONS, v.to_value())
            .unwrap();
        engine.deliver_faults();
        engine.process_deferred_deletes();
    };
    set(serde_json::json!([]));
    engine.set_context_property(engine.root_context(), "previews", Value::Object(previews));
    let source = ljos::dev::compile_dir_with(dir.path(), &engine).unwrap();
    let root = ljos::create_root(&engine, source, "Main").unwrap();
    engine.deliver_faults();
    engine.process_deferred_deletes();
    let loader = engine.read_by_name(root, "loader").as_object().unwrap();
    let shown = || {
        let item = engine.read_by_name(loader, "item").as_object().unwrap();
        engine
            .read_by_name(item, "objectName")
            .to_js_string()
            .to_string()
    };
    assert_eq!(shown(), "shell");
    let two = serde_json::json!([
        { "url": "http://localhost:3000", "label": "vite", "kind": "server", "title": "vite", "detail": "localhost:3000" },
        { "url": "http://localhost:4000/a", "label": "", "kind": "recent", "title": "A", "detail": "localhost:4000/a", "visitedAt": 1_764_000_000_000_i64 },
    ]);
    set(two.clone());
    assert_eq!(shown(), "shell");
    let item = engine.read_by_name(loader, "item").as_object().unwrap();
    assert_eq!(engine.read_by_name(item, "repeated").to_number(), 2.0);
    set(serde_json::json!([two[0].clone()]));
    assert_eq!(engine.read_by_name(item, "repeated").to_number(), 1.0);
    assert_eq!(shown(), "shell");

    let log: Vec<String> = engine
        .take_log()
        .into_iter()
        .filter(|e| e.level >= LogLevel::Warning)
        .map(|e| e.message)
        .collect();
    assert!(log.is_empty(), "{log:#?}");
    assert!(engine.faults().is_empty(), "{:#?}", engine.faults());
}
