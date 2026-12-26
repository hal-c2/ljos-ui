//! `ljos check` and the modules that are Ljós's own (`QtTest`, `Ljos`):
//! their types are known, and a name one of them does not have is reported
//! as it is for a type of Qt's.
//!
//! The types come from the one table the compiler reads; that it says what
//! the native types declare is `own_types.rs`'s to hold.

use std::{path::Path, process::Command};

fn write(dir: &Path, name: &str, source: &str) {
    std::fs::write(dir.join(name), source).unwrap();
}

/// What `ljos check` says of a project of one file: whether it passed, the
/// lines of its diagnostics, and its count.
fn check(name: &str, source: &str, more: &[&str]) -> (bool, Vec<String>, String) {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), name, source);
    let mut args = vec!["check"];
    args.extend(more);
    args.push(dir.path().to_str().unwrap());
    let out = Command::new(env!("CARGO_BIN_EXE_ljos"))
        .args(&args)
        .output()
        .expect("ljos runs");
    let lines = String::from_utf8_lossy(&out.stderr)
        .lines()
        .map(str::to_string)
        .collect();
    let count = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success(), lines, count)
}

const TEST: &str = r#"import QtQuick
import QtTest
TestCase {
    name: "Poke"
    when: windowShown
    Item { id: box; signal poked }
    SignalSpy { id: spy; target: box; signalName: "poked" }
    function test_poke() {
        box.poked()
        compare(spy.count, 1)
        verify(spy.valid)
        spy.clear()
    }
}
"#;

const BOUNDARY: &str = r#"import QtQuick
import Ljos
Item {
    ErrorBoundary {
        id: boundary
        maxRestarts: 2
        within: 1000
        catchExceptions: true
        onFailedChanged: console.log(failed, fault.kind, fault.message, fault.line, restarts)
        fallback: Rectangle {
            Timer { interval: 500; running: true; onTriggered: boundary.retry() }
        }
        Rectangle { }
    }
}
"#;

#[test]
fn a_test_case_and_a_signal_spy_are_types_with_their_members() {
    let (passed, lines, count) = check("tst_poke.qml", TEST, &[]);
    assert!(passed, "{lines:?}");
    assert_eq!(lines, [] as [&str; 0]);
    assert_eq!(count, "1 files, 0 errors, 0 warnings");
}

#[test]
fn an_error_boundary_is_a_type_with_its_members() {
    let (passed, lines, count) = check("Main.qml", BOUNDARY, &[]);
    assert!(passed, "{lines:?}");
    assert_eq!(lines, [] as [&str; 0]);
    assert_eq!(count, "1 files, 0 errors, 0 warnings");
}

#[test]
fn a_misspelt_member_of_a_type_of_qttest_is_a_warning() {
    let source = TEST
        .replace("when: windowShown", "wen: windowShown")
        .replace("signalName:", "signalNam:");
    let (passed, lines, count) = check("tst_poke.qml", &source, &[]);
    assert!(
        passed,
        "a name that is no member is not an error: {lines:?}"
    );
    assert_eq!(
        lines,
        [
            "tst_poke.qml:5:5: warning: `wen` is not a property of `TestCase`; did you mean \
             `when`? [unknown-property]",
            "tst_poke.qml:7:39: warning: `signalNam` is not a property of `SignalSpy`; did you \
             mean `signalName`? [unknown-property]",
        ]
    );
    assert_eq!(count, "1 files, 0 errors, 2 warnings");
}

#[test]
fn a_misspelt_member_of_a_type_of_ljos_is_a_warning() {
    let source = BOUNDARY
        .replace("maxRestarts: 2", "maxRestart: 2")
        .replace("onFailedChanged:", "onFailChanged:");
    let (passed, lines, count) = check("Main.qml", &source, &[]);
    assert!(
        passed,
        "a name that is no member is not an error: {lines:?}"
    );
    assert_eq!(
        lines,
        [
            "Main.qml:6:9: warning: `maxRestart` is not a property of `ErrorBoundary`; did you \
             mean `maxRestarts`? [unknown-property]",
            "Main.qml:9:9: warning: `onFailChanged` handles the signal `failChanged`, which \
             `ErrorBoundary` does not have; did you mean `onFailedChanged`? [unknown-signal]",
        ]
    );
    assert_eq!(count, "1 files, 0 errors, 2 warnings");
}

/// A name that is no member is found from the types, not by a lint: it is
/// what the file will fail on, so leaving the lints out keeps it.
#[test]
fn no_lint_keeps_what_is_no_member() {
    let source = BOUNDARY.replace("maxRestarts: 2", "maxRestart: 2");
    let (_, lines, count) = check("Main.qml", &source, &["--no-lint"]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with("[unknown-property]"), "{lines:?}");
    assert_eq!(count, "1 files, 0 errors, 1 warnings");
}

