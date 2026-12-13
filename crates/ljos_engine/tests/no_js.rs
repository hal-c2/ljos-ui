//! The engine without its JS engine (features/tooling/no-js-engine.feature).
//!
//! These run in both builds. With `js`, they show that the typed app behaves
//! the same either way. Without it, they also show that QML only QuickJS can
//! run is refused at load with the reason, never dropped.

#[path = "it/support/mod.rs"]
mod support;

use ljos_engine::Value;

/// Each binding here lowers to tier 0, so no build needs a JS engine for it.
const TYPED: &str = r#"
import QtQuick

Item {
    width: 10
    height: width * 2
    Rectangle {
        objectName: "inner"
        width: parent.width + 1
        visible: parent.height > 15
    }
}
"#;

#[test]
fn a_fully_typed_app_runs_and_its_bindings_follow_their_inputs() {
    let h = support::engine();
    let root = h.load(TYPED);
    assert_eq!(h.num(root, "height"), 20.0);
    let inner = h.find(root, "inner");
    assert_eq!(h.num(inner, "width"), 11.0);
    assert_eq!(h.get(inner, "visible"), Value::Bool(true));

    h.set(root, "width", Value::from(5.0));
    assert_eq!(h.num(root, "height"), 10.0);
    assert_eq!(h.num(inner, "width"), 6.0);
    assert_eq!(h.get(inner, "visible"), Value::Bool(false));
}

/// A regular expression is a JS object that no lower tier models. Its
/// binding stays a QuickJS function.
#[cfg(not(feature = "js"))]
const NEEDS_QUICKJS: &str = r#"
import QtQuick

Item {
    width: 10
    visible: /^a+$/.test("aaa")
}
"#;

#[cfg(not(feature = "js"))]
#[test]
fn a_binding_only_quickjs_can_run_is_refused_with_the_reason() {
    let h = support::engine();
    h.files(&[("Main", NEEDS_QUICKJS)]);
    let err = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect_err("a binding only QuickJS runs cannot load without it");
    let text = err.to_string();
    assert!(text.contains("needs the `js` feature"), "{text}");
    // The file and the binding's line, so the author can find it.
    assert!(text.contains("Main"), "{text}");
    assert!(text.contains(":6:"), "{text}");
}

#[cfg(not(feature = "js"))]
#[test]
fn nothing_of_the_refused_file_is_left_half_made() {
    let h = support::engine();
    h.files(&[("Main", NEEDS_QUICKJS)]);
    assert!(h.engine.create_from_url("Main", None, Vec::new()).is_err());
    assert_eq!(h.engine.object_count(), 0);
}

/// A handler with a regular expression in it: no lower tier runs it.
#[cfg(not(feature = "js"))]
const HANDLER_NEEDS_QUICKJS: &str = r#"
import QtQuick

Item {
    width: 10
    Component.onCompleted: width = /^a+$/.test("aaa") ? 1 : 2
}
"#;

#[cfg(not(feature = "js"))]
#[test]
fn a_handler_only_quickjs_can_run_is_refused_and_named() {
    let h = support::engine();
    h.files(&[("Main", HANDLER_NEEDS_QUICKJS)]);
    let err = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect_err("a handler only QuickJS runs cannot load without it");
    let text = err.to_string();
    assert!(text.contains("needs the `js` feature"), "{text}");
    assert!(
        text.contains("signal handler (Component.onCompleted)"),
        "{text}"
    );
    assert!(text.contains(":6:"), "{text}");
    assert_eq!(h.engine.object_count(), 0);
}

/// A file that imports a script file by path needs QuickJS to run it,
/// whatever its bindings lower to.
#[cfg(not(feature = "js"))]
#[test]
fn a_file_that_imports_a_script_is_refused_and_names_the_script() {
    use ljos_compiler::{Project, compile_file};
    use ljos_engine::MapSource;
    use ljos_front::QtTypeOracle;

    let mut project = Project::new(QtTypeOracle);
    project.add_script("logic.js", "function twice(x) { return x * 2 }\n");
    project.add(
        "Main",
        "import QtQuick\nimport \"logic.js\" as Logic\n\nItem { width: 10 }\n",
    );
    let compiled = compile_file(&project, "Main").expect("Main compiles");
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics);
    let mut source = MapSource::new();
    source.insert("Main", compiled.file);

    let h = support::engine();
    h.engine.set_component_source(source);
    let err = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect_err("a file that imports a script cannot load without QuickJS");
    let text = err.to_string();
    assert!(text.contains("needs the `js` feature"), "{text}");
    assert!(text.contains("script \"logic.js\""), "{text}");
    assert_eq!(h.engine.object_count(), 0);
}

/// An object literal is a record either way; a binding reads its fields,
/// nested ones too, with no JS engine to ask.
const RECORD: &str = r#"
import QtQuick

