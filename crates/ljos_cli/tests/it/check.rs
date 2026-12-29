//! `ljos check`: what it says about a project, and with `--stats` how much
//! of it runs in the binding VM (ARCHITECTURE.md §5.4).

use std::{path::Path, process::Command};

fn ljos(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ljos"))
        .args(args)
        .output()
        .expect("ljos runs")
}

fn write(dir: &Path, name: &str, source: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, source).unwrap();
}

const MAIN: &str = r#"import QtQuick
Item {
    id: root
    property real a: 1
    property real b: a * 2 + 1
    property string label: a > 1 ? "many" : "one"
    property var parts: label.split("n")
    function log() { console.log(a) }
    onAChanged: b = a + 1
    onBChanged: console.log(b)
    Card { width: root.b }
}
"#;

const CARD: &str = r#"import QtQuick
Rectangle {
    property real margin: 4
    height: width / 2 + margin
}
"#;

#[test]
fn stats_gives_coverage_per_file_and_in_total_with_the_reasons() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Main.qml", MAIN);
    write(dir.path(), "Card.qml", CARD);
    let out = ljos(&["check", "--stats", dir.path().to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    let text = String::from_utf8_lossy(&out.stdout);
    let row = |name: &str| -> Vec<String> {
        text.lines()
            .find(|line| line.split_whitespace().next() == Some(name))
            .unwrap_or_else(|| panic!("no row for {name} in\n{text}"))
            .split_whitespace()
            .skip(1)
            .map(str::to_string)
            .collect()
    };
    // Bindings, handlers, functions, all, and the share of all.
    assert_eq!(row("Card"), ["1/1", "0/0", "0/0", "1/1", "100.0%"]);
    assert_eq!(row("Main"), ["3/4", "1/2", "0/1", "4/7", "57.1%"]);
    assert_eq!(row("total"), ["4/5", "1/2", "0/1", "5/8", "62.5%"]);
    assert!(text.contains("all        5 of 8 tier 1 (62.5%)"), "{text}");
    // The most common reason first, with the kinds of expression it is the
    // reason for: all, bindings, handlers, functions.
    let reasons: Vec<Vec<&str>> = text
        .lines()
        .skip_while(|line| *line != "tier 2, by construct")
        .skip(2)
        .take_while(|line| !line.is_empty())
        .map(|line| line.split_whitespace().collect())
        .collect();
    assert_eq!(
        reasons,
        [
            vec!["2", "0", "1", "1", "global", "function", "call"],
            vec!["1", "1", "0", "0", "method", "call"]
        ]
    );
    assert!(
        text.lines()
            .any(|line| line.ends_with("  global function call: console.log")),
        "{text}"
    );
}

#[test]
fn stats_lists_what_a_run_without_the_javascript_engine_refuses() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Main.qml",
        r#"import QtQuick
import "twice.js" as T
Item {
    property real a: 1
    property real b: a * 2
    property var parts: "a,b".replace(",", ";")
    property real c: T.twice(a)
    Card {}
}
"#,
    );
    write(dir.path(), "Card.qml", CARD);
    write(
        dir.path(),
        "twice.js",
        "var asked = 0\nfunction twice(x) { asked++; return x * 2 }\n",
    );
    // Reached from nothing: a run of `Main` never loads it.
    write(
        dir.path(),
        "Spare.qml",
        "import QtQuick\nItem { property var p: \"a\".replace(\",\", \";\") }\n",
    );
    let out = ljos(&["check", "--stats", dir.path().to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("needs the JavaScript engine: "))
        .collect();
    // Each at its place, with why neither tier 1 nor AOT code runs it; the
    // script by its name, as it writes a variable of its own. `a * 2` runs in
    // tier 1, `Card` needs nothing.
    assert_eq!(lines.len(), 3, "{text}");
    assert!(
        lines[0].starts_with("Main.qml:6:")
            && lines[0].contains(": binding: tier 1: method call")
            && lines[0].contains("; ahead of time: "),
        "{text}"
    );
    assert!(lines[1].starts_with("Main.qml:7:"), "{text}");
    assert!(
        lines[2].starts_with("Main.qml: needs the JavaScript engine: script ")
            && lines[2].contains("twice.js"),
        "{text}"
    );
    // Its own code still runs dynamically and is listed as such; only a run
    // of `Main` decides what the engine is needed for.
    assert!(
        text.contains("Spare.qml:2:24: runs dynamically: "),
        "{text}"
    );
    assert!(
        !lines.iter().any(|line| line.starts_with("Spare.qml")),
        "{text}"
    );
    assert!(text.contains("needs the JavaScript engine  3\n"), "{text}");
}