/// A module's types are those of a file that imports it and of no other.
#[test]
fn an_own_type_is_no_type_of_a_file_that_does_not_import_its_module() {
    for (name, source) in [
        ("tst_poke.qml", TEST.replace("import QtTest\n", "")),
        ("Main.qml", BOUNDARY.replace("import Ljos\n", "")),
    ] {
        let (passed, lines, _) = check(name, &source, &[]);
        assert!(!passed, "{lines:?}");
        assert!(
            lines
                .iter()
                .any(|line| line.contains("is not a type of anything the file imports")),
            "{lines:?}"
        );
    }
}

/// The program's own types: a gauge, and a `Text` that is not Qt's.
const GAUGES: &str = r#"{"format": 2, "modules": [{"uri": "App.Gauges", "versions": ["1.0"],
"types": [
  {"name": "Gauge", "since": "1.0", "base": "Item", "baseModule": "QtQuick",
   "creatable": true, "defaultProperty": null, "attached": null,
   "properties": [{"name": "value", "type": "real", "kind": "value", "readonly": false,
     "final": true, "required": false, "constant": false, "group": false,
     "notify": "valueChanged"}],
   "signals": [{"name": "tapped", "parameters": []}], "methods": []},
  {"name": "Text", "since": "1.0", "base": "Item", "baseModule": "QtQuick",
   "creatable": true, "defaultProperty": null, "attached": null,
   "properties": [{"name": "level", "type": "real", "kind": "value", "readonly": false,
     "final": true, "required": false, "constant": false, "group": false,
     "notify": "levelChanged"}],
   "signals": [], "methods": []}]}]}"#;

/// The findings of `ljos check` in a project of `files` that are of members,
/// without their places.
fn members(files: &[(&str, &str)], more: &[&str]) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    for (name, source) in files {
        write(dir.path(), name, source);
    }
    let out = Command::new(env!("CARGO_BIN_EXE_ljos"))
        .arg("check")
        .args(more)
        .arg(".")
        .current_dir(dir.path())
        .output()
        .expect("ljos runs");
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|line| line.contains("[unknown-property]") || line.contains("[unknown-signal]"))
        .map(|line| line.split_once(": ").expect("a place, then the finding").1)
        .map(str::to_owned)
        .collect()
}

/// How a name one of Qt's types lacks is reported: as an error where Qt's
/// table describes the type, and as a warning where only Ljós's own does,
/// which may lack what Qt has.
fn severity() -> &'static str {
    if qt_types::has_qt_table() {
        "error"
    } else {
        "warning"
    }
}

/// A module Ljós does not have, or has part of, hides nothing of the types
/// of the program's own table, however either is imported.
#[test]
fn a_module_that_stands_in_hides_no_member_of_the_program_s_types() {
    let stands_in = [
        "QtWebEngine",
        "QtLocation",
        "QtGraphs",
        "QtQuick3D.Helpers",
        "QtQuick3D.AssetUtils",
        "QtQuick3D.SpatialAudio",
    ];
    let told = format!(
        "{}: `widht` is not a property of `Item`; did you mean `width`? [unknown-property]",
        severity()
    );
    for uri in stands_in {
        for (gauges, module, name) in [
            ("App.Gauges", uri.to_owned(), "Gauge"),
            ("App.Gauges 1.0", format!("{uri} 1.0"), "Gauge"),
            ("App.Gauges as A", uri.to_owned(), "A.Gauge"),
            ("App.Gauges 1.0 as A", format!("{uri} as W"), "A.Gauge"),
            ("App.Gauges as A", format!("{uri} as A"), "A.Gauge"),
        ] {
            for imports in [
                format!("import {gauges}\nimport {module}"),
                format!("import {module}\nimport {gauges}"),
            ] {
                let main = |property: &str| {
                    format!(
                        "import QtQuick\n{imports}\nItem {{\n\
                         {name} {{ {property}: 3; onTapped: value = 0 }}\n\
                         Item {{ widht: 4 }}\n}}\n"
                    )
                };
                let table = ("ljostypes.json", GAUGES);
                let found = members(&[table, ("Main.qml", &main("value"))], &[]);
                assert_eq!(found, [told.as_str()], "{imports}");
                // What the type does not have is still an error, from the
                // compiler, which reads the table.
                let found = members(&[table, ("Main.qml", &main("valu"))], &[]);
                assert!(
                    found.len() == 2 && found.iter().any(|line| line.starts_with("error: `valu`")),
                    "{imports}: {found:?}"
                );
            }
        }
    }
}

/// A type of the program's table is known by its module, so one of Qt's of
/// the same name is not what a file that imports it means, and is what one
/// that names it by an alias does.
#[test]
fn a_type_of_the_program_s_is_not_qt_s_of_the_same_name() {
    let own = "import QtQuick\nimport App.Gauges\nText { level: 3 }\n";
    let files = [("ljostypes.json", GAUGES), ("Main.qml", own)];
    assert_eq!(members(&files, &[]), [] as [&str; 0]);

    let both = "import QtQuick\nimport App.Gauges as A\nItem {\n\
                A.Text { level: 3 }\nText { level: 3 }\n}\n";
    let files = [("types.json", GAUGES), ("Main.qml", both)];
    assert_eq!(
        members(&files, &["--types", "types.json"]),
        [format!(
            "{}: `level` is not a property of `Text` [unknown-property]",
            severity()
        )]
    );
}

