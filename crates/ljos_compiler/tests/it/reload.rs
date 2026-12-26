//! The reload diff, the session that keeps a project compiled, and the lint
//! that asks for ids (ARCHITECTURE.md §12.1).

use ljos_compiler::{CompileFault, ReloadSession, reload_lint};
use ljos_front::QtTypeOracle;
use ljos_ir::{KeySeg, ObjectKey, ReloadOp, ReloadPatch};

fn session(files: &[(&str, &str)]) -> ReloadSession<QtTypeOracle> {
    let mut s = ReloadSession::in_memory(QtTypeOracle);
    for (key, source) in files {
        s.set_file(key, *source);
    }
    s.start();
    let failed: Vec<&str> = s.failures().map(|(key, _)| key).collect();
    assert!(failed.is_empty(), "{failed:?} do not compile");
    s
}

/// The patch from `before` to `after`, both the file `Main`.
fn patch(before: &str, after: &str) -> ReloadPatch {
    let mut s = session(&[("Main", before)]);
    s.set_file("Main", after);
    s.build().expect("compiles").expect("a change")
}

fn key(segments: &[KeySeg]) -> ObjectKey {
    ObjectKey {
        component: "Main".into(),
        segments: segments.to_vec(),
    }
}

fn id(name: &str) -> KeySeg {
    KeySeg::Id(name.into())
}

fn typed(ty: &str, nth: u32) -> KeySeg {
    KeySeg::Typed { ty: ty.into(), nth }
}

fn changed(object: ObjectKey, property: &str) -> ReloadOp {
    ReloadOp::PropertyChanged {
        file: "Main".into(),
        object,
        property: property.into(),
    }
}

#[test]
fn a_changed_value_is_one_op() {
    let p = patch(
        "import QtQuick\nItem { width: 10; height: 5 }\n",
        "import QtQuick\nItem { width: 20; height: 5 }\n",
    );
    assert_eq!(p.ops, [changed(key(&[]), "width")]);
    assert_eq!((p.base, p.generation), (0, 1));
    assert_eq!(p.files.len(), 1);
    assert!(!p.files[0].added);
}

#[test]
fn a_value_that_becomes_a_binding_is_a_change() {
    let p = patch(
        "import QtQuick\nItem { property int n: 2; width: 10 }\n",
        "import QtQuick\nItem { property int n: 2; width: n * 2 }\n",
    );
    assert_eq!(p.ops, [changed(key(&[]), "width")]);
}

#[test]
fn a_changed_binding_is_a_change_and_an_unchanged_one_is_not() {
    let p = patch(
        "import QtQuick\nItem { property int n: 2; width: n * 2; height: n + 1 }\n",
        "import QtQuick\nItem { property int n: 2; width: n * 3; height: n + 1 }\n",
    );
    assert_eq!(p.ops, [changed(key(&[]), "width")]);
}

#[test]
fn a_binding_is_the_same_when_an_object_is_added_before_what_it_names() {
    let p = patch(
        "import QtQuick\nItem { width: box.width; Rectangle { id: box } }\n",
        "import QtQuick\nItem { width: box.width; Text {} Rectangle { id: box } }\n",
    );
    assert_eq!(
        p.ops,
        [ReloadOp::ObjectAdded {
            file: "Main".into(),
            object: key(&[typed("Text", 0)]),
        }]
    );
}

#[test]
fn group_and_attached_properties_are_named_with_their_prefix() {
    let p = patch(
        "import QtQuick\nimport QtQuick.Layouts\nItem { Rectangle { id: r; anchors.margins: 1; Layout.fillWidth: true } }\n",
        "import QtQuick\nimport QtQuick.Layouts\nItem { Rectangle { id: r; anchors.margins: 2; Layout.fillWidth: false } }\n",
    );
    assert_eq!(
        p.ops,
        [
            changed(key(&[id("r")]), "Layout.fillWidth"),
            changed(key(&[id("r")]), "anchors.margins"),
        ]
    );
}

