//! What a script makes while the program runs: `Qt.createComponent`,
//! `Qt.createQmlObject` and the initial properties of `createObject`.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use ljos_compiler::{Project, Severity, compile_text};
use ljos_engine::{
    ComponentText, ComponentTextCompiler, ComponentTextError, Cx, EngineError, LjosObject,
    Placement, QtObject, Request, SignalIndex, Value, ljos_impl,
};
use ljos_front::QtTypeOracle;
use support::{Harness, engine};

const TAG: &str = r#"import QtQuick
Item {
    objectName: "tag"
    property int n: 1
    property string label: "own"
    property Item other: null
}
"#;

const MAKER: &str = r#"import QtQuick
Item {
    id: root
    property int base: 5
    property var comp: null
    property var kid: null
    property string caught: ""
    property var errors: []
    function load(url) { comp = Qt.createComponent(url) }
    function make(props) { kid = comp.createObject(root, props) }
    function follow() { kid = comp.createObject(root, { n: Qt.binding(() => root.base * 2) }) }
    function text(t, where) {
        try {
            kid = where === undefined ? Qt.createQmlObject(t, root) : Qt.createQmlObject(t, root, where)
        } catch (e) {
            caught = e.name + ": " + e.message
            errors = e.qmlErrors || []
        }
    }
    function resolved(url) { return Qt.resolvedUrl(url) }
}
"#;

const FILES: &[(&str, &str)] = &[
    ("Tag", TAG),
    ("sub/Tag", "import QtQuick\nItem { property int n: 2 }\n"),
    ("Main", MAKER),
];

fn made() -> (Harness, ljos_engine::ObjectId) {
    let h = engine();
    h.files(FILES);
    let root = h.engine.create_from_url("Main", None, vec![]).unwrap();
    (h, root)
}

/// What a development host installs: the compiler, over the same files.
fn compiler() -> ComponentTextCompiler {
    let mut project = Project::new(QtTypeOracle);
    for (key, source) in FILES {
        project.add(key, *source);
    }
    let project = RefCell::new(project);
    Rc::new(move |text: ComponentText<'_>| {
        let errors = |d: &[ljos_compiler::Diagnostic]| {
            d.iter()
                .filter(|d| d.severity == Severity::Error)
                .map(|d| ComponentTextError {
                    line: d.span.line,
                    column: d.span.column,
                    message: d.message.clone(),
                })
                .collect::<Vec<_>>()
        };
        match compile_text(&mut project.borrow_mut(), text.key, text.text) {
            Ok(c) if !c.has_errors() => Ok(c.file),
            Ok(c) => Err(errors(&c.diagnostics)),
            Err(d) => Err(errors(&d)),
        }
    })
}

fn string(h: &Harness, obj: ljos_engine::ObjectId, prop: &str) -> String {
    h.get(obj, prop).to_js_string().to_string()
}

fn object(h: &Harness, obj: ljos_engine::ObjectId, prop: &str) -> ljos_engine::ObjectId {
    h.get(obj, prop)
        .as_object()
        .unwrap_or_else(|| panic!("{prop} holds no object"))
}

fn call(h: &Harness, obj: ljos_engine::ObjectId, method: &str, args: &[&str]) -> Value {
    let args: Vec<Value> = args.iter().map(|a| Value::String((*a).into())).collect();
    h.engine.invoke_by_name(obj, method, &args).unwrap()
}

#[test]
fn a_component_made_from_a_file_is_ready_and_makes_objects() {
    let (h, root) = made();
    call(&h, root, "load", &["Tag.qml"]);
    let comp = object(&h, root, "comp");
    assert_eq!(h.num(comp, "status"), 1.0);
    assert_eq!(string(&h, comp, "url"), "file:///Tag.qml");
    assert_eq!(
        h.engine.invoke_by_name(comp, "errorString", &[]).unwrap(),
        Value::String("".into())
    );
    h.engine.invoke_by_name(root, "make", &[]).unwrap();
    let kid = object(&h, root, "kid");
    assert_eq!(h.num(kid, "n"), 1.0);
    assert_eq!(h.engine.children(root), vec![kid]);
    assert!(h.warnings().is_empty());
}

