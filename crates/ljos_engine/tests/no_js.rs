//! The engine without its JS engine (features/tooling/no-js-engine.feature).
//!
//! These run in both builds. With `js`, they show that the typed app behaves
//! the same either way. Without it, they also show that QML only QuickJS can
//! run is refused at load with the reason, never dropped.

#[path = "it/support/mod.rs"]
mod support;

use ljos_engine::{NEEDS_JS, Value};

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

/// An engine that loads as a build without `js` does: in that build
/// already, and with QuickJS linked, kept off (`Engine::set_without_js`).
fn without_js() -> support::Harness {
    let h = support::engine();
    h.engine
        .set_without_js()
        .expect("nothing has started QuickJS yet");
    h
}

/// A regular expression is a JS object that no lower tier models. Its
/// binding stays a QuickJS function.
const NEEDS_QUICKJS: &str = r#"
import QtQuick

Item {
    width: 10
    visible: /^a+$/.test("aaa")
}
"#;

#[test]
fn a_binding_only_quickjs_can_run_is_refused_with_the_reason() {
    let h = without_js();
    h.files(&[("Main", NEEDS_QUICKJS)]);
    let err = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect_err("a binding only QuickJS runs cannot load without it");
    let text = err.to_string();
    assert!(text.contains(NEEDS_JS), "{text}");
    // The file and the binding's line, so the author can find it.
    assert!(text.contains("Main"), "{text}");
    assert!(text.contains(":6:"), "{text}");
    assert!(!h.engine.js_started());
}

#[test]
fn nothing_of_the_refused_file_is_left_half_made() {
    let h = without_js();
    h.files(&[("Main", NEEDS_QUICKJS)]);
    assert!(h.engine.create_from_url("Main", None, Vec::new()).is_err());
    assert_eq!(h.engine.object_count(), 0);
}

/// A handler with a regular expression in it: no lower tier runs it.
const HANDLER_NEEDS_QUICKJS: &str = r#"
import QtQuick

Item {
    width: 10
    Component.onCompleted: width = /^a+$/.test("aaa") ? 1 : 2
}
"#;

#[test]
fn a_handler_only_quickjs_can_run_is_refused_and_named() {
    let h = without_js();
    h.files(&[("Main", HANDLER_NEEDS_QUICKJS)]);
    let err = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect_err("a handler only QuickJS runs cannot load without it");
    let text = err.to_string();
    assert!(text.contains(NEEDS_JS), "{text}");
    assert!(
        text.contains("signal handler (Component.onCompleted)"),
        "{text}"
    );
    assert!(text.contains(":6:"), "{text}");
    assert_eq!(h.engine.object_count(), 0);
}

/// `Qt.Nonesuch` is `undefined` to a script. The compiler has a program for
/// the read, which stops there.
#[test]
fn a_binding_whose_program_only_ever_stops_is_refused() {
    let h = without_js();
    h.files(&[(
        "Main",
        "import QtQuick\nItem {\n    visible: Qt.Nonesuch === undefined\n}\n",
    )]);
    let err = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect_err("nothing runs a key `Qt` does not have");
    let text = err.to_string();
    assert!(text.contains(NEEDS_JS), "{text}");
    assert!(text.contains(":3:"), "{text}");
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
    assert!(text.contains(NEEDS_JS), "{text}");
    assert!(text.contains("script \"logic.js\""), "{text}");
    // Why compiled code did not stand in for it, so a build whose code is
    // there but does not match is told apart from one with none.
    assert!(text.contains("no compiled code is registered"), "{text}");
    assert_eq!(h.engine.object_count(), 0);
}