#[test]
fn handlers_and_functions_are_changes_of_their_own() {
    let p = patch(
        "import QtQuick\nItem { property int n; onNChanged: n = 1; function f() { return 1 } }\n",
        "import QtQuick\nItem { property int n; onNChanged: n = 2; function f() { return 2 } }\n",
    );
    assert_eq!(
        p.ops,
        [
            ReloadOp::HandlerChanged {
                file: "Main".into(),
                object: key(&[]),
                signal: "nChanged".into(),
            },
            ReloadOp::DeclarationChanged {
                file: "Main".into(),
                object: key(&[]),
                name: "f".into(),
            },
        ]
    );
}

#[test]
fn completed_handlers_are_named_by_the_type_that_attaches_them() {
    let p = patch(
        "import QtQuick\nItem { }\n",
        "import QtQuick\nItem { Component.onCompleted: console.log(1) }\n",
    );
    assert_eq!(
        p.ops,
        [ReloadOp::HandlerChanged {
            file: "Main".into(),
            object: key(&[]),
            signal: "Component.completed".into(),
        }]
    );
}

#[test]
fn objects_are_added_and_removed() {
    let p = patch(
        "import QtQuick\nItem { Rectangle { id: a } Text { } }\n",
        "import QtQuick\nItem { Rectangle { id: a } Rectangle { id: b } }\n",
    );
    assert_eq!(
        p.ops,
        [
            ReloadOp::ObjectRemoved {
                file: "Main".into(),
                object: key(&[typed("Text", 0)]),
            },
            ReloadOp::ObjectAdded {
                file: "Main".into(),
                object: key(&[id("b")]),
            },
        ]
    );
}

#[test]
fn an_object_with_an_id_that_changes_parents_is_moved() {
    let p = patch(
        "import QtQuick\nItem { Item { id: group } Rectangle { id: box; width: 1 } }\n",
        "import QtQuick\nItem { Item { id: group; Rectangle { id: box; width: 1 } } }\n",
    );
    assert_eq!(
        p.ops,
        [ReloadOp::ObjectMoved {
            file: "Main".into(),
            from: key(&[id("box")]),
            to: key(&[id("group"), id("box")]),
        }]
    );
}

#[test]
fn siblings_that_change_places_are_moved() {
    let p = patch(
        "import QtQuick\nItem { Rectangle { objectName: \"a\" } Rectangle { objectName: \"b\" } }\n",
        "import QtQuick\nItem { Rectangle { objectName: \"b\" } Rectangle { objectName: \"a\" } }\n",
    );
    assert_eq!(p.ops.len(), 2, "{:?}", p.ops);
    assert!(
        p.ops
            .iter()
            .all(|op| matches!(op, ReloadOp::ObjectMoved { .. }))
    );
}

#[test]
fn another_type_under_the_same_id_is_a_type_change() {
    let p = patch(
        "import QtQuick\nItem { Rectangle { id: box; width: 1 } }\n",
        "import QtQuick\nItem { Item { id: box; width: 2 } }\n",
    );
    assert_eq!(
        p.ops,
        [ReloadOp::TypeChanged {
            file: "Main".into(),
            object: key(&[id("box")]),
        }]
    );
}

#[test]
fn a_renamed_id_is_one_object_gone_and_one_new() {
    let p = patch(
        "import QtQuick\nItem { Rectangle { id: box } }\n",
        "import QtQuick\nItem { Rectangle { id: panel } }\n",
    );
    assert_eq!(
        p.ops,
        [
            ReloadOp::ObjectRemoved {
                file: "Main".into(),
                object: key(&[id("box")]),
            },
            ReloadOp::ObjectAdded {
                file: "Main".into(),
                object: key(&[id("panel")]),
            },
        ]
    );
}