#[test]
fn a_file_that_is_not_there_is_an_error_component() {
    let (h, root) = made();
    call(&h, root, "load", &["Nope.qml"]);
    let comp = object(&h, root, "comp");
    assert_eq!(h.num(comp, "status"), 3.0);
    assert_eq!(
        h.engine.invoke_by_name(comp, "errorString", &[]).unwrap(),
        Value::String("file:///Nope.qml: No such file or directory\n".into())
    );
    h.engine.invoke_by_name(root, "make", &[]).unwrap();
    assert_eq!(h.get(root, "kid"), Value::Null);
    assert_eq!(h.warnings(), vec!["QQmlComponent: Component is not ready"]);
}

#[test]
fn an_address_is_read_from_the_file_whose_script_asks() {
    let h = engine();
    h.files(&[
        ("Tag", TAG),
        ("sub/Tag", "import QtQuick\nItem { property int n: 2 }\n"),
        ("sub/Maker", MAKER),
        ("Main", "import QtQuick\nimport \"sub\"\nMaker { }\n"),
    ]);
    let root = h.engine.create_from_url("Main", None, vec![]).unwrap();
    call(&h, root, "load", &["Tag.qml"]);
    h.engine.invoke_by_name(root, "make", &[]).unwrap();
    assert_eq!(
        h.num(object(&h, root, "kid"), "n"),
        2.0,
        "the Tag beside Maker"
    );
    assert_eq!(
        call(&h, root, "resolved", &["../Tag.qml"])
            .to_js_string()
            .as_str(),
        "file:///Tag.qml"
    );
}

#[test]
fn initial_properties_that_cannot_be_set_are_reported_one_by_one() {
    let (h, root) = made();
    call(&h, root, "load", &["Tag.qml"]);
    let props = h
        .engine
        .eval_js("({ label: 'a', nope: 1, n: 'many', other: 5 })")
        .unwrap();
    h.engine.invoke_by_name(root, "make", &[props]).unwrap();
    // Qt 6.12 gives back no object; a name it does not have goes untold.
    assert_eq!(h.get(root, "kid"), Value::Null);
    let mut warnings = h.warnings();
    warnings.sort();
    assert_eq!(
        warnings,
        vec![
            "file:///Tag.qml: Could not set initial property n",
            "file:///Tag.qml: Could not set initial property other",
        ]
    );
}

#[test]
fn initial_properties_it_does_not_have_are_passed_over() {
    let (h, root) = made();
    call(&h, root, "load", &["Tag.qml"]);
    let props = h.engine.eval_js("({ label: 'a', nope: 1 })").unwrap();
    h.engine.invoke_by_name(root, "make", &[props]).unwrap();
    assert_eq!(string(&h, object(&h, root, "kid"), "label"), "a");
    assert!(h.warnings().is_empty());
}

#[test]
fn an_initial_property_given_as_a_binding_follows() {
    let (h, root) = made();
    call(&h, root, "load", &["Tag.qml"]);
    h.engine.invoke_by_name(root, "follow", &[]).unwrap();
    let kid = object(&h, root, "kid");
    assert_eq!(h.num(kid, "n"), 10.0);
    h.set(root, "base", Value::Int(7));
    assert_eq!(h.num(kid, "n"), 14.0);
}

#[test]
fn text_without_a_compiler_is_an_error_the_script_catches() {
    let (h, root) = made();
    call(&h, root, "text", &["import QtQuick; Item { }"]);
    assert_eq!(
        string(&h, root, "caught"),
        "Error: Qt.createQmlObject(): this program runs compiled QML and has no compiler to make an object from text"
    );
    assert_eq!(h.get(root, "kid"), Value::Null);
}

#[test]
fn text_is_made_into_an_object_that_reads_the_names_of_the_asking_file() {
    let (h, root) = made();
    h.engine.set_component_text_compiler(Some(compiler()));
    call(
        &h,
        root,
        "text",
        &["import QtQuick\nItem { width: root.base * 2; height: base }"],
    );
    assert_eq!(string(&h, root, "caught"), "");
    let kid = object(&h, root, "kid");
    assert_eq!(h.engine.children(root), vec![kid]);
    h.set(root, "base", Value::Int(7));
    assert_eq!(h.num(kid, "width"), 14.0);
    assert_eq!(h.num(kid, "height"), 7.0);
}