/// Main, which imports a script, compiled; and an engine that has it.
#[cfg(not(feature = "js"))]
fn scripted() -> (support::Harness, ljos_ir::CompiledFile) {
    use ljos_compiler::{Project, compile_file};
    use ljos_engine::MapSource;
    use ljos_front::QtTypeOracle;

    let mut project = Project::new(QtTypeOracle);
    project.add_script("logic.js", "function twice(x) { return x * 2 }\n");
    project.add(
        "Main",
        "import QtQuick\nimport \"logic.js\" as Logic\n\nItem { width: Logic.twice(5) }\n",
    );
    let compiled = compile_file(&project, "Main").expect("Main compiles");
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics);
    let ir = compiled.file.clone();
    let mut source = MapSource::new();
    source.insert("Main", compiled.file);
    let h = support::engine();
    h.engine.set_component_source(source);
    (h, ir)
}

/// Compiled code for a file whose content key is `content`, with `exprs`
/// expressions, none of them compiled, and the scripts `scripts`.
#[cfg(not(feature = "js"))]
fn code_for(
    content: [u8; 32],
    exprs: usize,
    scripts: &[&str],
) -> &'static [&'static ljos_engine::aot::File] {
    let scripts: Vec<&'static str> = scripts
        .iter()
        .map(|s| &*Box::leak(String::from(*s).into_boxed_str()))
        .collect();
    let file: &'static ljos_engine::aot::File = Box::leak(Box::new(ljos_engine::aot::File {
        name: "Main.qml",
        content,
        context: "Main",
        texts: &[],
        props: &[],
        signals: &[],
        methods: &[],
        exprs: Box::leak(vec![None; exprs].into_boxed_slice()),
        scripts: Box::leak(scripts.into_boxed_slice()),
    }));
    Box::leak(Box::new([file]))
}

/// The refusal of Main, and that nothing of it was made.
#[cfg(not(feature = "js"))]
fn refusal(h: &support::Harness) -> String {
    let err = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect_err("Main cannot load without QuickJS or its script's code");
    assert_eq!(h.engine.object_count(), 0);
    let text = err.to_string();
    assert!(text.contains("script \"logic.js\""), "{text}");
    text
}

/// Each reason compiled code did not stand in for a script is told apart:
/// a build whose code is there but does not match (the Xtensa content
/// keys that came out wrong) reads differently from one with none.
#[cfg(not(feature = "js"))]
#[test]
fn compiled_code_turned_off_is_named_as_the_reason() {
    let (h, ir) = scripted();
    let key = ir.scripts[0].key.as_str();
    h.engine
        .register_compiled(code_for(
            ljos_ir::aot::content_key(&ir),
            ir.exprs.len(),
            &[key],
        ))
        .unwrap();
    h.engine.set_aot(false);
    let text = refusal(&h);
    assert!(text.contains("compiled code is turned off"), "{text}");
}

#[cfg(not(feature = "js"))]
#[test]
fn compiled_code_made_from_other_files_is_named_with_the_files_content_key() {
    let (h, ir) = scripted();
    let key = ir.scripts[0].key.as_str();
    h.engine
        .register_compiled(code_for([7; 32], ir.exprs.len(), &[key]))
        .unwrap();
    let text = refusal(&h);
    let content = ljos_ir::aot::content_key(&ir);
    let short: String = content[..4].iter().map(|b| format!("{b:02x}")).collect();
    assert!(
        text.contains(&format!(
            "none of the 1 compiled files registered was made from this file as it \
             loaded (content key {short}…)"
        )),
        "{text}"
    );
}