#[test]
fn a_declared_property_changes_the_signature_of_its_component() {
    let p = patch(
        "import QtQuick\nItem { property int count: 0 }\n",
        "import QtQuick\nItem { property real count: 0; property bool extra: true }\n",
    );
    assert_eq!(
        p.ops,
        [
            ReloadOp::SignatureChanged {
                file: "Main".into(),
                component: "Main".into(),
            },
            changed(key(&[]), "count"),
            changed(key(&[]), "extra"),
        ]
    );
}

#[test]
fn imports_and_pragmas_are_reported() {
    let p = patch(
        "import QtQuick\nItem { }\n",
        "pragma LjosReload: reset\nimport QtQuick\nimport QtQuick.Controls\nItem { }\n",
    );
    assert_eq!(
        p.ops,
        [
            ReloadOp::ImportAdded {
                file: "Main".into(),
                source: "QtQuick.Controls".into(),
            },
            ReloadOp::PragmaChanged {
                file: "Main".into(),
                name: "LjosReload".into(),
            },
        ]
    );
}

#[test]
fn a_moved_line_is_a_patch_without_ops() {
    let p = patch(
        "import QtQuick\nItem { width: 10 }\n",
        "import QtQuick\n\nItem { width: 10 }\n",
    );
    assert!(p.ops.is_empty(), "{:?}", p.ops);
    assert_eq!(p.files.len(), 1);
}

#[test]
fn files_are_added_and_removed() {
    let mut s = session(&[("Main", "import QtQuick\nItem { }\n")]);
    s.set_file("Badge", "import QtQuick\nRectangle { }\n");
    s.set_file("Main", "import QtQuick\nItem { Badge { } }\n");
    let p = s.build().unwrap().unwrap();
    assert!(p.ops.contains(&ReloadOp::FileAdded {
        file: "Badge".into()
    }));
    assert!(p.files.iter().any(|f| f.added && f.file.file == "Badge"));
    s.ack(p.generation);
    assert_eq!(s.generation(), 1);

    s.set_file("Main", "import QtQuick\nItem { }\n");
    s.remove_file("Badge");
    let p = s.build().unwrap().unwrap();
    assert_eq!(p.removed, ["Badge"]);
    assert!(p.ops.contains(&ReloadOp::FileRemoved {
        file: "Badge".into()
    }));
    assert_eq!((p.base, p.generation), (1, 2));
}

#[test]
fn a_file_that_names_a_changed_file_is_compiled_again() {
    let mut s = session(&[
        ("Main", "import QtQuick\nItem { Counter { count: 2 } }\n"),
        (
            "Counter",
            "import QtQuick\nItem { property int count: 0 }\n",
        ),
        ("Other", "import QtQuick\nItem { }\n"),
    ]);
    s.set_file(
        "Counter",
        "import QtQuick\nItem { property real count: 0 }\n",
    );
    let p = s.build().unwrap().unwrap();
    let files: Vec<&str> = p.files.iter().map(|f| f.file.file.as_str()).collect();
    assert!(files.contains(&"Counter"), "{files:?}");
    assert!(!files.contains(&"Other"), "{files:?}");
}

#[test]
fn a_file_that_reads_a_listed_script_is_compiled_again_as_the_script_changes() {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("Shop/qmldir", "module Shop\nPrices 1.0 prices.js\n");
    write("Shop/prices.js", "function vat() { return 1 }\n");
    write(
        "Main.qml",
        "import QtQuick\nimport Shop\nItem { width: Prices.vat() }\n",
    );
    write("Other.qml", "import QtQuick\nItem { }\n");
    let mut s = ReloadSession::open(dir.path(), QtTypeOracle).unwrap();
    s.start();
    assert_eq!(s.failures().count(), 0);

    // `Main` says `Prices`, and nowhere `prices.js`.
    s.set_file("Shop/prices.js", "function vat() { return 2 }\n");
    let p = s.build().unwrap().expect("a change");
    let files: Vec<&str> = p.files.iter().map(|f| f.file.file.as_str()).collect();
    assert_eq!(files, ["Main"]);
}

