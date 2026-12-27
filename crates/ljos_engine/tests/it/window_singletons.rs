//! Singletons that are one for each window (`scope = "window"`): each
//! root the host makes owns a scope, everything under it reads that
//! scope's object, and the object goes with the root. The behaviour as a
//! QML author sees it is in `features/language/singletons-per-window.feature`;
//! these tests cover the Rust side: `singleton_in`, the listener and a
//! reload. Tier 1, which needs a compile that knows the type, is in
//! `crates/ljos/tests/it/singletons.rs`.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use ljos_compiler::ReloadSession;
use ljos_engine::{
    Engine, LjosObject, LjosType, MapSource, ObjectId, ScopedEvent, Value, Version, ljos_singleton,
};
use ljos_front::QtTypeOracle;
use support::{Harness, compile, engine};

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Repro", name = "Document")]
#[ljos_singleton(scope = "window")]
pub struct Document {
    #[ljos(notify)]
    pub title: String,
}

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Repro", name = "Session")]
#[ljos_singleton]
pub struct Session {
    #[ljos(notify)]
    pub title: String,
}

const MAIN: &str = r#"import QtQuick
import Repro
Item {
    property string title: Document.title
    property string session: Session.title
    function name(t) { Document.title = t }
}
"#;

fn with_types() -> Harness {
    let h = engine();
    h.engine
        .register_singleton::<Document>("Repro", Version::new(1, 0));
    h.engine
        .register_singleton::<Session>("Repro", Version::new(1, 0));
    h
}

fn text(h: &Harness, obj: ObjectId, prop: &str) -> String {
    match h.get(obj, prop) {
        Value::String(s) => s.to_string(),
        other => panic!("{prop} is {other:?}"),
    }
}

#[test]
fn each_root_reads_its_own_object() {
    let h = with_types();
    h.files(&[("Main", MAIN)]);
    let a = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let b = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    h.engine
        .invoke_by_name(a, "name", &[Value::from("A")])
        .unwrap();
    h.engine
        .invoke_by_name(b, "name", &[Value::from("B")])
        .unwrap();
    assert_eq!(text(&h, a, "title"), "A");
    assert_eq!(text(&h, b, "title"), "B");

    let da = h.engine.singleton_in::<Document>(a).unwrap();
    let db = h.engine.singleton_in::<Document>(b).unwrap();
    assert_ne!(da, db);
    assert_eq!(text(&h, da, "title"), "A");
    // From Rust, a write reaches the window's QML.
    h.engine
        .write_by_name(db, "title", Value::from("B2"))
        .unwrap();
    assert_eq!(text(&h, b, "title"), "B2");
    assert_eq!(text(&h, a, "title"), "A");
    assert_eq!(h.engine.singleton_scope_root(da), None);
    assert_eq!(h.engine.scoped_singletons(a), vec![da]);
    assert!(h.warnings().is_empty());
}

#[test]
fn there_is_no_one_object_of_a_type_for_each_window() {
    let h = with_types();
    let err = h.engine.singleton::<Document>().unwrap_err();
    assert!(err.to_string().contains("singleton_in"), "{err}");
    assert_eq!(h.engine.singleton_by_name("Repro", "Document"), None);
}

#[test]
fn an_engine_singleton_stays_shared() {
    let h = with_types();
    h.files(&[("Main", MAIN)]);
    let a = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let b = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let session = h.engine.singleton::<Session>().unwrap();
    assert_eq!(h.engine.singleton_in::<Session>(a), Ok(session));
    h.engine
        .write_by_name(session, "title", Value::from("both"))
        .unwrap();
    assert_eq!(text(&h, a, "session"), "both");
    assert_eq!(text(&h, b, "session"), "both");
}

#[test]
fn what_is_under_a_root_reads_the_root_s_object() {
    let h = with_types();
    h.files(&[
        (
            "Probe",
            "import QtQuick\nimport Repro\nItem { property string shown: Document.title }\n",
        ),
        (
            "Main",
            r#"import QtQuick
import Repro
Item {
    property Item made
    Item { objectName: "inner"; property string shown: Document.title }
    function make() { made = Qt.createComponent("Probe.qml").createObject(null) }
    Component.onCompleted: Document.title = "mine"
}
"#,
        ),
    ]);
    let root = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let inner = h.find(root, "inner");
    assert_eq!(text(&h, inner, "shown"), "mine");
    // A root the host makes under an object is in that object's window.
    let child = h
        .engine
        .create_from_url("Probe", Some(root), Vec::new())
        .unwrap();
    assert_eq!(text(&h, child, "shown"), "mine");
    assert_eq!(h.engine.singleton_scope_root(child), Some(root));
    // So is one a script of the window makes with no parent.
    h.engine.invoke_by_name(root, "make", &[]).unwrap();
    let made = h.get(root, "made").as_object().expect("made");
    assert_eq!(text(&h, made, "shown"), "mine");
    assert_eq!(h.engine.singleton_scope_root(made), Some(root));
}