#[test]
fn the_place_named_for_a_text_is_where_its_types_are_looked_for() {
    let (h, root) = made();
    h.engine.set_component_text_compiler(Some(compiler()));
    call(&h, root, "text", &["import QtQuick\nTag { }"]);
    assert_eq!(h.num(object(&h, root, "kid"), "n"), 1.0);
    call(
        &h,
        root,
        "text",
        &["import QtQuick\nTag { }", "sub/snippet"],
    );
    assert_eq!(h.num(object(&h, root, "kid"), "n"), 2.0);
}

/// The place a text is given names its file, and so its dialect: text
/// placed at a `.ljos` file is Ljós's API (#1357).
#[test]
fn a_text_placed_at_a_ljos_file_is_compiled_as_ljos() {
    let (h, root) = made();
    h.engine.set_component_text_compiler(Some(compiler()));
    call(
        &h,
        root,
        "text",
        &[
            "import Ljos.Ui\nItem { objectName: \"placed\"; property int n: 7 }",
            "sub/Placed.ljos",
        ],
    );
    assert_eq!(string(&h, root, "caught"), "");
    let kid = object(&h, root, "kid");
    assert_eq!(string(&h, kid, "objectName"), "placed");
    assert_eq!(h.num(kid, "n"), 7.0);
}

#[test]
fn what_is_wrong_with_a_text_is_an_error_that_says_where() {
    let (h, root) = made();
    h.engine.set_component_text_compiler(Some(compiler()));
    call(
        &h,
        root,
        "text",
        &["import QtQuick\nItem { nothing: 3 }", "sub/bad"],
    );
    let caught = string(&h, root, "caught");
    assert!(
        caught.starts_with(
            "Error: Qt.createQmlObject(): failed to create object: \n    file:///sub/bad:2:"
        ),
        "{caught}"
    );
    let errors = h.get(root, "errors");
    let first = h.engine.js_object_entries(&match &errors {
        Value::List(l) => l[0].clone(),
        other => panic!("qmlErrors is {other:?}"),
    });
    let field = |name: &str| {
        first
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.to_js_string().to_string())
            .unwrap_or_default()
    };
    assert_eq!(field("lineNumber"), "2");
    assert_eq!(field("fileName"), "file:///sub/bad");
    assert!(field("message").contains("nothing"));
    assert_eq!(h.get(root, "kid"), Value::Null);
    assert!(h.engine.children(root).is_empty());
}

#[test]
fn every_text_is_a_module_of_its_own() {
    let (h, root) = made();
    h.engine.set_component_text_compiler(Some(compiler()));
    call(
        &h,
        root,
        "text",
        &["import QtQuick\nItem { width: base + 1 }", "at"],
    );
    let first = object(&h, root, "kid");
    call(
        &h,
        root,
        "text",
        &["import QtQuick\nItem { width: base + 2 }", "at"],
    );
    let second = object(&h, root, "kid");
    assert_eq!(h.num(first, "width"), 6.0);
    assert_eq!(h.num(second, "width"), 7.0);
}

/// A board of `n` pieces a script makes and drops before anything reads
/// them, and the evaluations the deferred deletes then cost.
fn evaluations_dropping(n: i32, piece: &str) -> (Harness, ljos_engine::ObjectId, u64) {
    let h = engine();
    let root = h.load(&format!(
        r#"import QtQuick
Item {{
    id: root
    property int size: 4
    property string seen: ""
    property int held: data.length
    property int changes: 0
    onHeldChanged: changes++
    Component {{ id: piece; {piece} }}
    function fill(n) {{
        var made = []
        for (var i = 0; i < n; i++) made.push(piece.createObject(root))
        for (var j = 0; j < made.length; j++) made[j].destroy()
    }}
}}
"#
    ));
    h.engine
        .invoke_by_name(root, "fill", &[Value::Int(n)])
        .unwrap();
    let before = h.engine.graph().stats().evaluations;
    h.engine.process_deferred_deletes();
    let spent = h.engine.graph().stats().evaluations - before;
    (h, root, spent)
}