#[test]
fn nothing_changed_is_no_patch() {
    let source = "import QtQuick\nItem { width: 10 }\n";
    let mut s = session(&[("Main", source)]);
    s.set_file("Main", source);
    assert!(s.build().unwrap().is_none());
    s.set_file("Main", "import QtQuick\nItem { width: 20 }\n");
    s.set_file("Main", source);
    assert!(s.build().unwrap().is_none());
}

#[test]
fn a_patch_that_is_not_acknowledged_is_offered_again_from_the_same_base() {
    let mut s = session(&[("Main", "import QtQuick\nItem { width: 10 }\n")]);
    s.set_file("Main", "import QtQuick\nItem { width: 20 }\n");
    let first = s.build().unwrap().unwrap();
    s.reject(first.generation);
    let second = s.build().unwrap().unwrap();
    assert_eq!(second.base, 0);
    assert_eq!(second.generation, 2);
    assert_eq!(second.ops, first.ops);
}

/// Whether a text that makes a `Helper` compiles in `s` with no error.
/// It imports nothing: without Qt's table an import of QtQuick stands in
/// for any name, a `Helper` that is not there too.
fn makes_helper(s: &mut ReloadSession<QtTypeOracle>) -> bool {
    s.compile_text("inline", "Helper { }\n", &[])
        .is_ok_and(|compiled| !compiled.has_errors())
}

fn with_helper() -> ReloadSession<QtTypeOracle> {
    session(&[
        ("Main", "import QtQuick\nItem { width: 10 }\n"),
        ("Helper", "import QtQuick\nItem { }\n"),
    ])
}

#[test]
fn a_text_sees_the_files_the_application_runs_not_a_save_that_did_not_compile() {
    let mut s = with_helper();
    assert!(makes_helper(&mut s));
    s.remove_file("Helper");
    s.set_file("Main", "import QtQuick\nItem { width: }\n");
    assert!(s.build().is_err());
    assert!(makes_helper(&mut s), "the application still runs Helper");
    assert_eq!(s.source("Helper"), None, "the session keeps the save");
}

#[test]
fn a_text_sees_a_removed_file_until_the_application_takes_the_patch() {
    let mut s = with_helper();
    s.remove_file("Helper");
    let refused = s.build().unwrap().unwrap();
    assert!(makes_helper(&mut s), "not taken yet");
    s.reject(refused.generation);
    assert!(makes_helper(&mut s), "refused");
    let taken = s.build().unwrap().unwrap();
    s.ack(taken.generation);
    assert!(!makes_helper(&mut s), "taken");
}

#[test]
fn a_text_sees_a_file_saved_since_once_the_application_takes_it() {
    let mut s = session(&[("Main", "import QtQuick\nItem { width: 10 }\n")]);
    assert!(!makes_helper(&mut s));
    s.set_file("Helper", "import QtQuick\nItem { }\n");
    s.set_file("Main", "import QtQuick\nItem { Helper { } }\n");
    let p = s.build().unwrap().unwrap();
    s.ack(p.generation);
    assert!(makes_helper(&mut s));
}

fn faults(before: &str, after: &str) -> Vec<CompileFault> {
    let mut s = session(&[("Main", before)]);
    s.set_file("Main", after);
    s.build().expect_err("does not compile")
}

#[test]
fn a_syntax_error_names_its_file_and_line() {
    let f = faults(
        "import QtQuick\nItem { width: 10 }\n",
        "import QtQuick\nItem {\n  objectName: \"root\"\n  width: 20 +\n  property int taps: 0\n}\n",
    );
    assert_eq!(f[0].file, "Main.qml");
    assert_eq!(f[0].line, 5, "{f:?}");
}

