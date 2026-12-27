//! `ljos migrate`: what it says, what it writes, and that what it writes
//! compiles as the files did (docs/DIALECT.md §8).

use std::{path::Path, process::Command};

fn ljos(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ljos"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("ljos runs");
    (
        out.status.code().expect("ljos exits"),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn write(dir: &Path, name: &str, source: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, source).unwrap();
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

// Qt's JavaScript the checker of Ljós's API refuses: `==`, `var`, `null`
// and a number as a condition.
const SWATCH: &str = "import QtQuick
Rectangle {
    property real level: 0
    color: level == 0 ? \"red\" : \"green\"
    function clear() { var was = level; if (level) { level = null } }
}
";

// `WorkerScript` has no name in Ljós's API, so this file is kept, and so is
// the `Button` it binds `color` on, which Ljós calls `fill`.
const MAIN: &str = "import QtQuick
Item {
    Button { color: \"blue\" }
    WorkerScript { }
}
";

const BUTTON: &str = "import QtQuick\nRectangle { color: \"red\" }\n";

#[test]
fn a_dry_run_says_what_it_would_do_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Swatch.qml", SWATCH);
    let (status, out, err) = ljos(dir.path(), &["migrate", "app"]);
    assert_eq!(status, 0, "{err}");
    assert_eq!(
        out,
        "would lower app/Swatch.qml (2 edits)\n\
         scripts of app/Swatch.qml stay JavaScript: typed, ljos check finds 4\n\
         would rename app/Swatch.qml to Swatch.ljos; files outside . were not looked in\n\
         1 files, 1 lowered, 0 kept\n"
    );
    assert_eq!(read(dir.path(), "app/Swatch.qml"), SWATCH);
}

#[test]
fn a_migrated_file_compiles_as_the_file_did() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Swatch.qml", SWATCH);
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{err}");
    assert_eq!(
        out,
        "lowered app/Swatch.qml (2 edits)\n\
         scripts of app/Swatch.qml stay JavaScript: typed, ljos check finds 4\n\
         renamed app/Swatch.qml to Swatch.ljos; files outside . were not looked in\n\
         1 files, 1 lowered, 0 kept\n"
    );
    let written = read(dir.path(), "app/Swatch.ljos");
    // The pragma takes a line of its own.
    assert_eq!(written.lines().count(), SWATCH.lines().count() + 1);
    assert!(
        written.starts_with("pragma Scripts: JavaScript\nimport Ljos.Ui\n"),
        "{written}"
    );
    assert!(written.contains("    fill: level == 0"), "{written}");
    let (status, out, err) = ljos(dir.path(), &["check", "app"]);
    assert_eq!(status, 0, "{out}{err}");
    // Taking the pragma out is how the file is typed: the checker then says
    // what to change.
    let typed = written.replace("pragma Scripts: JavaScript\n", "");
    write(dir.path(), "app/Swatch.ljos", &typed);
    let (status, _, err) = ljos(dir.path(), &["check", "app"]);
    assert_ne!(status, 0);
    assert!(err.contains("[ts-loose-equality]"), "{err}");
}

/// Scripts that already keep the checker's rules are left typed: the
/// pragma would only turn rules off that the file keeps.
#[test]
fn a_file_whose_scripts_keep_the_rules_is_written_typed() {
    let dir = tempfile::tempdir().unwrap();
    let typed = SWATCH.replace("level == 0", "level === 0").replace(
        "var was = level; if (level) { level = null }",
        "if (level !== 0) { level = 0 }",
    );
    write(dir.path(), "app/Swatch.qml", &typed);
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{err}");
    assert_eq!(
        out,
        "lowered app/Swatch.qml (2 edits)\nrenamed app/Swatch.qml to Swatch.ljos; files outside . were not looked in\n1 files, 1 lowered, 0 kept\n"
    );
    let written = read(dir.path(), "app/Swatch.ljos");
    assert!(
        written.starts_with("import Ljos.Ui\nRectangle {\n"),
        "{written}"
    );
    let (status, out, err) = ljos(dir.path(), &["check", "app"]);
    assert_eq!(status, 0, "{out}{err}");
}

/// A file in Ljós's API is nothing to migrate, and a migrated file is one:
/// running the command again changes nothing. A `.ljos` file is not one
/// `migrate` reads: what it migrates is Qt's QML, in `.qml` files.
#[test]
fn a_file_in_ljos_api_is_left_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let ljos_api = "import Ljos.Ui\nimport Ljos.Layout\nRectangle { fill: \"red\"; Column { } }\n";
    write(dir.path(), "app/Main.ljos", ljos_api);
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{err}");
    assert_eq!(out, "0 files, 0 lowered, 0 kept\n");
    assert_eq!(read(dir.path(), "app/Main.ljos"), ljos_api);
}

/// QML compares `low < mid > (high)`, and the TypeScript of the `.ljos` file
/// it becomes calls `low<mid>`.
#[test]
fn a_comparison_is_one_in_the_file_s_new_name() {
    let dir = tempfile::tempdir().unwrap();
    let file = |value: &str| {
        format!(
            "import Ljos.Ui\n\nItem {{\n    id: root\n    property int low: 1\n    property int mid: 2\n    property int high: 3\n    readonly property var both: [{value} > (root.low)]\n}}\n"
        )
    };
    let written = file("root.low < root.mid, root.high");
    write(dir.path(), "Marks.qml", &written);
    let (status, _, err) = ljos(dir.path(), &["migrate", "Marks.qml"]);
    assert_eq!(status, 0, "{err}");
    assert_eq!(read(dir.path(), "Marks.qml"), written);
    let (status, _, err) = ljos(dir.path(), &["migrate", "--write", "Marks.qml"]);
    assert_eq!(status, 0, "{err}");
    let marks = file("(root.low < root.mid), root.high");
    assert_eq!(read(dir.path(), "Marks.ljos"), marks);

    // One that is a `.ljos` file has TypeScript's already.
    let made = file("new Map<string, number>(), root.high");
    write(dir.path(), "Made.ljos", &made);
    ljos(dir.path(), &["migrate", "--write", "Made.ljos"]);
    assert_eq!(read(dir.path(), "Made.ljos"), made);
}

/// A module of Ljós's own beside Qt's is in Ljós's API already: its import
/// stays as it is written, and what the file names of it keeps its names.
#[test]
fn a_ljos_module_beside_qt_s_stays_and_the_rest_is_lowered() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "app/Main.qml",
        "import QtQuick\nimport Ljos.Design\nRectangle { color: Colors.canvas }\n",
    );
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{err}");
    assert_eq!(
        out,
        "lowered app/Main.qml (2 edits)\nrenamed app/Main.qml to Main.ljos; files outside . were not looked in\n1 files, 1 lowered, 0 kept\n"
    );
    assert_eq!(
        read(dir.path(), "app/Main.ljos"),
        "import Ljos.Ui\nimport Ljos.Design\nRectangle { fill: Colors.canvas }\n"
    );
    let (status, out, err) = ljos(dir.path(), &["check", "app"]);
    assert_eq!(status, 0, "{out}{err}");
}