/// A pack and code from two builds whose only difference is the script's
/// body: stripped, the files hold the same text, and the code of the other
/// build is still refused as made from another file, never run for this one.
#[cfg(not(feature = "js"))]
#[test]
fn compiled_code_of_another_script_body_is_refused_for_a_stripped_file() {
    use ljos_compiler::{Project, compile_file};
    use ljos_engine::MapSource;
    use ljos_front::QtTypeOracle;

    let stripped = |body: &str| {
        let mut project = Project::new(QtTypeOracle);
        project.add_script("logic.js", body);
        project.add(
            "Main",
            "import QtQuick\nimport \"logic.js\" as Logic\n\nItem { width: Logic.twice(5) }\n",
        );
        let compiled = compile_file(&project, "Main").expect("Main compiles");
        assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics);
        let mut file = compiled.file;
        file.strip_script_text();
        file
    };
    let shipped = stripped("function twice(x) { return x * 2 }\n");
    let older = stripped("function twice(x) { return x * 3 }\n");
    assert_eq!(shipped.scripts, older.scripts);
    let key = shipped.scripts[0].key.clone();

    let mut source = MapSource::new();
    source.insert("Main", shipped.clone());
    let h = support::engine();
    h.engine.set_component_source(source);
    h.engine
        .register_compiled(code_for(
            ljos_ir::aot::content_key(&older),
            older.exprs.len(),
            &[key.as_str()],
        ))
        .unwrap();
    let text = refusal(&h);
    let content = ljos_ir::aot::content_key(&shipped);
    let short: String = content[..4].iter().map(|b| format!("{b:02x}")).collect();
    assert!(
        text.contains(&format!(
            "none of the 1 compiled files registered was made from this file as it \
             loaded (content key {short}…)"
        )),
        "{text}"
    );
}

#[cfg(not(feature = "js"))]
#[test]
fn compiled_code_with_another_count_of_expressions_is_named_with_both_counts() {
    let (h, ir) = scripted();
    let key = ir.scripts[0].key.as_str();
    let n = ir.exprs.len();
    h.engine
        .register_compiled(code_for(ljos_ir::aot::content_key(&ir), n + 1, &[key]))
        .unwrap();
    let text = refusal(&h);
    assert!(
        text.contains(&format!(
            "its compiled code has {} expressions, the file {n}",
            n + 1
        )),
        "{text}"
    );
}

#[cfg(not(feature = "js"))]
#[test]
fn compiled_code_that_left_the_script_out_says_so() {
    let (h, ir) = scripted();
    h.engine
        .register_compiled(code_for(
            ljos_ir::aot::content_key(&ir),
            ir.exprs.len(),
            &[],
        ))
        .unwrap();
    let text = refusal(&h);
    assert!(
        text.contains("its compiled code left the script out"),
        "{text}"
    );
}