const PIECE: &str = "Item { width: root.size * 2; height: width + 1; x: width * 3; y: height * 4; opacity: x > 0 ? 1 : 0 }";

#[test]
fn a_board_dropped_before_it_is_read_works_out_none_of_its_bindings() {
    // Nothing is told the pieces go, so nothing can read what they owe.
    let (h, root, few) = evaluations_dropping(10, PIECE);
    let (_, _, many) = evaluations_dropping(200, PIECE);
    assert!(
        many <= few + 2,
        "{few} evaluations dropping 10, {many} dropping 200"
    );
    assert_eq!(
        h.get(root, "held"),
        Value::Int(1),
        "only the Component is left"
    );
}

#[test]
fn a_destruction_handler_still_reads_what_its_object_owed() {
    let (h, root, _) = evaluations_dropping(
        3,
        "Item { width: root.size * 2; Component.onDestruction: root.seen += width + \":\" + root.data.length + \" \" }",
    );
    // Each handler sees its own value, and the list without the pieces
    // already gone.
    assert_eq!(h.get(root, "seen"), Value::from("8:4 8:3 8:2 "));
}

#[test]
fn a_pass_of_deferred_deletes_takes_the_dead_out_of_a_list_once() {
    // A binding on the parent's list hears once that its pieces went.
    for n in [10, 200] {
        let (h, root, _) = evaluations_dropping(n, "Item {}");
        let made = h.get(root, "changes");
        assert_eq!(h.get(root, "held"), Value::Int(1));
        // The pieces came one by one; they go together.
        assert_eq!(made, Value::Int(n + 2), "{made:?} changes for {n}");
    }
}

/// A directory of its own for a test that writes files while it runs.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ljos-dynamic-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn error_string(h: &Harness, comp: ljos_engine::ObjectId) -> String {
    h.engine
        .invoke_by_name(comp, "errorString", &[])
        .unwrap()
        .to_js_string()
        .to_string()
}

