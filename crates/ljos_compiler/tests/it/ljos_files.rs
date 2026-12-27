//! A session's files keep the extension they have on disk (docs/DIALECT.md
//! §4.23) as they are renamed while it runs.

use ljos_compiler::{Code, Project, ReloadSession, compile_file};
use ljos_front::QtTypeOracle;
use ljos_ir::Dialect;

const QT: &str = "import QtQuick\nItem { }\n";
const LJOS: &str = "import Ljos.Ui\nItem { }\n";

/// The front end builds without `ljos_ir`, so each says it for itself.
#[test]
fn the_front_end_and_the_run_name_a_files_component_the_same() {
    for file in [
        "Form",
        "Form.qml",
        "a/Form.ljos",
        "a/Form.ui",
        "a/Form.ui.qml",
        "Form.ui.ljos",
        "a\\Form.ui.qml",
        "Two.words.qml",
        "calc.js",
        "a/.ui",
        "a/.ui.qml",
        "a/.qml",
        ".qml",
        "",
    ] {
        assert_eq!(
            ljos_front::types::component_name(file),
            ljos_ir::files::component_name(file),
            "{file:?}"
        );
    }
}

#[test]
fn a_file_renamed_between_qml_and_ljos_takes_its_new_extension() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(
        root.join("Main.qml"),
        "import QtQuick\nItem { Gauge { } }\n",
    )
    .unwrap();
    std::fs::write(root.join("Gauge.qml"), QT).unwrap();
    let mut s = ReloadSession::open(root, QtTypeOracle).unwrap();
    s.start();
    assert_eq!(s.dialect("Gauge"), Dialect::Qml);

    // Renamed and rewritten in Ljós's API: the key is the one it had.
    std::fs::remove_file(root.join("Gauge.qml")).unwrap();
    std::fs::write(root.join("Gauge.ljos"), LJOS).unwrap();
    s.set_file("Gauge", LJOS);
    assert_eq!(s.dialect("Gauge"), Dialect::Ljos);
    assert_eq!(s.path_of("Gauge"), Some(root.join("Gauge.ljos")));

    // Renamed back with its text as it is: only the extension changed.
    std::fs::remove_file(root.join("Gauge.ljos")).unwrap();
    std::fs::write(root.join("Gauge.qml"), LJOS).unwrap();
    s.set_file("Gauge", LJOS);
    assert_eq!(s.dialect("Gauge"), Dialect::Qml);
    assert_eq!(s.path_of("Gauge"), Some(root.join("Gauge.qml")));
}

/// To choose between the files of two directories is to read them, so the
/// one that is chosen comes with its text, and what is done with it asks
/// the disk for nothing.
#[test]
fn a_save_in_one_of_two_directories_comes_with_its_text_and_its_extension() {
    let dir = tempfile::tempdir().unwrap();
    let (over, app) = (dir.path().join("over"), dir.path().join("app"));
    std::fs::create_dir(&over).unwrap();
    std::fs::create_dir(&app).unwrap();
    std::fs::write(app.join("Gauge.qml"), QT).unwrap();
    std::fs::write(app.join("logic.js"), "var a = 1\n").unwrap();
    let mut s = ReloadSession::open_roots(&[&over, &app], QtTypeOracle).unwrap();
    s.start();
    let read = |s: &mut ReloadSession<QtTypeOracle>, key: &str| {
        let (path, text) = s.read_saved(key).expect("a place on the disk");
        (path, text.map_err(|e| ljos_compiler::why_unread(&e)))
    };

    // The earlier directory's is the one, then it cannot be read.
    std::fs::write(over.join("Gauge.ljos"), LJOS).unwrap();
    std::fs::write(over.join("logic.js"), "var a = 2\n").unwrap();
    assert_eq!(
        read(&mut s, "Gauge"),
        (over.join("Gauge.ljos"), Ok(LJOS.to_owned()))
    );
    assert_eq!(
        read(&mut s, "logic.js"),
        (over.join("logic.js"), Ok("var a = 2\n".to_owned()))
    );
    std::fs::write(over.join("Gauge.ljos"), b"\xff\xfe").unwrap();
    std::fs::write(over.join("logic.js"), b"\xff\xfe").unwrap();
    assert_eq!(
        read(&mut s, "Gauge"),
        (app.join("Gauge.qml"), Ok(QT.to_owned()))
    );
    assert_eq!(
        read(&mut s, "logic.js"),
        (app.join("logic.js"), Ok("var a = 1\n".to_owned()))
    );
    let left: Vec<String> = s.left_out().into_iter().map(|f| f.file).collect();
    assert_eq!(left, ["Gauge.ljos", "logic.js"]);

    // Neither can be: the first says why.
    std::fs::write(app.join("Gauge.qml"), b"\xff").unwrap();
    assert_eq!(
        read(&mut s, "Gauge"),
        (over.join("Gauge.ljos"), Err("not UTF-8".to_owned()))
    );

    // What was read is Qt's QML, whatever the disk has by now.
    s.set_file_read("Gauge", Dialect::Qml, "import QtQuick\nItem { width: 1 }\n");
    assert_eq!(s.dialect("Gauge"), Dialect::Qml);
}

// TypeScript has the line before `as` ended at each of JavaScript's line
// ends, in a comment too, so there is no cast to refuse.
#[test]
fn a_typed_file_ends_the_line_before_as_at_every_line_end() {
    let codes = |between: &str| {
        let mut project = Project::new(QtTypeOracle);
        project.add_ljos(
            "Main",
            format!(
                "import Ljos.Ui\nItem {{\n  function f(n: number): number {{ return n{between}as number }}\n}}\n"
            ),
        );
        let found = match compile_file(&project, "Main") {
            Ok(compiled) => compiled.diagnostics,
            Err(found) => found,
        };
        let codes: Vec<Code> = found.into_iter().map(|d| d.code).collect();
        (
            codes.contains(&Code::Syntax),
            codes.contains(&Code::TsNoCast),
        )
    };
    assert_eq!(codes(" "), (false, true));
    for end in ["\n", "\r", "\r\n", "\u{2028}", "\u{2029}"] {
        assert_eq!(codes(end), (true, false), "{end:?}");
        assert_eq!(
            codes(&format!(" // the count{end}")),
            (true, false),
            "{end:?}"
        );
        assert_eq!(
            codes(&format!(" /* the{end}count */ ")),
            (true, false),
            "{end:?}"
        );
    }
}