Item {
    property var data: ({a: 3, b: {c: 4}, a: 5})
    property int last: data.a
    property int nested: data.b.c
    property var missing: data.zz
    property int indexed: data["b"]["c"] + 1
}
"#;

#[test]
fn a_binding_reads_the_fields_of_an_object_literal() {
    let h = support::engine();
    let root = h.load(RECORD);
    // The last of two fields of one name is the one an object keeps.
    assert_eq!(h.num(root, "last"), 5.0);
    assert_eq!(h.num(root, "nested"), 4.0);
    assert_eq!(h.get(root, "missing"), Value::Undefined);
    assert_eq!(h.num(root, "indexed"), 5.0);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// What a file that is refused stood in for is not on record, and its
/// warning is still said for the first file that loads with it.
#[cfg(not(feature = "js"))]
#[test]
fn a_refused_file_leaves_no_stand_in_behind() {
    use ljos_compiler::{Project, compile_file};
    use ljos_engine::MapSource;
    use ljos_front::QtTypeOracle;

    let mut project = Project::new(QtTypeOracle);
    project.add_script("logic.js", "function twice(x) { return x * 2 }\n");
    let gizmo = "import QtQuick\nimport QtQuick3D.Helpers\n";
    project.add(
        "Refused",
        &format!("{gizmo}import \"logic.js\" as Logic\n\nItem {{ SceneGizmo {{ }} }}\n"),
    );
    project.add("Main", &format!("{gizmo}\nItem {{ SceneGizmo {{ }} }}\n"));
    let mut source = MapSource::new();
    for key in ["Refused", "Main"] {
        let compiled = compile_file(&project, key).expect("compiles");
        assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics);
        source.insert(key, compiled.file);
    }

    let h = support::engine();
    h.engine.set_component_source(source);
    assert!(
        h.engine
            .create_from_url("Refused", None, Vec::new())
            .is_err()
    );
    assert!(h.engine.stood_in_modules().is_empty());
    let refused = h.warnings();
    assert!(
        !refused.iter().any(|w| w.contains("SceneGizmo")),
        "{refused:?}"
    );

    h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    assert_eq!(h.engine.stood_in_modules(), ["QtQuick3D.Helpers"]);
    let loaded = h.warnings();
    assert!(
        loaded
            .iter()
            .any(|w| w.contains("Main") && w.contains("SceneGizmo")),
        "{loaded:?}"
    );
}

/// The same for a library file a type of the application is.
#[cfg(not(feature = "js"))]
#[test]
fn a_refused_library_file_leaves_no_stand_in_behind() {
    use ljos_compiler::{Project, compile_file};
    use ljos_engine::MapSource;
    use ljos_front::QtTypeOracle;

    let mut project = Project::new(QtTypeOracle);
    project.add(
        "Lib/Gizmo",
        "import QtQuick\nimport QtQuick3D.Helpers\nItem {\n  visible: /^a+$/.test(\"aaa\")\n  SceneGizmo { }\n}\n",
    );
    project.add_type("Kit", "Gizmo", "Lib/Gizmo");
    project.add(
        "Uses",
        "import QtQuick\nimport Kit\nItem {\n  Gizmo { }\n}\n",
    );
    project.add(
        "Main",
        "import QtQuick\nimport QtQuick3D.Helpers\nItem {\n  SceneGizmo { }\n}\n",
    );
    let compiled = |key: &str| {
        let c = compile_file(&project, key).unwrap_or_else(|d| panic!("{d:?}"));
        assert!(!c.has_errors(), "{key}: {:?}", c.diagnostics);
        c.file
    };
    let mut library = MapSource::new();
    library.insert("Lib/Gizmo", compiled("Lib/Gizmo"));
    let mut app = MapSource::new();
    app.insert("Uses", compiled("Uses"));
    app.insert("Main", compiled("Main"));

    let h = support::engine();
    h.engine.add_component_library(library);
    h.engine.set_component_source(app);
    let err = h
        .engine
        .create_from_url("Uses", None, Vec::new())
        .expect_err("a library file with a binding only QuickJS runs cannot load without it");
    assert!(err.to_string().contains("needs the `js` feature"), "{err}");
    let refused = h.warnings();
    assert!(
        !refused.iter().any(|w| w.contains("SceneGizmo")),
        "{refused:?}"
    );

    h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    assert_eq!(h.engine.stood_in_modules(), ["QtQuick3D.Helpers"]);
    let loaded = h.warnings();
    assert!(
        loaded
            .iter()
            .any(|w| w.contains("Main") && w.contains("SceneGizmo")),
        "{loaded:?}"
    );
}

#[test]
fn a_value_stays_sixteen_bytes() {
    assert_eq!(std::mem::size_of::<Value>(), 16);
}