#[test]
fn a_file_written_while_the_program_runs_is_compiled_when_a_script_asks() {
    let (h, root) = made();
    h.engine.set_component_text_compiler(Some(compiler()));
    let dir = scratch("late");
    let late = dir.join("Late.qml");
    std::fs::write(
        &late,
        "import QtQuick\nItem { objectName: \"late\"; property int n: 4 }\n",
    )
    .unwrap();
    let url = ljos_engine::file_url(&late);

    call(&h, root, "load", &[&url]);
    let comp = object(&h, root, "comp");
    assert_eq!(h.num(comp, "status"), 1.0, "{}", error_string(&h, comp));
    assert_eq!(string(&h, comp, "url"), url);
    h.engine.invoke_by_name(root, "make", &[]).unwrap();
    let kid = object(&h, root, "kid");
    assert_eq!(string(&h, kid, "objectName"), "late");
    assert_eq!(h.num(kid, "n"), 4.0);
    // Its own address is where it is.
    assert_eq!(
        h.engine.resolve_url(kid, "art.png"),
        ljos_engine::file_url(&dir.join("art.png"))
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The engine's key has no extension, so the compiler is told the file's
/// dialect by the key it is asked with: `.ljos` from the address (#1357).
#[test]
fn a_ljos_file_reached_by_its_address_is_compiled_as_ljos() {
    let (h, root) = made();
    h.engine.set_component_text_compiler(Some(compiler()));
    let dir = scratch("dialect");
    let part = dir.join("Part.ljos");
    std::fs::write(
        &part,
        "import Ljos.Ui\nItem { objectName: \"part\"; property int n: 6 }\n",
    )
    .unwrap();
    let url = ljos_engine::file_url(&part);

    call(&h, root, "load", &[&url]);
    let comp = object(&h, root, "comp");
    assert_eq!(h.num(comp, "status"), 1.0, "{}", error_string(&h, comp));
    h.engine.invoke_by_name(root, "make", &[]).unwrap();
    let kid = object(&h, root, "kid");
    assert_eq!(string(&h, kid, "objectName"), "part");
    assert_eq!(h.num(kid, "n"), 6.0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_written_while_the_program_runs_that_does_not_compile_says_where() {
    let (h, root) = made();
    h.engine.set_component_text_compiler(Some(compiler()));
    let dir = scratch("bad");
    let bad = dir.join("Bad.qml");
    // A syntax error: an unknown property is only an error where the build
    // has Qt's type table, and CI builds without it.
    std::fs::write(&bad, "import QtQuick\nItem { width: ( }\n").unwrap();
    let url = ljos_engine::file_url(&bad);

    call(&h, root, "load", &[&url]);
    let comp = object(&h, root, "comp");
    assert_eq!(h.num(comp, "status"), 3.0);
    let said = error_string(&h, comp);
    assert!(said.starts_with(&format!("{url}:2:")), "{said}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn without_a_compiler_a_file_the_program_was_not_built_with_says_so() {
    let (h, root) = made();
    let dir = scratch("built");
    let late = dir.join("Late.qml");
    std::fs::write(&late, "import QtQuick\nItem { }\n").unwrap();
    let url = ljos_engine::file_url(&late);

    call(&h, root, "load", &[&url]);
    let comp = object(&h, root, "comp");
    assert_eq!(h.num(comp, "status"), 3.0);
    assert_eq!(
        error_string(&h, comp),
        format!(
            "{url}: this program runs compiled QML and has no compiler for a file it was not \
             built with\n"
        )
    );

    // A file that is not there is what Qt says of one, compiler or not.
    let gone = ljos_engine::file_url(&dir.join("Gone.qml"));
    call(&h, root, "load", &[&gone]);
    let comp = object(&h, root, "comp");
    assert_eq!(
        error_string(&h, comp),
        format!("{gone}: No such file or directory\n")
    );
    let _ = std::fs::remove_dir_all(dir);
}

const SHAKEN: &str = r#"import QtQuick
Item {
    id: root
    property var comp: null
    function load(url) { comp = Qt.createComponent(url) }
    function type(uri, name) { comp = Qt.createComponent(uri, name) }
}
"#;

/// What a shaken build (docs/research/14-tree-shaking.md §6.3) left out is
/// named, with how to keep it, where a script reaches it; what it kept is
/// made as ever, and the disk is not read for a file it did not carry.
#[test]
fn a_shaken_build_says_what_it_left_out_and_how_to_keep_it() {
    let h = engine();
    let mut source = support::compile(&[("Main", SHAKEN), ("Tag", TAG)]);
    source.insert_failure("Page", ljos_engine::LEFT_OUT);
    h.engine.set_component_source(source);
    // `Rectangle` is in the table but registered all the same, as in a
    // program whose other crates registered it.
    h.engine.set_shaken("QtQuick\tCanvas,Rectangle\n");
    let root = h.engine.create_from_url("Main", None, vec![]).unwrap();
    let left_out = ljos_engine::LEFT_OUT;

    call(&h, root, "load", &["Page.qml"]);
    let comp = object(&h, root, "comp");
    assert_eq!(h.num(comp, "status"), 3.0);
    assert_eq!(
        error_string(&h, comp),
        format!("file:///Page.qml {left_out}\n")
    );

    call(&h, root, "load", &["Tag.qml"]);
    let comp = object(&h, root, "comp");
    assert_eq!(h.num(comp, "status"), 1.0, "{}", error_string(&h, comp));

    call(&h, root, "type", &["QtQuick", "Canvas"]);
    let comp = object(&h, root, "comp");
    assert_eq!(h.num(comp, "status"), 3.0);
    assert_eq!(
        error_string(&h, comp),
        format!("QtQuick.Canvas {left_out}\n")
    );
    call(&h, root, "type", &["QtQuick", "Rectangle"]);
    let comp = object(&h, root, "comp");
    assert_eq!(h.num(comp, "status"), 1.0, "{}", error_string(&h, comp));
    // Not left out, only not there: Qt's words.
    call(&h, root, "type", &["QtQuick", "Nope"]);
    let comp = object(&h, root, "comp");
    assert_eq!(
        error_string(&h, comp),
        "<Unknown File>: Module \"QtQuick\" contains no type named \"Nope\"\n"
    );

    let dir = scratch("shaken");
    let late = dir.join("Late.qml");
    std::fs::write(&late, "import QtQuick\nItem { }\n").unwrap();
    let url = ljos_engine::file_url(&late);
    call(&h, root, "load", &[&url]);
    let comp = object(&h, root, "comp");
    assert_eq!(h.num(comp, "status"), 3.0);
    assert_eq!(
        error_string(&h, comp),
        format!("{url}: No such file or directory\n")
    );
    let _ = std::fs::remove_dir_all(dir);

    let warnings = h.warnings();
    for name in ["file:///Page.qml", "QtQuick.Canvas"] {
        let said = format!("{name} {left_out}");
        assert!(warnings.iter().any(|w| w.ends_with(&said)), "{warnings:?}");
    }
}

const DISCARDS: &str = r#"import QtQuick
Item {
    id: root
    property int size: 4
    property string seen: ""
    Component { id: quiet; Item { property int owed: root.size * 2 } }
    Component {
        id: heard
        Item {
            id: kid
            property int owed: root.size * 2
            Item { Component.onDestruction: root.seen += kid.owed }
        }
    }
    function makeQuiet() { return quiet.createObject(root) }
    function makeHeard() { return heard.createObject(root) }
}
"#;

#[test]
fn a_discarded_object_nothing_of_which_hears_it_go_works_out_nothing_it_owed() {
    let h = engine();
    let root = h.load(DISCARDS);
    let quiet = call(&h, root, "makeQuiet", &[]).as_object().expect("quiet");
    // Another's handler is no reason to settle this one.
    let heard = call(&h, root, "makeHeard", &[]).as_object().expect("heard");
    let before = h.engine.graph().stats().evaluations;
    h.engine.announce_discarded(quiet);
    h.engine.destroy(quiet);
    h.engine.process_deferred_deletes();
    assert_eq!(h.engine.graph().stats().evaluations, before);
    assert!(h.engine.is_alive(heard));
}

#[test]
fn a_discarded_object_that_hears_it_go_reads_what_it_owed() {
    let h = engine();
    let root = h.load(DISCARDS);
    let heard = call(&h, root, "makeHeard", &[]).as_object().expect("heard");
    h.engine.announce_discarded(heard);
    assert_eq!(
        h.get(root, "seen"),
        Value::from("8"),
        "Component.onDestruction"
    );

    let told = call(&h, root, "makeQuiet", &[]).as_object().expect("told");
    let owed = Rc::new(RefCell::new(None));
    let saw = owed.clone();
    h.engine
        .connect(told, SignalIndex::DESTROYED, move |e, _| {
            *saw.borrow_mut() = Some(e.read_by_name(told, "owed"));
        })
        .unwrap();
    h.engine.announce_discarded(told);
    h.engine.destroy(told);
    h.engine.process_deferred_deletes();
    assert_eq!(*owed.borrow(), Some(Value::Int(8)), "destroyed");
}

/// What a listener says of an object made under a parent decides whether
/// the parent's default property gets it, and the first that says anything
/// is the one that counts.
#[test]
fn an_object_made_under_a_parent_goes_where_the_first_listener_says() {
    let (h, root) = made();
    call(&h, root, "load", &["Tag.qml"]);
    let answers = Rc::new(RefCell::new([Placement::Default; 2]));
    for i in 0..2 {
        let answers = answers.clone();
        h.engine.on_placed_under(move |_, _, _| answers.borrow()[i]);
    }
    let held = || {
        let data = h
            .engine
            .with::<support::Item, _>(root, |i| i.data.objects());
        data.expect("an Item").len()
    };
    let warns = "Tag.qml:2:1: QML Tag: Created graphical object was not placed in the graphics \
                 scene.";
    use Placement::{Default, OutOfScene, Placed};
    for (said, added, warned) in [
        ([Default, Default], 1, false),
        ([Placed, OutOfScene], 0, false),
        ([OutOfScene, Placed], 0, true),
        ([Default, OutOfScene], 0, true),
    ] {
        *answers.borrow_mut() = said;
        let before = held();
        call(&h, root, "make", &[]);
        assert_eq!(held() - before, added, "{said:?}");
        let warnings = h.warnings();
        assert_eq!(
            warnings.len(),
            usize::from(warned),
            "{said:?}: {warnings:?}"
        );
        assert!(warnings.iter().all(|w| w.ends_with(warns)), "{warnings:?}");
        let kid = h.get(root, "kid").as_object().expect("made");
        assert_eq!(h.engine.owner(kid), Some(root), "{said:?}");
    }
}

/// Native code that makes an object places it itself: nothing is said of it.
#[test]
fn an_object_native_code_makes_is_not_warned_of() {
    let (h, root) = made();
    call(&h, root, "load", &["Tag.qml"]);
    let comp = h.get(root, "comp").as_object().expect("the component");
    h.engine.on_placed_under(|_, _, _| Placement::OutOfScene);
    let _made = h
        .engine
        .make(Request::component(comp).parent(Some(root)))
        .expect("made");
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// A native type that puts something off as it completes. It stands in for
/// `Text`, so the compiler takes the file.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "Text", extends = QtObject)]
struct PutsOff {
    #[ljos(base)]
    base: QtObject,
}

#[ljos_impl]
impl PutsOff {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let name = cx.engine.read_by_name(cx.this, "objectName");
        let name = name.to_js_string().to_string();
        cx.engine.warn(format!("complete {name}"));
        cx.engine
            .once_completed(move |e| e.warn(format!("put off by {name}")));
        Ok(())
    }
}

const PUTS_OFF: &str = r#"import QtQuick
Item {
    id: root
    property var comp: Component {
        Item {
            Component.onCompleted: console.log("handler of the inner")
            Text { objectName: "inner" }
        }
    }
    function make() { comp.createObject(root) }
    Component.onCompleted: console.log("handler")
    Text { objectName: "a"; Component.onCompleted: { console.log("handler of a"); root.make() } }
    Text { objectName: "b" }
}
"#;

const PUT_OFF_ORDER: [&str; 9] = [
    "complete b",
    "complete a",
    "put off by b",
    "put off by a",
    "handler",
    "handler of a",
    // A creation inside another one waits for its own objects only.
    "complete inner",
    "put off by inner",
    "handler of the inner",
];

#[test]
fn what_completion_puts_off_runs_once_all_are_complete_and_before_any_handler() {
    let h = engine();
    h.engine
        .register_module(ljos_engine::module!("QtQuick" 2.0 => [PutsOff]));
    h.load(PUTS_OFF);
    assert_eq!(h.log(), PUT_OFF_ORDER);
    // Nothing is completing: at once.
    h.engine.once_completed(|e| e.warn("now".to_string()));
    assert_eq!(h.log(), ["now"]);
}

/// The same when the objects are completed one to a slice, with other
/// creations in between.
#[test]
fn what_completion_puts_off_waits_through_the_slices() {
    let h = engine();
    h.engine
        .register_module(ljos_engine::module!("QtQuick" 2.0 => [PutsOff]));
    let root = h.load(PUTS_OFF);
    h.log();
    let (mut job, handle) = h.engine.make_later(
        Request::url("Main"),
        ljos_runtime::Lane::Visible,
        ljos_runtime::ProcId::new(0, 0),
    );
    let mut said = Vec::new();
    let mut slices = 0;
    while !matches!(job.step(&|| true), ljos_runtime::JobPoll::Done) {
        said.extend(h.log());
        // In between, nothing of the job is completing.
        h.engine.once_completed(|e| e.warn("between".to_string()));
        assert_eq!(h.log(), ["between"]);
        call(&h, root, "make", &[]);
        assert_eq!(h.log(), PUT_OFF_ORDER[6..]);
        slices += 1;
        assert!(slices < 1000, "the job never ends");
    }
    said.extend(h.log());
    assert!(handle.result().expect("told").is_ok());
    assert!(slices > 2, "{slices} slices");
    assert_eq!(said, PUT_OFF_ORDER);
}