#[test]
fn an_unknown_type_names_its_file_and_line() {
    let f = faults(
        "import QtQuick\nItem { width: 10 }\n",
        "import QtQuick\nItem {\n  width: 20\n  Rectangel {}\n}\n",
    );
    assert_eq!(f[0].file, "Main.qml");
    assert_eq!(f[0].line, 4, "{f:?}");
    assert!(f[0].message.contains("Rectangel"), "{f:?}");
}

#[test]
fn a_broken_file_is_tried_again_and_a_good_one_then_applies() {
    let mut s = session(&[("Main", "import QtQuick\nItem { width: 10 }\n")]);
    s.set_file("Main", "import QtQuick\nItem { width: }\n");
    assert!(s.build().is_err());
    assert!(s.build().is_err());
    s.set_file("Main", "import QtQuick\nItem { width: 30 }\n");
    let p = s.build().unwrap().unwrap();
    assert_eq!(p.base, 0);
    assert_eq!(p.ops.len(), 1);
}

fn lint(source: &str) -> Vec<String> {
    let s = session(&[
        ("Main", source),
        (
            "Counter",
            "import QtQuick\nItem { property int count: 0 }\n",
        ),
        ("Plain", "import QtQuick\nItem { }\n"),
    ]);
    let file = &s.live()["Main"];
    reload_lint::lint(file, &|key| s.live().get(key).map(|f| &**f))
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn the_lint_asks_for_ids_on_stateful_siblings_of_one_type() {
    let out = lint("import QtQuick\nItem {\n  TextInput { }\n  TextInput { }\n}\n");
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(
        out[0].starts_with("3:3: warning: 2 TextInput objects"),
        "{out:?}"
    );
}

#[test]
fn the_lint_says_what_goes_wrong_and_what_to_add() {
    let out = lint("import QtQuick\nItem {\n  Counter { }\n  Counter { }\n}\n");
    assert_eq!(
        out,
        [
            "3:3: warning: 2 Counter objects here have neither an id nor an objectName, so a reload \
          matches them by their order only: add, remove or move one and its state goes to \
          another. Give each an id or an objectName to keep its own state"
        ]
    );
}

#[test]
fn the_lint_is_quiet_about_ids_names_single_objects_and_stateless_types() {
    for source in [
        "import QtQuick\nItem { TextInput { id: a } TextInput { id: b } }\n",
        "import QtQuick\nItem { TextInput { objectName: \"a\" } TextInput { id: b } }\n",
        "import QtQuick\nItem { TextInput { } Rectangle { } Rectangle { } }\n",
        "import QtQuick\nItem { Plain { } Plain { } }\n",
    ] {
        assert!(lint(source).is_empty(), "{source}");
    }
}

#[test]
fn the_lint_sees_state_in_declared_properties_and_through_component_files() {
    let out = lint("import QtQuick\nItem { Counter { } Counter { } }\n");
    assert_eq!(out.len(), 1, "{out:?}");
    let out = lint("import QtQuick\nItem { Item { property int n } Item { } }\n");
    assert_eq!(out.len(), 1, "{out:?}");
}

#[test]
fn a_session_warns_with_the_lint() {
    let s = session(&[(
        "Main",
        "import QtQuick\nItem {\n  Timer { }\n  Timer { }\n}\n",
    )]);
    let w: Vec<&CompileFault> = s.warnings().map(|(_, w)| w).collect();
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!((w[0].file.as_str(), w[0].line), ("Main.qml", 3));
}

/// The first line of each warning the application runs at `generation`.
fn running(s: &ReloadSession<QtTypeOracle>, generation: u64) -> Vec<String> {
    s.running_warnings(generation)
        .map(|(_, w)| w.message.lines().next().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn the_warnings_that_run_are_those_of_the_patch_taken() {
    let two = "import QtQuick\nItem {\n  Timer { }\n  Timer { }\n}\n";
    let three = "import QtQuick\nItem {\n  Timer { }\n  Timer { }\n  Timer { }\n}\n";
    let four = "import QtQuick\nItem {\n  Timer { }\n  Timer { }\n  Timer { }\n  Timer { }\n}\n";
    let mut s = session(&[("Main", two)]);
    let at_start = s.generation();
    let starts = |w: &[String], n: &str| w.len() == 1 && w[0].starts_with(n);
    assert!(
        starts(&running(&s, at_start), "2 Timer"),
        "{:?}",
        running(&s, at_start)
    );

    // Built, not yet answered: the application still runs the start.
    s.set_file("Main", three);
    let refused = s.build().unwrap().unwrap();
    assert!(starts(&running(&s, at_start), "2 Timer"));
    // Applied, its answer on its way: the patch's.
    assert!(starts(&running(&s, refused.generation), "3 Timer"));
    // Refused: never what runs.
    s.reject(refused.generation);
    assert!(starts(&running(&s, at_start), "2 Timer"));
    assert!(starts(&running(&s, refused.generation), "2 Timer"));

    s.set_file("Main", four);
    let taken = s.build().unwrap().unwrap();
    s.ack(taken.generation);
    assert!(starts(&running(&s, taken.generation), "4 Timer"));
}

#[test]
fn a_session_over_a_directory_reads_it_and_reads_it_again() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Main.qml"), "import QtQuick\nItem { }\n").unwrap();
    let mut s = ReloadSession::open(dir.path(), QtTypeOracle).unwrap();
    s.start();
    assert_eq!(s.files().collect::<Vec<_>>(), ["Main"]);
    assert_eq!(
        s.key_of(&dir.path().join("sub/Thing.qml")).as_deref(),
        Some("sub/Thing")
    );
    assert_eq!(s.key_of(&dir.path().join("notes.txt")), None);

    std::fs::write(dir.path().join("Badge.qml"), "import QtQuick\nItem { }\n").unwrap();
    s.rescan().unwrap();
    let p = s.build().unwrap().unwrap();
    assert_eq!(
        p.ops,
        [ReloadOp::FileAdded {
            file: "Badge".into()
        }]
    );
}

#[test]
fn a_session_from_an_entry_has_what_it_reaches_and_reads_more_as_it_is_asked() {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("Main.qml", "import QtQuick\nItem { }\n");
    write("parts/Knob.qml", "import QtQuick\nItem { width: 7 }\n");
    write("pages/Page.qml", "import QtQuick\nItem { width: 3 }\n");
    // Nothing reaches it, so its mistake is nobody's.
    write("stray/Stray.qml", "import QtQuick\nItem { width: }\n");
    let mut s = ReloadSession::open_reaching(dir.path(), "Main", QtTypeOracle).unwrap();
    s.start();
    assert_eq!(s.files().collect::<Vec<_>>(), ["Main"]);
    assert_eq!(s.failures().count(), 0);

    // A save of a file nothing reaches is nothing to it.
    s.set_file("stray/Stray", "import QtQuick\nItem { width: }\n");
    assert_eq!(s.files().collect::<Vec<_>>(), ["Main"]);

    // A save that imports a directory reads it.
    let main = "import QtQuick\nimport \"parts\"\nItem { Knob { } }\n";
    write("Main.qml", main);
    s.set_file("Main", main);
    let p = s.build().unwrap().unwrap();
    assert_eq!(s.files().collect::<Vec<_>>(), ["Main", "parts/Knob"]);
    assert!(
        p.ops.contains(&ReloadOp::FileAdded {
            file: "parts/Knob".into()
        }),
        "{:?}",
        p.ops
    );
    s.ack(p.generation);

    // What the program asks for when it runs, a Loader's source.
    let page = s.provide("pages/Page").expect("there").expect("compiles");
    assert!(s.live().contains_key("pages/Page"));
    assert!(std::sync::Arc::ptr_eq(
        &page,
        &s.provide("pages/Page").unwrap().unwrap()
    ));
    assert!(s.provide("pages/Gone").is_none());
    assert!(s.provide("stray/Stray").unwrap().is_err());

    // It is the session's: a save of it is a patch of it alone.
    s.set_file("pages/Page", "import QtQuick\nItem { width: 4 }\n");
    let p = s.build().unwrap().unwrap();
    assert!(
        p.files.iter().all(|f| f.file.file == "pages/Page"),
        "{:?}",
        p.files.iter().map(|f| &f.file.file).collect::<Vec<_>>()
    );

    // A rescan keeps what was reached.
    s.ack(p.generation);
    s.rescan().unwrap();
    assert_eq!(
        s.files().collect::<Vec<_>>(),
        ["Main", "pages/Page", "parts/Knob", "stray/Stray"]
    );
}

#[test]
fn a_saved_file_of_a_selectors_directory_compiles_as_the_file_it_replaces() {
    let (one, two) = (
        "import QtQuick\nItem { property int n: 1 }\n",
        "import QtQuick\nItem { property int n: 2 }\n",
    );
    let mut s = ReloadSession::in_memory(QtTypeOracle);
    s.set_controls_style(Some(ljos_front::project::ControlsStyle {
        name: "Material".to_owned(),
        fallback: None,
    }));
    s.set_file("Badge", one);
    s.set_file("Main", "import QtQuick\nItem { Badge { } }\n");
    s.start();
    s.set_file("+Material/Badge", two);
    assert_eq!(s.source("Badge"), Some(two));
    assert!(s.files().all(|file| file != "+Material/Badge"));
    s.build().expect("compiles").expect("a change");
    let failed: Vec<&str> = s.failures().map(|(key, _)| key).collect();
    assert!(failed.is_empty(), "{failed:?} do not compile");
    s.remove_file("+Material/Badge");
    assert_eq!(s.source("Badge"), Some(one));
}

/// A session whose files are lowered to Ljós's API
/// ([`ReloadSession::set_compat`]).
fn lowered(files: &[(&str, &str)]) -> ReloadSession<QtTypeOracle> {
    let mut s = ReloadSession::in_memory(QtTypeOracle);
    for (key, source) in files {
        s.set_file(key, *source);
    }
    s.set_compat(true);
    s.start();
    let failed: Vec<&str> = s.failures().map(|(key, _)| key).collect();
    assert!(failed.is_empty(), "{failed:?} do not compile");
    s
}

/// The patch the session has now, acknowledged.
fn taken(s: &mut ReloadSession<QtTypeOracle>) -> ReloadPatch {
    let p = s.build().expect("compiles").expect("a change");
    s.ack(p.generation);
    p
}

#[test]
fn a_save_is_lowered_as_the_first_load_was() {
    let red = "import QtQuick\nItem { Rectangle { id: box; color: \"red\" } }\n";
    let blue = red.replace("red", "blue");
    let mut s = lowered(&[("Main", red)]);
    s.set_file("Main", blue.as_str());
    // Ljós's name for a Rectangle's `color`.
    assert_eq!(taken(&mut s).ops, [changed(key(&[id("box")]), "fill")]);
    assert_eq!(s.source("Main"), Some(blue.as_str()), "as it was written");

    s.set_file("Main", blue.as_str());
    assert!(s.build().expect("compiles").is_none(), "nothing changed");
}

#[test]
fn a_file_added_or_removed_leaves_the_others_lowered() {
    let main = "import QtQuick\nItem { Rectangle { id: box; color: \"red\" } }\n";
    let mut s = lowered(&[("Main", main)]);
    s.set_file("Badge", "import QtQuick\nItem { }\n");
    let badge = || "Badge".to_owned();
    assert_eq!(taken(&mut s).ops, [ReloadOp::FileAdded { file: badge() }]);
    s.remove_file("Badge");
    assert_eq!(taken(&mut s).ops, [ReloadOp::FileRemoved { file: badge() }]);
    s.set_file("Main", main.replace("red", "blue"));
    assert_eq!(taken(&mut s).ops, [changed(key(&[id("box")]), "fill")]);
}

#[test]
fn a_save_that_keeps_a_file_as_written_keeps_the_files_named_with_it() {
    let main = "import QtQuick\nItem { Tile { id: tile; color: \"blue\" } }\n";
    let tile = "import QtQuick\nRectangle { color: \"red\" }\n";
    let mut s = lowered(&[("Main", main), ("Tile", tile)]);
    // Ljós's API has no name for a WorkerScript.
    s.set_file(
        "Tile",
        "import QtQuick\nRectangle { color: \"red\"; WorkerScript { } }\n",
    );
    let kept = taken(&mut s);
    let of = |name: &str| {
        kept.ops.iter().any(|op| match op {
            // Qt's Rectangle again, which is another type than Ljós's.
            ReloadOp::TypeChanged { file, .. } => file == name,
            ReloadOp::PropertyChanged { file, property, .. } => file == name && property == "color",
            _ => false,
        })
    };
    assert!(of("Tile") && of("Main"), "{:?}", kept.ops);

    s.set_file("Tile", tile);
    let back = taken(&mut s);
    assert!(
        back.ops.iter().any(|op| {
            matches!(op, ReloadOp::PropertyChanged { file, property, .. }
                if file == "Main" && property == "fill")
        }),
        "{:?}",
        back.ops
    );
}

#[test]
fn the_rows_written_beside_a_lowered_file_are_not_a_script_of_the_project() {
    let table = "import QtQuick\nItem {\n  ListModel { id: fruits; ListElement { name: \"Pear\"; cost: 2 } ListElement { name: \"Fig\"; cost: 3 } }\n  ListView { model: fruits; delegate: Text { required property string name; text: name } }\n}\n";
    let mut s = lowered(&[("Main", table)]);
    let rows = "Main.rows.ts";
    assert!(
        format!("{:?}", s.live()).contains("Pear"),
        "the rows are in what runs"
    );
    assert_eq!(s.scripts().count(), 0);
    assert_eq!(s.source(rows), None);

    s.set_file("Main", table.replace("Pear", "Plum"));
    let p = taken(&mut s);
    assert_eq!(p.files.len(), 1);
    assert!(format!("{:?}", p.files[0].file).contains("Plum"));
    assert_eq!(s.scripts().count(), 0);

    // The author's own of that name: the file is kept, and the script is
    // theirs.
    let own = "export const rows = 1;\n";
    s.set_file(rows, own);
    taken(&mut s);
    assert_eq!(s.source(rows), Some(own));
    assert_eq!(s.scripts().collect::<Vec<_>>(), [(rows, own)]);
}

/// The error of reading a file whose bytes are no text.
fn not_text() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, "not text")
}

/// The files the next build of `s` is refused for, each with why.
fn refused(s: &mut ReloadSession<QtTypeOracle>) -> Vec<(String, String)> {
    let faults = s.build().expect_err("the build is held");
    faults.into_iter().map(|f| (f.file, f.message)).collect()
}

#[test]
fn a_text_compiled_while_a_script_cannot_be_read_leaves_the_build_held_for_it() {
    let uses = "import QtQuick\nimport \"logic.js\" as Logic\nItem { width: Logic.size() }\n";
    let mut s = session(&[
        ("logic.js", "function size() { return 10 }\n"),
        ("Main", uses),
    ]);
    // A save the application has not taken, and then one that is no text:
    // the text of the first gives way to what runs while a text compiles.
    s.set_file("logic.js", "function size() { return 20 }\n");
    assert!(s.set_unread("logic.js", std::path::Path::new("logic.js"), &not_text()));
    let held = [("logic.js".to_owned(), "not UTF-8".to_owned())];
    assert_eq!(refused(&mut s), held);
    let compiled = s.compile_text("inline", uses, &[]).expect("compiles");
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics);
    assert_eq!(refused(&mut s), held, "it still cannot be read");
}