/// A refused file leaves nothing on record that ran without compiled code,
/// so code given after the refusal is taken, and the next load finds the
/// script in it: the "registered after the file first ran" case needs a file
/// that loaded, and registration refuses that order itself.
#[cfg(not(feature = "js"))]
#[test]
fn compiled_code_given_after_a_refusal_is_taken_and_has_the_script_next_time() {
    let (h, ir) = scripted();
    let key = ir.scripts[0].key.as_str();
    let first = refusal(&h);
    assert!(first.contains("no compiled code is registered"), "{first}");
    h.engine
        .register_compiled(code_for(
            ljos_ir::aot::content_key(&ir),
            ir.exprs.len(),
            &[key],
        ))
        .expect("the refused file did not stay loaded");
    // The code here has no expressions of its own, so the load now stops
    // at the binding that calls the script, past the script itself.
    let text = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect_err("the binding has no code of its own")
        .to_string();
    assert!(!text.contains("script \"logic.js\""), "{text}");
    assert!(
        text.contains("binding, which the compiler lowered to neither"),
        "{text}"
    );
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

/// Records on their way to a value type, with no JS engine to ask either.
/// What Qt 6.11 makes of the same objects is in
/// features/language/objects-to-value-types.feature.
const TO_VALUE_TYPES: &str = r#"
import QtQuick

Item {
    property var data: ({x: 3, y: "4", other: 9})
    property var sides: ({height: true})
    property var shades: ({r: 1, a: 0.5})
    property var letters: ({weight: 300, pixelSize: 20, bold: true, features: {liga: 0}, variableAxes: 5})
    property point spot: data
    property size extent: sides
    property rect area: data
    property vector2d two: data
    property vector3d three: data
    property vector4d four: data
    property quaternion turn: data
    property color tint: shades
    property font face: letters
}
"#;

#[test]
fn an_object_gives_a_value_type_its_members() {
    let h = support::engine();
    let root = h.load(TO_VALUE_TYPES);
    for (prop, want) in [
        ("spot", "QPointF(3, 4)"),
        // A member the object has not is as the type has it.
        ("extent", "QSizeF(-1, 1)"),
        ("area", "QRectF(3, 4, 0, 0)"),
        ("two", "QVector2D(3, 4)"),
        ("three", "QVector3D(3, 4, 0)"),
        ("four", "QVector4D(3, 4, 0, 0)"),
        ("turn", "QQuaternion(1, 3, 4, 0)"),
        ("tint", "#80ff0000"),
    ] {
        assert_eq!(h.get(root, prop).to_js_string().as_str(), want, "{prop}");
    }
    let Value::Font(face) = h.get(root, "face") else {
        panic!("{:?}", h.get(root, "face"));
    };
    assert_eq!((face.pixel_size, face.weight), (20, 300));
    assert_eq!(face.features().get("liga"), Some(&0.into()));
    assert_eq!(face.variable_axes(), &Value::Undefined);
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
        format!("{gizmo}import \"logic.js\" as Logic\n\nItem {{ SceneGizmo {{ }} }}\n"),
    );
    project.add("Main", format!("{gizmo}\nItem {{ SceneGizmo {{ }} }}\n"));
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
    assert!(err.to_string().contains(NEEDS_JS), "{err}");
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
fn a_fully_typed_app_runs_the_same_with_quickjs_kept_off() {
    let h = without_js();
    let root = h.load(TYPED);
    assert_eq!(h.num(root, "height"), 20.0);
    h.set(root, "width", Value::from(5.0));
    assert_eq!(h.num(root, "height"), 10.0);
    assert!(!h.engine.js_started());
}

/// What a whole number is as text with no script to say whether it has it
/// as an int or a double, each expression a string property's binding and a
/// handler's write (features/language/number-as-string-property.feature).
const WHOLE_NUMBERS: &[(&str, &str)] = &[
    ("d", "1e+06"),
    ("d + 0", "1e+06"),
    ("d * 2", "2e+06"),
    ("-d", "-1e+06"),
    ("i > 0 ? d : i", "1e+06"),
    ("Math.max(d, 1)", "1e+06"),
    ("at.x + 0", "1e+06"),
    ("root.d + 0", "1e+06"),
    ("same(d)", "1e+06"),
    ("big()", "1e+06"),
    ("i", "1000000"),
    ("i + 0", "1000000"),
    ("i + i", "2000000"),
    ("-i", "-1000000"),
    ("Math.max(i, 1)", "1000000"),
    ("root.i + 0", "1000000"),
    ("name.length * 250000", "1000000"),
    ("font.weight * 2500", "1000000"),
    ("same(i)", "1000000"),
    ("count()", "1000000"),
];

#[test]
fn a_whole_number_is_the_text_of_what_it_was_read_as_without_quickjs() {
    let mut wrong = Vec::new();
    for (expression, text) in WHOLE_NUMBERS {
        let h = without_js();
        let source = format!(
            "import QtQuick\n\
             Item {{\n\
               id: root\n\
               property real d: 1000000\n\
               property int i: 1000000\n\
               property point at: Qt.point(1000000, 0)\n\
               property font font\n\
               font.weight: 400\n\
               property string name: \"four\"\n\
               property bool go: false\n\
               function same(n) {{ return n }}\n\
               function big() {{ return d }}\n\
               function count() {{ return i }}\n\
               property string bound: {expression}\n\
               property string written\n\
               onGoChanged: written = {expression}\n\
             }}\n"
        );
        h.files(&[("Main", &source)]);
        let root = match h.engine.create_from_url("Main", None, Vec::new()) {
            Ok(root) => root,
            Err(refused) => {
                wrong.push(format!("{expression}: {refused}"));
                continue;
            }
        };
        h.set(root, "go", Value::Bool(true));
        for place in ["bound", "written"] {
            let got = h.get(root, place);
            if got != Value::from(*text) {
                wrong.push(format!("{place}: {expression} is {got:?}, not {text}"));
            }
        }
        wrong.extend(h.warnings());
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[cfg(feature = "js")]
#[test]
fn quickjs_once_started_cannot_be_kept_off() {
    let h = support::engine();
    h.engine.eval_js("1 + 1").unwrap();
    assert!(h.engine.set_without_js().is_err());
    assert!(!h.engine.without_js());
}

/// The calendar the clock reads with no JS engine: the zone the host pins,
/// and the date a script's `Date` gives for it.
#[test]
fn the_local_time_is_read_in_the_pinned_zone_without_quickjs() {
    let h = without_js();
    // 2026-12-31T18:29:58Z, a Thursday; 23:59:58 at UTC+05:30.
    let at = 1_798_741_798_000.0;
    h.engine.set_utc_offset(Some(5 * 3600 + 30 * 60));
    let t = h.engine.local_time(at);
    assert_eq!(
        (
            t.year,
            t.month,
            t.day,
            t.hours,
            t.minutes,
            t.seconds,
            t.day_of_week
        ),
        (2026.0, 11.0, 31.0, 23.0, 59.0, 58.0, 4.0)
    );
    let t = h.engine.local_time(at + 2_000.0);
    assert_eq!(
        (
            t.year,
            t.month,
            t.day,
            t.hours,
            t.minutes,
            t.seconds,
            t.day_of_week
        ),
        (2027.0, 0.0, 1.0, 0.0, 0.0, 0.0, 5.0)
    );
    h.engine.set_wall_clock_origin(Some(at));
    assert_eq!(h.engine.wall_ms(), at);
    assert!(!h.engine.js_started());
}

#[test]
fn a_value_stays_sixteen_bytes() {
    assert_eq!(std::mem::size_of::<Value>(), 16);
}

/// Compiled code hands an object literal over as a record, and what it
/// gives a made object is read from that, with no JS object to ask.
#[test]
fn a_record_gives_a_made_object_its_properties() {
    use ljos_engine::aot::{Frame, Stop, make};

    fn makes(f: &Frame<'_>) -> Result<Value, Stop> {
        let root = f.param(0)?;
        let made = f.get(&root, "box")?;
        let at = make::record([("x", Value::Real(1.0)), ("y", Value::Real(2.0))]);
        let given = make::record([("n", Value::Real(5.0)), ("at", at)]);
        f.call(&made, "createObject", &[root, given], false)?;
        Ok(Value::Undefined)
    }

    const MAKES: &str = r#"
import QtQuick

Item {
    id: root
    property Component box: Component { Item { objectName: "made"; property int n: 1; property point at } }
    function make() { root.box.createObject(root, { n: 5, at: { x: 1, y: 2 } }) }
}
"#;
    let h = without_js();
    h.files(&[("Main", MAKES)]);
    let file = h.engine.component_source().unwrap().load("Main").unwrap();
    let exprs: Vec<Option<ljos_engine::aot::Code>> = (file.exprs.iter())
        .map(|b| (b.span.line == 7).then_some(makes as ljos_engine::aot::Code))
        .collect();
    let compiled: &'static ljos_engine::aot::File = Box::leak(Box::new(ljos_engine::aot::File {
        name: "Main.qml",
        content: ljos_ir::aot::content_key(&file),
        context: "Main",
        texts: &[],
        props: &[],
        signals: &[],
        methods: &[],
        exprs: Box::leak(exprs.into_boxed_slice()),
        scripts: &[],
    }));
    h.engine
        .register_compiled(Box::leak(Box::new([compiled])))
        .unwrap();
    let root = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect("Main.qml creates");
    h.engine.invoke_by_name(root, "make", &[]).unwrap();
    let made = h.find(root, "made");
    assert_eq!(h.num(made, "n"), 5.0, "{:?}", h.warnings());
    assert_eq!(h.get(made, "at"), Value::point(1.0, 2.0));
}