/// Beside Qt's modules, a Ljós module the pass writes for them keeps the
/// file as it was: its types would stand for Qt's, whose members are then
/// not renamed, and the lowered file would import it twice. A file that
/// imports `Ljos.Ui` is in Ljós's API, so what it is told to rewrite is
/// the Qt import (features/language/ljos-files.feature).
#[test]
fn a_ljos_module_the_pass_writes_beside_qt_s_keeps_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let ui = "import QtQuick\nimport Ljos.Ui\nRectangle { color: \"red\" }\n";
    let layout = "import QtQuick\nimport Ljos.Layout\nColumn { }\n";
    write(dir.path(), "app/Main.qml", ui);
    write(dir.path(), "app/Stack.qml", layout);
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{err}");
    assert_eq!(
        out,
        "kept app/Main.qml:1:1: it imports `QtQuick` beside Ljós's API, which a `.ljos` file does not: `Ljos.Ui` takes its place, under names of its own; write what it names in Ljós's API, then migrate it\n\
         kept app/Stack.qml:2:1: it imports `Ljos.Layout` beside Qt's modules, which lower to it\n\
         2 files, 0 lowered, 2 kept\n"
    );
    assert_eq!(read(dir.path(), "app/Main.qml"), ui);
    assert_eq!(read(dir.path(), "app/Stack.qml"), layout);
}

/// What a `Slot` sets that no item has is not lowered away: the lowered
/// file keeps it, and the checker names it, as on any item.
#[test]
fn a_name_a_slot_has_not_is_left_for_check_to_name() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "app/Main.qml",
        "import QtQuick\nimport Ljos.Blocks\nColumn { Slot { name: \"x\"; bogus: 1 } }\n",
    );
    let (status, _, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{err}");
    assert!(read(dir.path(), "app/Main.ljos").contains("Slot { name: \"x\"; bogus: 1 }"));
    let (_, out, err) = ljos(dir.path(), &["check", "app"]);
    assert!(
        format!("{out}{err}")
            .contains("warning: `bogus` is not a property of `Slot` [unknown-property]"),
        "{out}{err}"
    );
}

/// `Ljos.Blocks`, what a shell is built of, is a module of Ljós's own as
/// `Ljos.Design` is: a shell written against QtQuick beside it is lowered,
/// and its `Slot`s are carried over as they are written.
#[test]
fn a_shell_of_blocks_beside_qt_s_is_lowered() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "app/Main.qml",
        "import QtQuick\nimport Ljos.Blocks\nColumn { Slot { name: \"x\" } }\n",
    );
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{err}");
    assert_eq!(
        out,
        "lowered app/Main.qml (1 edits)\nrenamed app/Main.qml to Main.ljos; files outside . were not looked in\n1 files, 1 lowered, 0 kept\n"
    );
    assert_eq!(
        read(dir.path(), "app/Main.ljos"),
        "import Ljos.Ui\nimport Ljos.Layout\nimport Ljos.Blocks\nColumn { Slot { name: \"x\" } }\n"
    );
    let (status, out, err) = ljos(dir.path(), &["check", "app"]);
    assert_eq!(status, 0, "{out}{err}");
}

#[test]
fn a_kept_file_keeps_the_files_it_names_and_says_where() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Main.qml", MAIN);
    write(dir.path(), "app/Button.qml", BUTTON);
    write(dir.path(), "other/Lone.qml", BUTTON);
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app", "other"]);
    assert_eq!(status, 0, "{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert!(
        lines.contains(
            &"kept app/Button.qml:1:1: `Main.qml` is left as it is and binds `color` on it, which Ljós's `Rectangle` calls `fill`: rename it there as this file is lowered"
        ),
        "{out}"
    );
    assert!(
        lines.iter().any(|line| line.starts_with(
            "kept app/Main.qml:4:5: `WorkerScript` has no name in Ljós's API: a `Worker` takes its place"
        )),
        "{out}"
    );
    assert!(lines.contains(&"lowered other/Lone.qml (2 edits)"), "{out}");
    assert_eq!(lines.last(), Some(&"3 files, 1 lowered, 2 kept"));
    assert_eq!(read(dir.path(), "app/Main.qml"), MAIN);
    assert_eq!(read(dir.path(), "app/Button.qml"), BUTTON);
}

/// A file named by its bare name is of the project of the directory the
/// command runs in: the files beside it are read for what their roots are.
#[test]
fn a_bare_file_name_is_of_the_project_it_is_run_in() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem {\n    Button { color: \"blue\" }\n}\n",
    );
    write(dir.path(), "Button.qml", BUTTON);
    let (status, out, err) = ljos(
        dir.path(),
        &["migrate", "--write", "Main.qml", "Button.qml"],
    );
    assert_eq!(status, 0, "{out}{err}");
    assert!(out.ends_with("2 files, 2 lowered, 0 kept\n"), "{out}");
    // `Button`'s root is a Rectangle: its `color` is the API's `fill`.
    assert!(
        read(dir.path(), "Main.ljos").contains("Button { fill: \"blue\" }"),
        "{}",
        read(dir.path(), "Main.ljos")
    );
}

/// The group is the same whether the files are named by a relative or an
/// absolute path.
#[test]
fn an_absolute_path_groups_as_a_relative_one() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Main.qml", MAIN);
    write(dir.path(), "app/Button.qml", BUTTON);
    let absolute = dir.path().join("app");
    let (status, out, err) = ljos(dir.path(), &["migrate", absolute.to_str().unwrap()]);
    assert_eq!(status, 0, "{err}");
    assert!(out.ends_with("2 files, 0 lowered, 2 kept\n"), "{out}");
}

/// A directory nothing in it can be written in, nor its `Lone.qml`, for as
/// long as this is held. It is writable again however the test ends, or the
/// temporary directory it is in could not be removed.
#[cfg(unix)]
struct Locked(std::path::PathBuf);

#[cfg(unix)]
impl Locked {
    fn new(dir: std::path::PathBuf) -> Self {
        let locked = Self(dir);
        locked.allow(0o555, 0o444).unwrap();
        locked
    }

    fn allow(&self, dir: u32, file: u32) -> std::io::Result<()> {
        use std::{fs::Permissions, os::unix::fs::PermissionsExt as _};
        std::fs::set_permissions(&self.0, Permissions::from_mode(dir))?;
        std::fs::set_permissions(self.0.join("Lone.qml"), Permissions::from_mode(file))
    }
}

#[cfg(unix)]
impl Drop for Locked {
    fn drop(&mut self) {
        let _ = self.allow(0o755, 0o644);
    }
}

#[cfg(unix)]
#[test]
fn a_file_it_cannot_read_or_write_is_status_2_and_the_rest_are_still_done() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Swatch.qml", SWATCH);
    write(dir.path(), "locked/Lone.qml", BUTTON);
    let _locked = Locked::new(dir.path().join("locked"));
    let (status, out, err) = ljos(
        dir.path(),
        &["migrate", "--write", "app", "locked", "missing.qml"],
    );
    assert_eq!(status, 2, "{out}{err}");
    assert!(err.contains("missing.qml: "), "{err}");
    assert!(err.contains("locked/Lone.qml: "), "{err}");
    assert!(out.contains("lowered app/Swatch.qml (2 edits)"), "{out}");
    assert!(read(dir.path(), "app/Swatch.ljos").contains("import Ljos.Ui"));
}