/// The compiler and the front end both find a member a value does not have:
/// one line says it, with what was meant.
#[test]
fn a_member_a_value_does_not_have_is_said_once() {
    for (written, told) in [
        ("f.pixelSiz: 3", "`pixelSiz` is not a property of `f`"),
        ("f { pixelSiz: 3 }", "`pixelSiz` is not a property of `f`"),
        (
            "Text { font.pixelSiz: 3 }",
            "`pixelSiz` is not a property of `font`",
        ),
    ] {
        let main = format!("import QtQuick\nItem {{\nproperty font f\n{written}\n}}\n");
        let found = members(&[("Main.qml", &main)], &[]);
        let severity = severity();
        let told = format!("{severity}: {told}; did you mean `pixelSize`? [unknown-property]");
        assert_eq!(found, [told], "{written}");
    }
}

/// Two walks know what a path comes to, the compiler's and the front end's,
/// and what one says at the place, or in the words, of the other is told
/// twice. Every way to write a path that is wrong is told once, whichever
/// table describes the types.
#[test]
fn a_path_that_is_wrong_is_told_once() {
    let main = |written: &str| {
        format!(
            "import QtQuick\nimport QtQuick.Layouts\nItem {{\nproperty rect area\n\
             property font label\nproperty int count\nproperty var any\n\
             property list<Item> several\nproperty Item held\n\
             readonly property font shut: label\nreadonly property int three: 3\n\
             Text {{ id: title }}\n{written}\n}}\n"
        )
    };
    let (passed, lines, _) = check("Main.qml", &main(""), &["--no-lint"]);
    assert!(passed && lines.is_empty(), "{lines:?}");

    let mut wrong = Vec::new();
    for written in [
        // A name a value does not have.
        "area.sparkle: 1",
        "label.sparkle: 1",
        "label.sparkle.deep: 1",
        "label.onSparkle: {}",
        "label { sparkle: 1 }",
        "Text { font.sparkle: 1 }",
        "Rectangle { color.sparkle: 1 }",
        "Behavior on label.sparkle { NumberAnimation { } }",
        "label { Behavior on sparkle { NumberAnimation { } } }",
        "states: State { PropertyChanges { title.font.sparkle: 1 } }",
        "states: State { PropertyChanges { target: title; font.sparkle: 1 } }",
        // One an object does not have, or what a type attaches.
        "sparkle: 1",
        "sparkle.deep: 1",
        "onSparkle: {}",
        "anchors.sparkle: 1",
        "held.sparkle: 1",
        "Rectangle { border.sparkle: 1 }",
        "Layout.sparkle: 1",
        "Keys.onSparkle: {}",
        // One given through a type that attaches nothing.
        "RowLayout.fillWidth: true",
        "RowLayout.onFillWidthChanged: {}",
        "RowLayout { fillWidth: true }",
        "TreeView.sparkle: 1",
        "Row.isFirstItem: true",
        "RowLayout.deep.onSparkle: {}",
        "RowLayout.onSparkle.deep: 1",
        "states: State { PropertyChanges { title.sparkle: 1 } }",
        // One given to what has no members.
        "label.pixelSize.sparkle: 1",
        "label { pixelSize.sparkle: 1 }",
        "label { pixelSize { sparkle: 1 } }",
        "count.sparkle: 1",
        "any.sparkle: 1",
        "several.sparkle: 1",
        "data.sparkle: 1",
        "states.sparkle: 1",
        "Text { text.sparkle: 1 }",
        "Rectangle { border.width.sparkle: 1 }",
        "Layout.fillWidth.sparkle: 1",
        "Behavior on label.pixelSize.sparkle { NumberAnimation { } }",
        "states: State { PropertyChanges { title.font.pixelSize.sparkle: 1 } }",
        // One given through what no file may write.
        "shut.sparkle: 1",
        "shut.pixelSize: 1",
        "shut.pixelSize.sparkle: 1",
        "three.sparkle: 1",
        "childrenRect.sparkle: 1",
        "childrenRect { sparkle: 1 }",
        "Rectangle { implicitWidth.sparkle: 1 }",
        "Behavior on shut.sparkle { NumberAnimation { } }",
        "Behavior on childrenRect.sparkle { NumberAnimation { } }",
        "states: State { PropertyChanges { title.childrenRect.sparkle: 1 } }",
    ] {
        let (_, lines, _) = check("Main.qml", &main(written), &["--no-lint"]);
        let told: Vec<&String> = lines
            .iter()
            .filter(|line| line.starts_with("Main.qml:"))
            .collect();
        if told.len() != 1 {
            wrong.push(format!("{written}: {told:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