/// What the listener was told, and whether the object stood then.
type Heard = (ScopedEvent, ObjectId, ObjectId, bool);

#[test]
fn the_listener_hears_an_object_made_and_dropped_with_its_window() {
    let h = with_types();
    h.files(&[("Main", MAIN)]);
    let heard: Rc<RefCell<Vec<Heard>>> = Rc::default();
    let sink = heard.clone();
    h.engine.on_scoped_singleton(move |e, s| {
        assert!(s.is::<Document>());
        sink.borrow_mut()
            .push((s.event, s.root, s.object, e.is_alive(s.object)));
    });
    let a = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let doc = h.engine.singleton_in::<Document>(a).unwrap();
    assert_eq!(*heard.borrow(), vec![(ScopedEvent::Made, a, doc, true)]);
    // Asked again: the same object, and nothing heard.
    assert_eq!(h.engine.singleton_in::<Document>(a), Ok(doc));
    assert_eq!(heard.borrow().len(), 1);

    assert!(h.engine.destroy_now(a));
    assert_eq!(
        heard.borrow()[1],
        (ScopedEvent::Dropped, a, doc, true),
        "told while it stands"
    );
    assert!(!h.engine.is_alive(doc), "it goes with the window");

    // Another window has another object.
    let b = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let other = h.engine.singleton_in::<Document>(b).unwrap();
    assert_ne!(other, doc);
    assert_eq!(text(&h, b, "title"), "");
}

#[test]
fn a_window_that_never_reads_the_type_has_no_object() {
    let h = with_types();
    h.files(&[("Main", "import QtQuick\nItem {}\n")]);
    let made = Rc::new(RefCell::new(0));
    let sink = made.clone();
    h.engine
        .on_scoped_singleton(move |_, _| *sink.borrow_mut() += 1);
    let a = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    assert_eq!(*made.borrow(), 0);
    assert!(h.engine.scoped_singletons(a).is_empty());
    h.engine.destroy_now(a);
    assert_eq!(*made.borrow(), 0);
}

/// The root stands as its objects are told to go, and what is made under
/// it then goes with it.
#[test]
fn what_a_listener_makes_under_a_root_that_goes_goes_as_well() {
    let h = with_types();
    h.files(&[("Main", MAIN)]);
    let made = Rc::new(RefCell::new(None));
    let sink = made.clone();
    h.engine.on_scoped_singleton(move |e, s| {
        if s.event == ScopedEvent::Dropped {
            let item = e.create_native(support::Item::default(), Some(s.root));
            *sink.borrow_mut() = item.ok();
        }
    });
    let a = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let doc = h.engine.singleton_in::<Document>(a).unwrap();
    assert!(h.engine.destroy_now(a));
    let made = made.borrow().expect("the listener made an item");
    assert!(!h.engine.is_alive(made));
    assert!(!h.engine.is_alive(doc));
}

#[test]
fn an_object_under_no_window_has_none() {
    let h = with_types();
    let plain = h
        .engine
        .create_native(support::Item::default(), None)
        .expect("an item");
    assert!(h.engine.singleton_in::<Document>(plain).is_err());
}