/// The report says what was done: a file whose write failed is not
/// lowered, in the count or in the JSON, though the pass lowered it.
#[cfg(unix)]
#[test]
fn a_file_whose_write_failed_is_reported_failed_not_lowered() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Swatch.qml", SWATCH);
    write(dir.path(), "locked/Lone.qml", BUTTON);
    let locked = Locked::new(dir.path().join("locked"));
    // A process that writes past permissions (root, CAP_DAC_OVERRIDE)
    // lowers it anyway, so the case cannot be made.
    if std::fs::write(locked.0.join(".probe"), "").is_ok() {
        eprintln!(
            "skipped: {} can still be written by this process",
            locked.0.display()
        );
        return;
    }
    let (status, out, err) = ljos(
        dir.path(),
        &[
            "migrate",
            "--write",
            "--json",
            "report.json",
            "app",
            "locked",
        ],
    );
    assert_eq!(status, 2, "{out}{err}");
    assert!(err.contains("locked/Lone.qml: "), "{err}");
    assert!(out.ends_with("2 files, 1 lowered, 0 kept\n"), "{out}");
    let report: serde_json::Value = serde_json::from_str(&read(dir.path(), "report.json")).unwrap();
    assert_eq!(report["lowered"], 1, "{report}");
    let entries = report["report"].as_array().unwrap();
    let of = |name: &str| {
        entries
            .iter()
            .find(|e| e["file"].as_str().is_some_and(|f| f.ends_with(name)))
            .unwrap_or_else(|| panic!("{name} is not in {report}"))
    };
    assert_eq!(of("Swatch.qml")["status"], "lowered", "{report}");
    assert_eq!(of("Lone.qml")["status"], "failed", "{report}");
    assert!(
        of("Lone.qml")["error"]
            .as_str()
            .is_some_and(|e| !e.is_empty()),
        "{report}"
    );
}

const USED: &str = "import QtQuick\nRectangle { }\n";
const USER: &str = "import QtQuick\nItem { Swatch { color: \"red\" } }\n";

/// Makes `name` read-only. `ljos` goes by the permissions, not by whether a
/// write would be let through, so root is refused as anyone is.
fn read_only(dir: &Path, name: &str) {
    let path = dir.join(name);
    let mut permissions = std::fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&path, permissions).unwrap();
}

/// The names in `dir/app`, so what is left beside the files is seen.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir.join("app"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A file that cannot be written stays Qt's, so the file that uses it is
/// lowered as beside a kept one: `color` is still its name there.
#[test]
fn a_file_that_cannot_be_written_is_qt_s_to_the_file_that_uses_it() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Swatch.qml", USED);
    write(dir.path(), "app/Main.qml", USER);
    read_only(dir.path(), "app/Swatch.qml");
    for flags in [&["migrate", "app"][..], &["migrate", "--write", "app"]] {
        let (status, out, err) = ljos(dir.path(), flags);
        assert_eq!(status, 2, "{out}{err}");
        assert_eq!(err, "app/Swatch.qml: the file is read-only\n", "{out}");
        assert!(out.contains("app/Main.qml (1 edits)"), "{out}");
        assert!(out.ends_with("2 files, 1 lowered, 0 kept\n"), "{out}");
    }
    assert_eq!(names(dir.path()), ["Main.ljos", "Swatch.qml"]);
    assert_eq!(read(dir.path(), "app/Swatch.qml"), USED);
    let main = read(dir.path(), "app/Main.ljos");
    assert!(main.contains("Swatch { color: \"red\" }"), "{main}");
}

/// The other way round, the file it binds a renamed name on is kept with
/// it, and a file neither uses is lowered.
#[test]
fn a_file_that_cannot_be_written_keeps_the_file_it_uses() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Swatch.qml", USED);
    write(dir.path(), "app/Main.qml", USER);
    write(dir.path(), "app/Lone.qml", USED);
    read_only(dir.path(), "app/Main.qml");
    let (status, out, err) = ljos(
        dir.path(),
        &["migrate", "--write", "--json", "report.json", "app"],
    );
    assert_eq!(status, 2, "{out}{err}");
    assert_eq!(err, "app/Main.qml: the file is read-only\n", "{out}");
    assert!(out.contains("kept app/Swatch.qml:1:1: "), "{out}");
    assert!(out.ends_with("3 files, 1 lowered, 1 kept\n"), "{out}");
    assert_eq!(names(dir.path()), ["Lone.ljos", "Main.qml", "Swatch.qml"]);
    assert_eq!(read(dir.path(), "app/Main.qml"), USER);
    assert_eq!(read(dir.path(), "app/Swatch.qml"), USED);
    let report: serde_json::Value = serde_json::from_str(&read(dir.path(), "report.json")).unwrap();
    let mut said: Vec<_> = (report["report"].as_array().unwrap().iter())
        .map(|e| (e["file"].as_str().unwrap(), e["status"].as_str().unwrap()))
        .collect();
    said.sort_unstable();
    assert_eq!(
        said,
        [
            ("app/Lone.qml", "lowered"),
            ("app/Main.qml", "failed"),
            ("app/Swatch.qml", "kept"),
        ]
    );
}

/// A file whose name another file gives, where that one cannot be written
/// or read, could be written and not renamed: it is left as it is.
#[test]
fn a_file_whose_name_cannot_be_rewritten_is_left_as_it_is() {
    const QMLDIR: &str = "module Shapes\nSwatch 1.0 Swatch.qml\n";
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Swatch.qml", USED);
    write(dir.path(), "app/qmldir", QMLDIR);
    read_only(dir.path(), "app/qmldir");
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 2, "{out}{err}");
    assert!(
        err.ends_with(
            "app/qmldir: the file is read-only; app/Swatch.qml, which it names, is left as it is\n"
        ),
        "{err}"
    );
    assert_eq!(out, "1 files, 0 lowered, 0 kept\n");
    assert_eq!(names(dir.path()), ["Swatch.qml", "qmldir"]);
    assert_eq!(read(dir.path(), "app/Swatch.qml"), USED);

    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Swatch.qml", USED);
    std::fs::write(dir.path().join("app/odd.js"), [b'/', b'/', 0xff, 0xfe]).unwrap();
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 2, "{out}{err}");
    assert!(err.contains("app/odd.js"), "{err}");
    assert!(err.contains("app/Swatch.qml is left as it is"), "{err}");
    assert_eq!(out, "1 files, 0 lowered, 0 kept\n");
    assert_eq!(names(dir.path()), ["Swatch.qml", "odd.js"]);
    assert_eq!(read(dir.path(), "app/Swatch.qml"), USED);
}

/// Every file is written before one is renamed, so the new name a rename
/// gives in another lowered file is not written over.
#[test]
fn a_new_name_is_in_the_lowered_file_that_gives_it() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Card.qml", USED);
    write(
        dir.path(),
        "app/Main.qml",
        "import QtQuick\nItem {\n    property url at: \"Card.qml\"\n    Card { }\n}\n",
    );
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{out}{err}");
    assert!(
        out.contains("renamed app/Card.qml to Card.ljos, and what names it in app/Main.qml;"),
        "{out}"
    );
    let main = read(dir.path(), "app/Main.ljos");
    assert!(main.contains("property url at: \"Card.ljos\""), "{main}");
    assert_eq!(names(dir.path()), ["Card.ljos", "Main.ljos"]);
}

/// A write that fails once files are in their place, as on a disk that
/// fills: every file is put back, whole and under its own name, so no
/// half of a program is lowered.
#[cfg(unix)]
#[test]
fn a_write_that_fails_part_way_leaves_every_file_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["app/A.qml", "app/B.qml", "app/C.qml"] {
        write(dir.path(), name, USED);
    }
    // Each new name is a byte longer. One or two fit in the 1024 bytes the
    // limit below lets a file hold, the third does not.
    let listed = "module Shapes\nA 1.0 A.qml\nB 1.0 B.qml\nC 1.0 C.qml\n#";
    let qmldir = format!("{listed}{}\n", "-".repeat(1022 - listed.len() - 1));
    assert_eq!(qmldir.len(), 1022);
    write(dir.path(), "app/qmldir", &qmldir);
    // As in `an_importer_it_cannot_write_leaves_every_file_as_it_was`.
    let run = Command::new("bash")
        .arg("-c")
        .arg("trap '' XFSZ; ulimit -f 1; exec \"$0\" migrate --write app")
        .arg(env!("CARGO_BIN_EXE_ljos"))
        .current_dir(dir.path())
        .output()
        .expect("bash runs");
    let (out, err) = (
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr),
    );
    assert_eq!(run.status.code(), Some(2), "{out}{err}");
    assert!(err.contains("app/qmldir: "), "{err}");
    assert!(
        err.ends_with("no file is lowered: what was written is put back as it was\n"),
        "{err}"
    );
    assert_eq!(out, "3 files, 0 lowered, 0 kept\n");
    assert_eq!(names(dir.path()), ["A.qml", "B.qml", "C.qml", "qmldir"]);
    for name in ["app/A.qml", "app/B.qml", "app/C.qml"] {
        assert_eq!(read(dir.path(), name), USED);
    }
    assert_eq!(read(dir.path(), "app/qmldir"), qmldir);
}