#[test]
fn the_toolkits_own_controls_need_no_javascript_engine() {
    let needs = |qml: &str| -> Vec<String> {
        let dir = format!("{}/../{qml}", env!("CARGO_MANIFEST_DIR"));
        let out = ljos(&["check", "--stats", &dir]);
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("tier 2, by construct"), "{qml}: {text}");
        text.lines()
            .filter(|line| line.contains("needs the JavaScript engine: "))
            .map(str::to_owned)
            .collect()
    };
    let controls = needs("ljos_controls/qml");
    assert!(controls.is_empty(), "{controls:#?}");
    // A link of a PDF page opens in the browser, which only a script can
    // ask for (`Qt.openUrlExternally`).
    let pages = needs("ljos_pdf/qml");
    assert_eq!(pages.len(), 3, "{pages:#?}");
    for page in ["PdfMultiPageView", "PdfPageView", "PdfScrollablePageView"] {
        let of_page = format!("QtQuick/Pdf/{page}.qml:");
        assert!(
            pages
                .iter()
                .any(|line| line.contains(&of_page) && line.contains(": signal handler: ")),
            "{page}: {pages:#?}"
        );
    }
}

#[test]
fn a_script_imported_two_ways_needs_the_javascript_engine_once() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Main.qml",
        r#"import QtQuick
import "twice.js" as T
import "./twice.js" as U
Item {
    property real a: 1
    property real c: T.twice(a) + U.twice(a)
}
"#,
    );
    write(
        dir.path(),
        "twice.js",
        "var asked = 0\nfunction twice(x) { asked++; return x * 2 }\n",
    );
    let out = ljos(&["check", "--stats", dir.path().to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    let text = String::from_utf8_lossy(&out.stdout);
    let scripts = text
        .lines()
        .filter(|line| line.contains("needs the JavaScript engine: script "))
        .count();
    assert_eq!(scripts, 1, "{text}");
}

/// Beside the engine the script has Rust, which stops where it is given a
/// record. A program without the engine has nothing to go on with there, so
/// its build refuses the script, and so does the check.
#[test]
fn a_script_with_rust_only_beside_the_javascript_engine_needs_it() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nimport \"bump.js\" as B\nItem {\n    id: root\n    \
         function next() { return B.bump(root) }\n}\n",
    );
    write(
        dir.path(),
        "bump.js",
        "export function bump(s) { s.n++; return s.n }\n",
    );
    let out = ljos(&["check", "--stats", dir.path().to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.lines().any(|line| {
            line.starts_with("Main.qml: needs the JavaScript engine: script ")
                && line.contains("bump.js")
        }),
        "{text}"
    );
}

#[test]
fn summary_leaves_the_files_out_and_top_bounds_the_reasons() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Main.qml", MAIN);
    write(dir.path(), "Card.qml", CARD);
    let dir = dir.path().to_str().unwrap();
    let out = ljos(&["check", "--stats", "--summary", "--top", "1", dir]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        !text.lines().any(|line| line.starts_with("Main ")),
        "{text}"
    );
    assert!(text.contains("global function call"), "{text}");
    assert!(!text.contains("method call"), "{text}");
}

#[test]
fn a_tree_of_projects_is_checked_project_by_project() {
    let dir = tempfile::tempdir().unwrap();
    // The same file name in two projects: neither sees the other's.
    write(dir.path(), "demos/one/Main.qml", CARD);
    write(dir.path(), "demos/two/Main.qml", MAIN);
    write(dir.path(), "demos/two/Card.qml", CARD);
    let out = ljos(&["check", "--stats", "--tree", dir.path().to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    let text = String::from_utf8_lossy(&out.stdout);
    for name in ["demos/one/Main", "demos/two/Main", "demos/two/Card"] {
        assert!(
            text.lines().any(|line| line.starts_with(name)),
            "no {name} in\n{text}"
        );
    }
    assert!(text.contains("files      3"), "{text}");
}

#[test]
fn without_stats_it_counts_and_a_mistake_fails_it() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Main.qml", CARD);
    let out = ljos(&["check", dir.path().to_str().unwrap()]);
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "1 files, 0 errors, 0 warnings"
    );

    write(
        dir.path(),
        "Broken.qml",
        "import QtQuick\nItem { width: }\n",
    );
    let out = ljos(&["check", "--stats", dir.path().to_str().unwrap()]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("Broken.qml:"), "{err}");
    // The numbers are still given: a file with a mistake compiles in part.
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("files      2"), "{text}");
    assert!(text.contains("all        1 of 1 tier 1"), "{text}");
}

#[test]
fn a_root_without_reaches_is_refused() {
    // `--root` only names where `--reaches` starts; a plain check reads
    // every file, so a root given to it would be silently ignored.
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Main.qml", CARD);
    let out = ljos(&["check", "--root", "Foo", dir.path().to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{err}");
    assert!(err.contains("--reaches"), "{err}");
}

/// A module's singleton written in QML is one object, as a project's is:
/// a file that declares one as an object is refused with Qt's words, where
/// it would otherwise make an object nothing of the declaration reaches
/// (#973).
#[test]
fn an_object_of_a_modules_singleton_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nimport Ljos.Design\nItem {\n    Colors { }\n}\n",
    );
    let out = ljos(&["check", dir.path().to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{err}");
    assert!(
        err.contains("Main.qml:4:5: error: Composite Singleton Type Colors is not creatable."),
        "{err}"
    );

    // A type of the module that is not a singleton is still made.
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nimport Ljos.Design\nRectangle {\n    MoveBehavior on x { }\n}\n",
    );
    let out = ljos(&["check", dir.path().to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
}