#[test]
fn a_reload_keeps_each_window_s_object() {
    let h = with_types();
    h.engine.set_reload_tracking(true);
    let mut session = ReloadSession::in_memory(QtTypeOracle);
    session.set_file("Main", MAIN);
    let mut source = MapSource::new();
    for (key, file) in session.start() {
        source.insert(key.clone(), file.clone());
    }
    h.engine.set_component_source(source);
    let a = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let b = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    h.engine
        .invoke_by_name(a, "name", &[Value::from("A")])
        .unwrap();
    h.engine
        .invoke_by_name(b, "name", &[Value::from("B")])
        .unwrap();
    let da = h.engine.singleton_in::<Document>(a).unwrap();
    let db = h.engine.singleton_in::<Document>(b).unwrap();
    let dropped = Rc::new(RefCell::new(0));
    let sink = dropped.clone();
    h.engine.on_scoped_singleton(move |_, s| {
        if s.event == ScopedEvent::Dropped {
            *sink.borrow_mut() += 1;
        }
    });

    // A new property besides the edit, so the roots are made again.
    session.set_file(
        "Main",
        MAIN.replace(
            "property string title: Document.title",
            "property string title: \"now \" + Document.title\n    property int edits: 1",
        ),
    );
    let patch = session.build().unwrap().unwrap();
    let done = h
        .engine
        .reload(&patch, &[a, b], &mut |_: &Engine, _, _| {})
        .expect("reloads");
    session.ack(patch.generation);
    h.engine.finish_reload();
    let (na, nb) = (done.roots[0].1, done.roots[1].1);
    assert!(!h.engine.is_alive(a));
    assert_eq!(text(&h, na, "title"), "now A");
    assert_eq!(text(&h, nb, "title"), "now B");
    assert_eq!(h.engine.singleton_in::<Document>(na), Ok(da));
    assert_eq!(h.engine.singleton_in::<Document>(nb), Ok(db));
    assert!(h.engine.is_alive(da));
    assert_eq!(*dropped.borrow(), 0);
    // The new root owns the scope now: it goes with it.
    h.engine.destroy_now(na);
    assert!(!h.engine.is_alive(da));
    assert!(h.engine.is_alive(db));
}

#[test]
fn the_issue_s_repro_reads_two_titles() {
    // Two roots of one file, as an application with two windows makes them.
    let h = with_types();
    h.files(&[(
        "Main",
        "import Repro\nimport QtQuick\nItem { property string title: Document.title }\n",
    )]);
    let a = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let b = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    for (root, t) in [(a, "first"), (b, "second")] {
        let doc = h.engine.singleton_in::<Document>(root).unwrap();
        h.engine
            .write_by_name(doc, "title", Value::from(t))
            .unwrap();
    }
    assert_eq!(text(&h, a, "title"), "first");
    assert_eq!(text(&h, b, "title"), "second");
}

const THEME: &str = r#"pragma Singleton
import QtQuick
import Repro
QtObject { property string title: Document ? Document.title : "none" }
"#;

/// A QML singleton that reads a window's object is one for each window
/// too (#126), and one read with no window around it has none.
#[test]
fn a_qml_singleton_that_reads_a_window_s_object_is_one_for_each_window() {
    let h = with_types();
    h.files(&[
        ("Theme", THEME),
        (
            "Main",
            "import QtQuick\nimport Repro\nItem {\n    property string title: Theme.title\n    function name(t) { Document.title = t }\n}\n",
        ),
    ]);
    let a = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let b = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    h.engine
        .invoke_by_name(a, "name", &[Value::from("A")])
        .unwrap();
    h.engine
        .invoke_by_name(b, "name", &[Value::from("B")])
        .unwrap();
    assert_eq!(text(&h, a, "title"), "A");
    assert_eq!(text(&h, b, "title"), "B");
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());

    assert_eq!(h.engine.singleton_by_name("", "Theme"), None);
    let warnings = h.warnings();
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("Theme is one for each window")),
        "{warnings:?}"
    );
}