/// A file in Ljós's API that imports one of Qt's modules whose types Ljós
/// has under their names.
const MIXED: &str = "import Ljos.Ui\nimport QtQuick.Effects\nMultiEffect { shadowEnabled: true; property url at: \"Z.qml\" }\n";

/// Such a file is written with its import taken out before any file is
/// renamed, so the new name of one after it is in the text written.
#[test]
fn a_new_name_is_in_the_file_whose_import_is_taken_out() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/A.qml", MIXED);
    write(dir.path(), "app/Z.qml", USED);
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{out}{err}");
    assert_eq!(names(dir.path()), ["A.ljos", "Z.ljos"]);
    let a = read(dir.path(), "app/A.ljos");
    assert!(a.contains("property url at: \"Z.ljos\""), "{a}");
    assert!(!a.contains("QtQuick.Effects"), "{a}");
}

/// Everything a run writes is put back with the files it lowers: a file
/// already in Ljós's API it writes or only renames, the module it renames
/// to `.lts` with what imports it, and `tsconfig.json`. Nor does it say it
/// did any of it, or leave the generated `.ljos/`.
#[cfg(unix)]
#[test]
fn a_write_that_fails_part_way_leaves_what_was_written_before_it_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    // As in `a_write_that_fails_part_way_leaves_every_file_as_it_was`.
    let listed = "module Shapes\nMixed 1.0 Mixed.qml\nOwn 1.0 Own.qml\nZ 1.0 Z.qml\n#";
    let qmldir = format!("{listed}{}\n", "-".repeat(1022 - listed.len() - 1));
    assert_eq!(qmldir.len(), 1022);
    let files = [
        ("Mixed.qml", MIXED),
        ("Own.qml", PAD),
        ("Z.qml", USED),
        ("qmldir", qmldir.as_str()),
        ("size.ts", SIZE),
    ];
    for (name, text) in files {
        write(dir.path(), &format!("app/{name}"), text);
    }
    let run = Command::new("bash")
        .arg("-c")
        .arg("trap '' XFSZ; ulimit -f 1; exec \"$0\" migrate --write --json report.json app")
        .arg(env!("CARGO_BIN_EXE_ljos"))
        .current_dir(dir.path())
        .output()
        .expect("bash runs");
    let (out, err) = (
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr),
    );
    assert_eq!(run.status.code(), Some(2), "{out}{err}");
    assert!(err.contains("app/qmldir: "), "{err}");
    assert!(
        err.ends_with("no file is lowered: what was written is put back as it was\n"),
        "{err}"
    );
    assert_eq!(out, "3 files, 0 lowered, 0 kept\n");
    assert_eq!(names(dir.path()), files.map(|(name, _)| name));
    for (name, text) in files {
        assert_eq!(read(dir.path(), &format!("app/{name}")), text);
    }
    for made in ["tsconfig.json", "app/tsconfig.json", ".ljos", "app/.ljos"] {
        assert!(!dir.path().join(made).exists(), "{made}: {out}{err}");
    }
    let report: serde_json::Value = serde_json::from_str(&read(dir.path(), "report.json")).unwrap();
    let entries = report["report"].as_array().unwrap();
    assert_eq!(entries.len(), 3, "{report}");
    assert!(entries.iter().all(|e| e["status"] == "failed"), "{report}");
}

/// The generated `.ljos/` is written last and undoes nothing: where it cannot
/// be, the files stay lowered, the run says why and fails, and `ljos check`
/// writes it once it can.
#[test]
fn a_generated_directory_that_cannot_be_written_undoes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Z.qml", USED);
    write(dir.path(), "app/size.ts", SIZE);
    write(dir.path(), "app/.ljos", "in the way\n");
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 2, "{out}{err}");
    assert!(err.contains("cannot write "), "{err}");
    assert!(!err.contains("no file is lowered"), "{err}");
    assert!(out.ends_with("1 files, 1 lowered, 0 kept\n"), "{out}");
    let there = |name: &str| dir.path().join("app").join(name).exists();
    assert!(there("Z.ljos") && there("size.lts") && there("tsconfig.json"));
    assert!(!there("Z.qml") && !there("size.ts"));
    assert_eq!(read(dir.path(), "app/.ljos"), "in the way\n");

    std::fs::remove_file(dir.path().join("app/.ljos")).unwrap();
    let (status, out, err) = ljos(dir.path(), &["check", "app"]);
    assert_eq!(status, 0, "{out}{err}");
    assert!(there(".ljos/types/size.d.lts.ts"), "{out}{err}");
}

/// A file in Ljós's API whose new name cannot be written where it is named
/// keeps its name and is in the report as failed; the others are lowered.
#[cfg(unix)]
#[test]
fn a_file_in_ljos_api_whose_name_cannot_be_rewritten_is_reported_failed() {
    let dir = tempfile::tempdir().unwrap();
    let own = "import Ljos.Ui\nItem { }\n";
    let qmldir = "module Shapes\nOwn 1.0 Own.qml\n";
    write(dir.path(), "app/Own.qml", own);
    write(dir.path(), "app/Z.qml", USED);
    write(dir.path(), "app/qmldir", qmldir);
    read_only(dir.path(), "app/qmldir");
    let (status, out, err) = ljos(
        dir.path(),
        &["migrate", "--write", "--json", "report.json", "app"],
    );
    assert_eq!(status, 2, "{out}{err}");
    assert!(err.contains("app/qmldir: "), "{err}");
    assert_eq!(names(dir.path()), ["Own.qml", "Z.ljos", "qmldir"]);
    assert_eq!(read(dir.path(), "app/Own.qml"), own);
    assert_eq!(read(dir.path(), "app/qmldir"), qmldir);
    let report: serde_json::Value = serde_json::from_str(&read(dir.path(), "report.json")).unwrap();
    let status_of = |name: &str| {
        let entries = report["report"].as_array().unwrap();
        let of = |e: &&serde_json::Value| e["file"].as_str().is_some_and(|f| f.ends_with(name));
        entries.iter().find(of).map(|e| e["status"].clone())
    };
    assert_eq!(status_of("Own.qml"), Some("failed".into()), "{report}");
    assert_eq!(status_of("Z.qml"), Some("lowered".into()), "{report}");
}

/// A file asked for that cannot be read is in the JSON report as failed,
/// beside the files that could be: every file counted has its entry.
#[test]
fn a_file_that_cannot_be_read_is_in_the_json_report() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Main.qml", "import QtQuick\nItem { }\n");
    std::fs::write(dir.path().join("app/Bad.qml"), [0xff, 0xfe, b'x']).unwrap();
    let (status, out, err) = ljos(
        dir.path(),
        &[
            "migrate",
            "--json",
            "report.json",
            "app/Main.qml",
            "app/Bad.qml",
        ],
    );
    assert_eq!(status, 2, "{out}{err}");
    assert!(err.contains("app/Bad.qml: "), "{err}");
    let report: serde_json::Value = serde_json::from_str(&read(dir.path(), "report.json")).unwrap();
    let entries = report["report"].as_array().unwrap();
    assert_eq!(report["files"], 2, "{report}");
    assert_eq!(entries.len(), 2, "{report}");
    let bad = entries
        .iter()
        .find(|e| e["file"].as_str().is_some_and(|f| f.ends_with("Bad.qml")))
        .unwrap_or_else(|| panic!("Bad.qml is not in {report}"));
    assert_eq!(bad["status"], "failed", "{report}");
}

/// A file in Ljós's API already, kept as its `.ljos` name is another's,
/// is in the JSON report as it is in the lines printed: the count and the
/// entries agree.
#[test]
fn a_rename_in_the_way_is_in_the_json_report() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Main.qml", "import Ljos.Ui\nItem { }\n");
    write(
        dir.path(),
        "app/Main.ljos",
        "import Ljos.Ui\nRectangle { }\n",
    );
    let (status, out, err) = ljos(
        dir.path(),
        &["migrate", "--json", "report.json", "app/Main.qml"],
    );
    assert_eq!(status, 2, "{out}{err}");
    assert!(out.contains("but Main.ljos is in the way"), "{out}");
    let report: serde_json::Value = serde_json::from_str(&read(dir.path(), "report.json")).unwrap();
    assert_eq!(report["kept"], 1, "{report}");
    let entries = report["report"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{report}");
    assert_eq!(entries[0]["status"], "kept", "{report}");
    assert!(
        entries[0]["reasons"][0]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("but Main.ljos is in the way")),
        "{report}"
    );
}

// `import QtQuick.Controls` is the style the program starts with.
const CONTROLS: &str = "import QtQuick\nimport QtQuick.Controls\nLabel { text: \"Ready\" }\n";

/// `ljos migrate` with no `--style`, in an environment that chooses
/// `style`: what a program started there would get.
fn migrate_in_style(dir: &Path, style: &str) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ljos"))
        .current_dir(dir)
        .args(["migrate", "app"])
        .env("QT_QUICK_CONTROLS_STYLE", style)
        .env_remove("QT_QUICK_CONTROLS_CONF")
        .output()
        .expect("ljos runs");
    (
        out.status.code().expect("ljos exits"),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn without_a_style_the_controls_are_those_of_the_environment() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Main.qml", CONTROLS);

    let (status, out, err) = migrate_in_style(dir.path(), "Basic");
    assert_eq!(status, 0, "{err}");
    assert_eq!(
        out,
        "would lower app/Main.qml (2 edits)\nwould rename app/Main.qml to Main.ljos; files outside . were not looked in\n1 files, 1 lowered, 0 kept\n"
    );

    let (status, out, err) = migrate_in_style(dir.path(), "Fusion");
    assert_eq!(status, 0, "{err}");
    assert_eq!(
        out,
        "kept app/Main.qml:2:1: it imports `QtQuick.Controls`, which is the Fusion style where it runs, and Ljos.Controls.Basic is Basic\n1 files, 0 lowered, 1 kept\n"
    );
}

/// A file named in a directory that cannot be listed is still read, but
/// its directory is not a project: what it is lowered to goes by nothing
/// beside it, and by the style a program started there would get. What names
/// it there cannot be looked for, so it is not lowered: under its `.qml`
/// name it would not run.
#[cfg(unix)]
#[test]
fn a_file_of_a_directory_that_is_not_a_project_has_nothing_beside_it() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Main.qml", CONTROLS);
    // Beside it in a project, `Tile` would be a Rectangle.
    write(
        dir.path(),
        "app/Tiles.qml",
        "import QtQuick\nItem { Tile { color: \"blue\" } }\n",
    );
    write(dir.path(), "app/Tile.qml", BUTTON);
    let app = dir.path().join("app");
    // Its files can be opened by name, but it cannot be listed.
    std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o311)).unwrap();
    // Listable again however the test ends, or the temporary directory
    // cannot be removed.
    struct Listable<'a>(&'a std::path::Path);
    impl Drop for Listable<'_> {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
    let _listable = Listable(&app);
    // A process that reads past permissions (root, CAP_DAC_READ_SEARCH)
    // lists it anyway, so its directory is a project there and the case
    // cannot be made. ljos_compiler's compat tests read such a root
    // without permission bits.
    if std::fs::read_dir(&app).is_ok() {
        eprintln!(
            "skipped: {} can still be listed by this process (root or CAP_DAC_READ_SEARCH), so it loads as a project",
            app.display()
        );
        return;
    }
    let run = |style: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_ljos"))
            .current_dir(dir.path())
            .args(["migrate", "app/Main.qml", "app/Tiles.qml"])
            .env("QT_QUICK_CONTROLS_STYLE", style)
            .env_remove("QT_QUICK_CONTROLS_CONF")
            .output()
            .expect("ljos runs");
        (
            out.status.code().expect("ljos exits"),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let basic = run("Basic");
    let fusion = run("Fusion");

    let (status, out, err) = basic;
    assert_eq!(status, 2, "{out}{err}");
    assert!(err.contains("app: "), "{err}");
    assert_eq!(
        out,
        "kept app/Tiles.qml:2:15: `color` is set on the object, whose type is not known\n\
         2 files, 0 lowered, 1 kept\n"
    );
    assert!(
        err.contains("app/Main.qml is left as it is, as what cannot be read may name it"),
        "{err}"
    );
    let (status, out, err) = fusion;
    assert_eq!(status, 2, "{out}{err}");
    assert_eq!(
        out,
        "kept app/Main.qml:2:1: it imports `QtQuick.Controls`, which is the Fusion style where it runs, and Ljos.Controls.Basic is Basic\n\
         kept app/Tiles.qml:2:15: `color` is set on the object, whose type is not known\n\
         2 files, 0 lowered, 2 kept\n"
    );
}

/// A module file named alone is of the project that imports its module: the
/// directory its `qmldir` is found from, not its own. So a file there that
/// names it and was not named keeps it, as when the importer alone is named.
#[test]
fn a_module_file_named_alone_is_read_with_the_files_that_import_it() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "app/Gauges/qmldir",
        "module Gauges\nDial 1.0 Dial.qml\n",
    );
    write(dir.path(), "app/Gauges/Dial.qml", BUTTON);
    let main = "import QtQuick\nimport Gauges\nItem { Dial { color: \"blue\" } }\n";
    write(dir.path(), "app/Main.qml", main);
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app/Gauges/Dial.qml"]);
    assert_eq!(status, 0, "{out}{err}");
    assert!(out.starts_with("kept app/Gauges/Dial.qml:1:1: "), "{out}");
    assert!(out.contains("name it too"), "{out}");
    assert!(out.ends_with("1 files, 0 lowered, 1 kept\n"), "{out}");
    assert_eq!(read(dir.path(), "app/Gauges/Dial.qml"), BUTTON);
    assert_eq!(read(dir.path(), "app/Main.qml"), main);

    // A dotted module's import path is as many directories up as it has parts.
    write(
        dir.path(),
        "lib/Ui/Gauges/qmldir",
        "module Ui.Gauges\nDial 1.0 Dial.qml\n",
    );
    write(dir.path(), "lib/Ui/Gauges/Dial.qml", BUTTON);
    let main = "import QtQuick\nimport Ui.Gauges\nItem { Dial { color: \"blue\" } }\n";
    write(dir.path(), "lib/Main.qml", main);
    let (status, out, err) = ljos(
        dir.path(),
        &["migrate", "--write", "lib/Ui/Gauges/Dial.qml"],
    );
    assert_eq!(status, 0, "{out}{err}");
    assert!(
        out.starts_with("kept lib/Ui/Gauges/Dial.qml:1:1: "),
        "{out}"
    );
    assert_eq!(read(dir.path(), "lib/Ui/Gauges/Dial.qml"), BUTTON);
}