/// The same through the name of an import (`R.Document`), of a module the
/// compiler did not know, by a binding and a QML singleton.
#[test]
fn a_window_s_object_is_read_through_the_name_of_an_import() {
    let h = with_types();
    h.files(&[
        (
            "Theme",
            "pragma Singleton\nimport QtQuick\nimport Repro as R\nQtObject {\n    readonly property string title: R.Document.title\n}\n",
        ),
        (
            "Main",
            r#"import QtQuick
import Repro as R
Item {
    property string title: [R.Document.title, Theme.title, typeof R.Missing].join()
    function name(t) { R.Document.title = t }
}
"#,
        ),
    ]);
    let a = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let b = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    for (root, name) in [(a, "A"), (b, "B")] {
        h.engine
            .invoke_by_name(root, "name", &[Value::from(name)])
            .unwrap();
    }
    assert_eq!(text(&h, a, "title"), "A,A,undefined");
    assert_eq!(text(&h, b, "title"), "B,B,undefined");
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// The compiler cannot tell which name of the import a key is, so a
/// singleton that reads by one is each window's if any of them may be.
#[test]
fn a_window_s_object_is_read_by_a_key_of_the_name_of_an_import() {
    let h = with_types();
    h.files(&[
        (
            "Theme",
            r#"pragma Singleton
import QtQuick
import Repro as R
QtObject {
    property string key: "Document"
    readonly property string title: R[key].title
}
"#,
        ),
        (
            "Main",
            r#"import QtQuick
import Repro as R
Item {
    property string title: Theme.title
    function name(t) { R.Document.title = t }
}
"#,
        ),
    ]);
    let a = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let b = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    for (root, name) in [(a, "A"), (b, "B")] {
        h.engine
            .invoke_by_name(root, "name", &[Value::from(name)])
            .unwrap();
    }
    assert_eq!(text(&h, a, "title"), "A");
    assert_eq!(text(&h, b, "title"), "B");
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// `theme` is a singleton that reads a window's object in some way of its
/// own, and each of two windows has to see its own through it.
fn each_window_reads_its_own(h: &Harness, theme: &str, others: &[(&str, &str)]) {
    let main = r#"import QtQuick
import Repro
Item {
    property string title: Theme.title
    function name(t) { Document.title = t }
}
"#;
    let mut files = vec![("Theme", theme), ("Main", main)];
    files.extend_from_slice(others);
    h.files(&files);
    let a = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    let b = h.engine.create_from_url("Main", None, Vec::new()).unwrap();
    for (root, name) in [(a, "A"), (b, "B")] {
        h.engine
            .invoke_by_name(root, "name", &[Value::from(name)])
            .unwrap();
    }
    let warnings = h.warnings();
    assert!(warnings.is_empty(), "{theme}\n{warnings:?}");
    assert_eq!(text(h, a, "title"), "A", "{theme}");
    assert_eq!(text(h, b, "title"), "B", "{theme}");
}

/// A module's QML singleton that reads a window's object is one for each
/// window itself, and so is what reads it: by its name, by a key of the
/// import, and from a module that only brings the one it is in.
#[test]
fn a_module_s_qml_singleton_over_a_window_s_object_is_each_window_s() {
    for (module, read) in [
        ("BridgeModule", "E.Bridge.title"),
        ("BridgeModule", "E[key].title"),
        ("Bringer", "E.Bridge.title"),
        ("Bringer", "E[key].title"),
    ] {
        let h = with_types();
        h.engine.add_component_library(compile(&[(
            "Lib/Bridge",
            "pragma Singleton\nimport QtQuick\nimport Repro\nQtObject {\n    readonly property string title: Document.title\n}\n",
        )]));
        h.engine
            .register_file_type("BridgeModule", Version::new(1, 0), "Lib/Bridge")
            .expect("the library has the file");
        // A module is there once it has a type of its own.
        h.engine
            .register_type("Bringer", Version::new(1, 0), Shadow::static_meta().into());
        h.engine.register_import("Bringer", "BridgeModule");
        each_window_reads_its_own(
            &h,
            &format!(
                "pragma Singleton\nimport QtQuick\nimport {module} as E\nQtObject {{\n    property string key: \"Bridge\"\n    readonly property string title: {read}\n}}\n"
            ),
            &[],
        );
    }
}

/// `Document` of this module is an ordinary type, and the module brings the
/// one whose `Document` is a window's singleton: a script reads that one.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Shadow", name = "Document")]
pub struct Shadow {
    #[ljos(notify)]
    pub title: String,
}

#[test]
fn a_type_of_the_same_name_does_not_hide_a_window_s_object() {
    for read in ["S.Document.title", "S[key].title"] {
        let h = with_types();
        h.engine
            .register_type("Shadow", Version::new(1, 0), Shadow::static_meta().into());
        h.engine.register_import("Shadow", "Repro");
        each_window_reads_its_own(
            &h,
            &format!(
                "pragma Singleton\nimport QtQuick\nimport Shadow as S\nQtObject {{\n    property string key: \"Document\"\n    readonly property string title: {read}\n}}\n"
            ),
            &[],
        );
    }
}

/// A name a script works out and reads off an object may be a singleton
/// of the project's, which the compiler wrote down for it.
#[test]
fn a_window_s_object_is_read_behind_a_singleton_named_by_a_key() {
    each_window_reads_its_own(
        &with_types(),
        r#"pragma Singleton
import QtQuick
QtObject {
    id: theme
    property string key: "Inner"
    readonly property string title: theme[key].title
}
"#,
        &[(
            "Inner",
            "pragma Singleton\nimport QtQuick\nimport Repro\nQtObject {\n    readonly property string title: Document.title\n}\n",
        )],
    );
}