/// The files that import a module are found however it is named: a file
/// of a directory imported by its path, a module file named from inside
/// its directory, and the module's directory named. None of these writes
/// the module file while its importer stays Qt's.
#[test]
fn a_module_is_read_with_its_importers_however_it_is_named() {
    let dir = tempfile::tempdir().unwrap();
    // A directory imported by its path, with no qmldir.
    write(dir.path(), "app/parts/Dial.qml", BUTTON);
    let main = "import QtQuick\nimport \"parts\"\nItem { Dial { color: \"blue\" } }\n";
    write(dir.path(), "app/Main.qml", main);
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app/parts/Dial.qml"]);
    assert_eq!(status, 0, "{out}{err}");
    assert!(out.starts_with("kept app/parts/Dial.qml:1:1: "), "{out}");
    assert!(out.contains("name it too"), "{out}");
    assert_eq!(read(dir.path(), "app/parts/Dial.qml"), BUTTON);

    // A module file named by its bare name, from inside its directory.
    write(
        dir.path(),
        "lib/Gauges/qmldir",
        "module Gauges\nDial 1.0 Dial.qml\n",
    );
    write(dir.path(), "lib/Gauges/Dial.qml", BUTTON);
    let main = "import QtQuick\nimport Gauges\nItem { Dial { color: \"blue\" } }\n";
    write(dir.path(), "lib/Main.qml", main);
    let gauges = dir.path().join("lib/Gauges");
    let (status, out, err) = ljos(&gauges, &["migrate", "--write", "Dial.qml"]);
    assert_eq!(status, 0, "{out}{err}");
    assert!(out.starts_with("kept Dial.qml:1:1: "), "{out}");
    assert_eq!(read(dir.path(), "lib/Gauges/Dial.qml"), BUTTON);

    // The module's directory named, from where the importer is, and from
    // inside it.
    for (at, named) in [(dir.path().to_owned(), "lib/Gauges"), (gauges, ".")] {
        let (status, out, err) = ljos(&at, &["migrate", "--write", named]);
        assert_eq!(status, 0, "{out}{err}");
        assert!(out.contains("Dial.qml:1:1: "), "{named}: {out}");
        assert!(
            out.ends_with("1 files, 0 lowered, 1 kept\n"),
            "{named}: {out}"
        );
        assert_eq!(read(dir.path(), "lib/Gauges/Dial.qml"), BUTTON);
    }
    assert_eq!(read(dir.path(), "lib/Main.qml"), main);
}

/// A file of a module finds a file of its directory the `qmldir` does not
/// list, as `qml` does, when no module the file imports has the name: a
/// `Base` of `Other`, imported, comes first.
#[test]
fn a_module_files_root_is_found_among_its_directorys_unlisted_files() {
    let sized = "import QtQuick\nRectangle { implicitWidth: 40; implicitHeight: 20 }\n";
    let column = "import QtQuick\nimport QtQuick.Layouts\nColumnLayout { }\n";
    for (imports, base, outcome) in [
        ("", sized, "would lower app/Main.qml"),
        ("", column, "kept app/Main.qml:4:"),
        ("import Other\n", column, "would lower app/Main.qml"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "app/Kit/qmldir",
            "module Kit\nWidget 1.0 Widget.qml\n",
        );
        let widget = format!("import QtQuick\n{imports}Base {{ }}\n");
        write(dir.path(), "app/Kit/Widget.qml", &widget);
        write(dir.path(), "app/Kit/Base.qml", base);
        write(
            dir.path(),
            "app/Other/qmldir",
            "module Other\nBase 1.0 Base.qml\n",
        );
        write(dir.path(), "app/Other/Base.qml", sized);
        let main = "import QtQuick\nimport QtQuick.Layouts\nimport Kit\n\
                    Item { RowLayout { Widget { } } }\n";
        write(dir.path(), "app/Main.qml", main);
        let (status, out, err) = ljos(dir.path(), &["migrate", "app/Main.qml"]);
        assert_eq!(status, 0, "{widget}{base}{out}{err}");
        let line = out
            .lines()
            .find(|line| line.contains("app/Main.qml"))
            .unwrap_or_default();
        assert!(line.starts_with(outcome), "{widget}{base}{out}");
    }
}

/// A file below the project root is read with the root's project, so a
/// module on the root's import path is one of its files however deep the
/// file is.
#[test]
fn an_importer_below_the_root_is_read_with_the_root_s_project() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "app/Gauges/qmldir",
        "module Gauges\nDial 1.0 Dial.qml\n",
    );
    write(dir.path(), "app/Gauges/Dial.qml", BUTTON);
    let page = "import QtQuick\nimport Gauges\nItem { Dial { color: \"red\" } }\n";
    write(dir.path(), "app/views/Page.qml", page);
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app/Gauges/Dial.qml"]);
    assert_eq!(status, 0, "{out}{err}");
    assert!(out.starts_with("kept app/Gauges/Dial.qml:1:1: "), "{out}");
    assert!(out.contains("it is used by `Page.qml`"), "{out}");
    assert_eq!(read(dir.path(), "app/Gauges/Dial.qml"), BUTTON);
    assert_eq!(read(dir.path(), "app/views/Page.qml"), page);
}

#[test]
fn an_importer_of_a_module_only_a_build_describes_is_read_with_it() {
    // No qmldir: the module is the build's, and the URI is in the
    // CMakeLists.txt of the named file's directory, or of one above it
    // that lists the file from a subdirectory.
    for (cmake_dir, file) in [("app/Gauges", "Dial.qml"), ("app/Gauges", "parts/Dial.qml")] {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &format!("{cmake_dir}/CMakeLists.txt"),
            &format!("qt_add_qml_module(gauges URI Gauges QML_FILES {file})\n"),
        );
        let named = format!("{cmake_dir}/{file}");
        write(dir.path(), &named, BUTTON);
        let main = "import QtQuick\nimport Gauges\nItem { Dial { color: \"red\" } }\n";
        write(dir.path(), "app/Main.qml", main);
        let (status, out, err) = ljos(dir.path(), &["migrate", "--write", &named]);
        assert_eq!(status, 0, "{out}{err}");
        assert!(
            out.starts_with(&format!("kept {named}:1:1: ")),
            "{named}: {out}"
        );
        assert_eq!(read(dir.path(), &named), BUTTON, "{named}");
        assert_eq!(read(dir.path(), "app/Main.qml"), main, "{named}");
    }
}

/// A module of the path migrate would write the rows to that is there
/// already with other bytes, readable or not, is never overwritten, and
/// the file that would import it is not written either. One the project
/// reads as a script is the project's, and keeps the file; one it cannot
/// read is refused.
#[test]
fn a_rows_module_there_already_is_not_overwritten() {
    const TABLE: &str = "import QtQuick\nItem {\n    ListModel { id: zones; ListElement { city: \"Oslo\"; shift: 1 } }\n    Repeater { model: zones; Text { text: model.city } }\n}\n";
    let not_text: &[u8] = &[0xff, 0xfe, 0x00, b'x'];
    for there in [b"export const x = 1;\n".as_slice(), not_text] {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "app/Main.qml", TABLE);
        std::fs::write(dir.path().join("app/Main.rows.ts"), there).unwrap();
        let (status, out, err) = ljos(
            dir.path(),
            &["migrate", "--write", "--json", "report.json", "app"],
        );
        let report: serde_json::Value =
            serde_json::from_str(&read(dir.path(), "report.json")).unwrap();
        if there == not_text {
            assert_eq!(status, 2, "{out}{err}");
            assert!(err.contains("app/Main.rows.ts: is there already"), "{err}");
            // The report says so of the file too.
            let entries = report["report"].as_array().unwrap();
            assert_eq!(entries.len(), 1, "{report}");
            assert_eq!(entries[0]["status"], "failed", "{report}");
            assert!(
                entries[0]["error"]
                    .as_str()
                    .is_some_and(|e| e.contains("Main.rows.ts: is there already")),
                "{report}"
            );
        } else {
            assert_eq!(status, 0, "{out}{err}");
            assert!(
                out.starts_with(
                    "kept app/Main.qml:1:1: `Main.rows.ts` is a script of the project's"
                ),
                "{out}"
            );
        }
        assert_eq!(
            std::fs::read(dir.path().join("app/Main.rows.ts")).unwrap(),
            there
        );
        assert_eq!(read(dir.path(), "app/Main.qml"), TABLE);
    }
}

/// A file put back to its Qt text beside the rows module migrate wrote for
/// it (`git checkout` of the file leaves the module, untracked) is lowered
/// again as it was the first time, and the module, the one it would
/// write, is left as it is: not written again.
#[test]
fn a_file_put_back_beside_its_rows_module_is_lowered_again() {
    const TABLE: &str = "import QtQuick\nItem {\n    ListModel { id: zones; ListElement { city: \"Oslo\"; shift: 1 } }\n    Repeater { model: zones; Text { text: model.city } }\n}\n";
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Main.qml", TABLE);
    let (status, first, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{first}{err}");
    assert!(first.contains("wrote app/Main.rows.ts"), "{first}");
    let main = read(dir.path(), "app/Main.ljos");
    let rows = read(dir.path(), "app/Main.rows.ts");

    // Put back as it was: the lowered file goes, the rows module stays.
    std::fs::remove_file(dir.path().join("app/Main.ljos")).unwrap();
    write(dir.path(), "app/Main.qml", TABLE);
    let (status, again, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{again}{err}");
    assert_eq!(again, first.replace("wrote app/Main.rows.ts\n", ""));
    assert_eq!(read(dir.path(), "app/Main.ljos"), main);
    assert_eq!(read(dir.path(), "app/Main.rows.ts"), rows);
}

// A `.ts` module that uses Ljós's `match`, so migrate renames it to
// `.lts` (`ts-lts-syntax`), and the files that import it.
const SIZE: &str = "export type Size = \"small\" | \"large\"\nexport function gap(size: Size): number {\n    return match (size) { when \"small\": 4; when \"large\": 8; }\n}\n";
const LINE: &str =
    "import { gap } from \"./size.ts\"\nexport const wide: number = gap(\"large\")\n";
const PAD: &str = "import Ljos.Ui\nimport \"size.ts\" as Size\nItem { x: Size.gap(\"small\") }\n";
const MAIN_PAD: &str =
    "import Ljos.Ui\nimport \"lib/size.ts\" as Size\nItem { x: Size.gap(\"small\") }\n";

fn project(dir: &Path) {
    write(dir, "lib/size.ts", SIZE);
    write(dir, "lib/line.ts", LINE);
    write(dir, "lib/Pad.ljos", PAD);
    write(dir, "Main.ljos", MAIN_PAD);
}

/// A directory named: its module is renamed, and so is the import of a
/// file beside the directory, below the directory the command runs in.
#[test]
fn a_module_renamed_in_a_directory_is_renamed_in_the_files_beside_it_too() {
    let dir = tempfile::tempdir().unwrap();
    project(dir.path());
    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "lib"]);
    assert_eq!(status, 0, "{out}{err}");
    assert!(
        out.starts_with(
            "renamed lib/size.ts to size.lts, and the imports that name it in Main.ljos, lib/Pad.ljos, lib/line.ts; files outside . were not looked in\n"
        ),
        "{out}"
    );
    assert!(!dir.path().join("lib/size.ts").exists());
    assert_eq!(read(dir.path(), "lib/size.lts"), SIZE);
    assert_eq!(
        read(dir.path(), "lib/line.ts"),
        LINE.replace("size.ts", "size.lts")
    );
    assert_eq!(
        read(dir.path(), "lib/Pad.ljos"),
        PAD.replace("size.ts", "size.lts")
    );
    assert_eq!(
        read(dir.path(), "Main.ljos"),
        MAIN_PAD.replace("size.ts", "size.lts")
    );
}

/// Run where the module's project is not, the importers are looked for
/// below the project alone, and the output says a file outside it was not
/// read.
#[test]
fn a_module_of_another_directory_says_where_its_importers_were_looked_for() {
    let dir = tempfile::tempdir().unwrap();
    project(&dir.path().join("app"));
    write(dir.path(), "tools/.keep", "");
    let lib = dir.path().join("app/lib");
    let module = lib.join("size.ts");
    let (status, out, err) = ljos(
        &dir.path().join("tools"),
        &["migrate", "--write", module.to_str().unwrap()],
    );
    assert_eq!(status, 0, "{out}{err}");
    let lib = lib.display();
    assert!(
        out.starts_with(&format!(
            "renamed {lib}/size.ts to size.lts, and the imports that name it in {lib}/Pad.ljos, {lib}/line.ts; files outside {lib} were not looked in\n"
        )),
        "{out}"
    );
    assert_eq!(read(dir.path(), "app/Main.ljos"), MAIN_PAD);
}

/// A file below that cannot be read may import the module: the module is
/// not renamed, and the file is named.
#[test]
fn a_file_it_cannot_read_leaves_the_module_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    project(dir.path());
    let mut pad = PAD.as_bytes().to_vec();
    pad.extend([0xff, 0xfe, b'\n']);
    std::fs::write(dir.path().join("lib/Pad.ljos"), &pad).unwrap();
    let (code, out, err) = ljos(dir.path(), &["migrate", "--write", "lib"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("lib/Pad.ljos: "), "{err}");
    assert!(!out.contains("renamed"), "{out}");
    assert_eq!(read(dir.path(), "lib/size.ts"), SIZE);
    assert!(!dir.path().join("lib/size.lts").exists());
    assert_eq!(std::fs::read(dir.path().join("lib/Pad.ljos")).unwrap(), pad);
}

/// The program's types are read before anything is written: a
/// description that cannot be read is status 2 with no module renamed and
/// no `tsconfig.json` or generated directory written.
#[test]
fn types_it_cannot_read_leave_the_project_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    project(dir.path());
    write(dir.path(), "lib/ljostypes.json", "{ \"types\": [");
    let (code, out, err) = ljos(dir.path(), &["migrate", "--write", "lib"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("ljostypes.json"), "{err}");
    assert_eq!(out, "", "{err}");
    assert_eq!(read(dir.path(), "lib/size.ts"), SIZE);
    assert!(!dir.path().join("lib/size.lts").exists());
    assert_eq!(read(dir.path(), "lib/line.ts"), LINE);
    assert_eq!(read(dir.path(), "lib/Pad.ljos"), PAD);
    assert_eq!(read(dir.path(), "Main.ljos"), MAIN_PAD);
    for written in ["tsconfig.json", "lib/tsconfig.json", ".ljos", "lib/.ljos"] {
        assert!(!dir.path().join(written).exists(), "{written}");
    }
}

/// An importer whose write fails part way, as on a full disk: it and the
/// importers written before it get their text back, and the module its
/// name, so nothing names a file that is not there.
#[cfg(unix)]
#[test]
fn an_importer_it_cannot_write_leaves_every_file_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    project(dir.path());
    // `lib/line.ts` is written last, in the order of the paths. It holds
    // 1024 bytes, the most the limit below lets a file hold, so its new
    // text, a byte longer, is cut off after its first 1024.
    let line = format!("{LINE}{}\n", "/".repeat(1024 - LINE.len() - 1));
    assert_eq!(line.len(), 1024);
    write(dir.path(), "lib/line.ts", &line);
    // bash's `ulimit -f` counts 1024-byte blocks. With SIGXFSZ ignored, a
    // write past the limit fails with EFBIG rather than ending the process.
    let run = Command::new("bash")
        .arg("-c")
        .arg("trap '' XFSZ; ulimit -f 1; exec \"$0\" migrate --write lib")
        .arg(env!("CARGO_BIN_EXE_ljos"))
        .current_dir(dir.path())
        .output()
        .expect("bash runs");
    let (out, err) = (
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr),
    );
    assert_eq!(run.status.code(), Some(2), "{out}{err}");
    assert!(err.contains("lib/line.ts: "), "{err}");
    assert!(!out.contains("renamed"), "{out}");
    assert_eq!(read(dir.path(), "lib/size.ts"), SIZE);
    assert!(!dir.path().join("lib/size.lts").exists());
    assert_eq!(read(dir.path(), "Main.ljos"), MAIN_PAD);
    assert_eq!(read(dir.path(), "lib/Pad.ljos"), PAD);
    assert_eq!(read(dir.path(), "lib/line.ts"), line);
}

/// A module's rename that fails once another is made undoes that one too,
/// and lowers no file: the modules and the files are one run.
#[cfg(unix)]
#[test]
fn a_module_that_cannot_be_renamed_leaves_the_run_undone() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Z.qml", USED);
    write(dir.path(), "app/a.ts", SIZE);
    write(dir.path(), "app/b.ts", SIZE);
    // Each new name is a byte longer. The first fits in the 1024 bytes the
    // limit below lets a file hold, the second does not.
    let imports = "import { gap as a } from \"./a.ts\"\nimport { gap as b } from \"./b.ts\"\n";
    let both = format!("{imports}{}\n", "/".repeat(1023 - imports.len() - 1));
    assert_eq!(both.len(), 1023);
    write(dir.path(), "app/both.ts", &both);
    // As in `an_importer_it_cannot_write_leaves_every_file_as_it_was`.
    let run = Command::new("bash")
        .arg("-c")
        .arg("trap '' XFSZ; ulimit -f 1; exec \"$0\" migrate --write app")
        .arg(env!("CARGO_BIN_EXE_ljos"))
        .current_dir(dir.path())
        .output()
        .expect("bash runs");
    let (out, err) = (
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr),
    );
    assert_eq!(run.status.code(), Some(2), "{out}{err}");
    assert!(err.contains("app/both.ts: "), "{err}");
    assert!(
        err.ends_with("no file is lowered: what was written is put back as it was\n"),
        "{err}"
    );
    assert_eq!(out, "1 files, 0 lowered, 0 kept\n");
    assert_eq!(names(dir.path()), ["Z.qml", "a.ts", "b.ts", "both.ts"]);
    assert_eq!(read(dir.path(), "app/Z.qml"), USED);
    assert_eq!(read(dir.path(), "app/both.ts"), both);
}

/// A `tsconfig.json` that cannot be written undoes the renames made for it
/// and lowers no file, and a dry run says as much.
#[test]
fn a_tsconfig_that_cannot_be_written_leaves_the_run_undone() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Z.qml", USED);
    write(dir.path(), "app/size.ts", SIZE);
    write(dir.path(), "app/tsconfig.json", "{}\n");
    read_only(dir.path(), "app/tsconfig.json");
    for (args, end) in [
        (&["migrate", "app"][..], "no file would be lowered\n"),
        (
            &["migrate", "--write", "--json", "report.json", "app"][..],
            "no file is lowered: what was written is put back as it was\n",
        ),
    ] {
        let (status, out, err) = ljos(dir.path(), args);
        assert_eq!(status, 2, "{out}{err}");
        assert!(
            err.ends_with(&format!("tsconfig.json: the file is read-only\n{end}")),
            "{err}"
        );
        assert_eq!(out, "1 files, 0 lowered, 0 kept\n", "{err}");
        assert_eq!(names(dir.path()), ["Z.qml", "size.ts", "tsconfig.json"]);
        assert_eq!(read(dir.path(), "app/Z.qml"), USED);
        assert_eq!(read(dir.path(), "app/size.ts"), SIZE);
        assert_eq!(read(dir.path(), "app/tsconfig.json"), "{}\n");
    }
    let report: serde_json::Value = serde_json::from_str(&read(dir.path(), "report.json")).unwrap();
    assert_eq!(report["report"][0]["status"], "failed", "{report}");
}

/// A file kept because another has its `.ljos` name is as it was, so a
/// module it imports keeps its name, as `Swatch.qml` does in the scenario
/// for a component; a module it does not name is renamed.
#[test]
fn a_module_named_in_a_file_whose_name_is_taken_keeps_its_name() {
    const NAMES: &str =
        "import QtQuick\nimport \"size.ts\" as Size\nItem { x: Size.gap(\"small\") }\n";
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/Main.qml", NAMES);
    write(dir.path(), "app/Main.ljos", "import Ljos.Ui\nItem { }\n");
    write(dir.path(), "app/other.ts", SIZE);
    write(dir.path(), "app/size.ts", SIZE);
    for args in [&["migrate", "app"][..], &["migrate", "--write", "app"][..]] {
        let (status, out, err) = ljos(dir.path(), args);
        assert_eq!(status, 2, "{out}{err}");
        assert!(
            err.contains("app/Main.qml: it is not written, as Main.ljos is in the way; app/size.ts, which it names, is left as it is\n"),
            "{err}"
        );
        assert!(!out.contains("app/size.ts"), "{out}");
        assert!(out.contains("app/other.ts to other.lts"), "{out}");
        assert_eq!(read(dir.path(), "app/Main.qml"), NAMES);
        assert_eq!(read(dir.path(), "app/size.ts"), SIZE);
    }
    assert_eq!(read(dir.path(), "app/other.lts"), SIZE);
}

/// A run looks for what a stopped one left before it looks for files: one
/// that is under another name for now is migrated under its own.
#[test]
fn what_a_stopped_run_left_is_put_back_before_files_are_looked_for() {
    let dir = tempfile::tempdir().unwrap();
    // Stopped after it renamed the file, of a run given all of `.`.
    write(dir.path(), "app/Button.ljos", BUTTON);
    let note = "[\"ljos-migrate\",1,1]\n[\"renamed\",\"app/Button.qml\",\"app/Button.ljos\"]\n";
    write(dir.path(), ".ljos-migrate", note);

    let (status, out, err) = ljos(dir.path(), &["migrate", "app"]);
    assert_eq!((status, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("was stopped here; run `ljos migrate"), "{err}");
    assert_eq!(names(dir.path()), ["Button.ljos"]);

    let (status, out, err) = ljos(dir.path(), &["migrate", "--write", "app"]);
    assert_eq!(status, 0, "{out}{err}");
    let back =
        "a `ljos migrate --write` was stopped here; what it had written is put back as it was\n";
    assert!(err.ends_with(back), "{err}");
    assert!(out.contains("lowered app/Button.qml"), "{out}");
    assert_eq!(names(dir.path()), ["Button.ljos"]);
    assert!(read(dir.path(), "app/Button.ljos").contains("import Ljos.Ui"));
    assert!(!dir.path().join(".ljos-migrate").exists());
}
