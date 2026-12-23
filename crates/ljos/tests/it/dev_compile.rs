//! A directory of QML compiled at start-up (`ljos::dev`, `App::qml_dir`)
//! as an application uses it: each file at its own URL, so what it
//! names by a relative address is found beside it, and what the
//! compile found handed back as values.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use ljos::dev::{Diagnostic, Severity};
use ljos::prelude::*;

const MAIN: &str = r#"
import QtQuick
Item {
    property string icon: Qt.resolvedUrl("icons/a.svg")
    property url image: "icons/a.svg"
    property Item panel: loader.item
    Loader { id: loader; source: "parts/Panel.qml" }
}
"#;

const PANEL: &str = r#"
import QtQuick
Item {
    property string icon: Qt.resolvedUrl("../icons/a.svg")
    property string here: Qt.resolvedUrl(".")
}
"#;

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn app_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Main.qml", MAIN);
    write(dir.path(), "parts/Panel.qml", PANEL);
    write(dir.path(), "icons/a.svg", "<svg/>");
    dir
}

fn text(engine: &Engine, obj: ObjectId, name: &str) -> String {
    engine.read_by_name(obj, name).to_js_string().to_string()
}

fn url_of(dir: &Path, path: &str) -> String {
    format!("file://{}/{path}", dir.display())
}

fn assert_beside_the_file(engine: &Engine, root: ObjectId, dir: &Path) {
    assert_eq!(text(engine, root, "icon"), url_of(dir, "icons/a.svg"));
    // As in Qt 6, a url property keeps the relative address it was
    // given; what uses it (an Image, a Loader) resolves it.
    assert_eq!(text(engine, root, "image"), "icons/a.svg");
    let panel = engine
        .read_by_name(root, "panel")
        .as_object()
        .expect("the Loader found parts/Panel.qml beside Main.qml");
    assert_eq!(text(engine, panel, "icon"), url_of(dir, "icons/a.svg"));
    assert_eq!(text(engine, panel, "here"), url_of(dir, "parts/"));
}

#[test]
fn app_qml_dir_resolves_against_the_file() {
    let dir = app_dir();
    let (engine, root) = ljos::App::new("Test")
        .qml_dir(dir.path(), "Main")
        .unwrap()
        .build()
        .unwrap();
    assert_beside_the_file(&engine, root, dir.path());
}

#[test]
fn compile_dir_with_resolves_against_the_file() {
    let dir = app_dir();
    let engine = ljos::engine();
    let source = ljos::dev::compile_dir_with(dir.path(), &engine).unwrap();
    let root = ljos::create_root(&engine, source, "Main").unwrap();
    assert_beside_the_file(&engine, root, dir.path());
}

#[test]
fn each_root_gives_its_files_their_own_url() {
    let top = tempfile::tempdir().unwrap();
    let app = top.path().join("app");
    let shared = top.path().join("shared");
    write(
        &app,
        "Main.qml",
        "import QtQuick\nimport Lib\nItem { property Item brick: Brick {} }\n",
    );
    write(&shared, "Lib/qmldir", "module Lib\nBrick 1.0 Brick.qml\n");
    write(
        &shared,
        "Lib/Brick.qml",
        "import QtQuick\nItem { property string icon: Qt.resolvedUrl(\"brick.svg\") }\n",
    );
    let (engine, root) = ljos::App::new("Test")
        .qml_dirs([app.as_path(), shared.as_path()], "Main")
        .unwrap()
        .build()
        .unwrap();
    let brick = engine.read_by_name(root, "brick").as_object().unwrap();
    assert_eq!(
        text(&engine, brick, "icon"),
        url_of(&shared, "Lib/brick.svg")
    );
}

#[test]
fn a_directory_name_a_url_cannot_hold_is_escaped() {
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("a b#c");
    write(&dir, "Main.qml", MAIN);
    write(&dir, "parts/Panel.qml", PANEL);
    write(&dir, "icons/a.svg", "<svg/>");
    let (engine, root) = ljos::App::new("Test")
        .qml_dir(&dir, "Main")
        .unwrap()
        .build()
        .unwrap();
    // `#` would end the path and start a fragment, so it is escaped; the
    // space stays as it is, as Qt writes it, and what is resolved beside
    // the file keeps both so.
    let escaped = format!("file://{}/a b%23c", top.path().display());
    assert_eq!(
        text(&engine, root, "icon"),
        format!("{escaped}/icons/a.svg")
    );
    // The Loader's address, resolved beside Main.qml, names the file
    // the compile recorded.
    let panel = engine
        .read_by_name(root, "panel")
        .as_object()
        .expect("the Loader found parts/Panel.qml under `a b#c`");
    assert_eq!(text(&engine, panel, "here"), format!("{escaped}/parts/"));
}

#[test]
fn a_warning_names_the_file_as_qt_writes_it() {
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("a b#c");
    write(
        &dir,
        "Main.qml",
        "import QtQuick\nItem {\n    Component.onCompleted: null.foo()\n}\n",
    );
    let engine = ljos::engine();
    let logged: Rc<RefCell<Vec<String>>> = Rc::default();
    let into = logged.clone();
    engine.set_log_handler(move |e| into.borrow_mut().push(e.message.to_string()));
    let source = ljos::dev::compile_dir_with(&dir, &engine).unwrap();
    ljos::create_root(&engine, source, "Main").unwrap();
    let want = format!("file://{}/a b%23c/Main.qml:3: ", top.path().display());
    assert!(
        logged.borrow().iter().any(|m| m.starts_with(&want)),
        "{want} in {:?}",
        logged.borrow()
    );
}

#[test]
fn a_base_url_stays_for_a_source_with_no_files() {
    let dir = app_dir();
    let engine = ljos::engine();
    let pack = ljos::dev::compile_dir_with(dir.path(), &engine)
        .unwrap()
        .to_pack()
        .unwrap();
    // A pack does not say where its files were: the application does.
    let source = ljos::MapSource::from_pack(&pack)
        .unwrap()
        .with_base_url("qrc:/app");
    let root = ljos::create_root(&engine, source, "Main").unwrap();
    assert_eq!(text(&engine, root, "icon"), "qrc:/app/icons/a.svg");
}

fn checked_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Warns.qml",
        "import QtQuick\nItem {\n    property var shown: nowhere\n}\n",
    );
    write(
        dir.path(),
        "Fails.qml",
        "import QtQuick\nItem {\n    width: 1 +\n}\n",
    );
    write(dir.path(), "Fine.qml", "import QtQuick\nItem {}\n");
    dir
}

#[test]
fn a_compile_hands_back_what_it_found() {
    let dir = checked_dir();
    let engine = ljos::engine();
    let found = ljos::dev::compile_quiet(&[dir.path()], Some(&engine)).unwrap();
    assert!(found.has_errors());

    let fails: Vec<&Diagnostic> = found
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert_eq!(fails.len(), 1, "{:?}", found.diagnostics);
    let fail = fails[0];
    assert_eq!(fail.key, "Fails");
    assert_eq!(fail.path, dir.path().join("Fails.qml"));
    assert_eq!((fail.line, fail.column), (4, 1));
    assert_eq!(
        fail.to_string(),
        format!("{}:4:1: error: {}", fail.path.display(), fail.message)
    );

    let warns = found
        .diagnostics
        .iter()
        .find(|d| d.key == "Warns")
        .expect("a warning for the name looked up when it runs");
    assert_eq!(warns.severity, Severity::Warning);
    assert_eq!(warns.line, 3);
    assert!(warns.to_string().contains(":3:"), "{warns}");

    let source = found.source;
    assert_eq!(source.keys().collect::<Vec<_>>(), ["Fine", "Warns"]);
    let failures: Vec<(&str, &str)> = source.failures().collect();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].0, "Fails");
    assert!(failures[0].1.starts_with("4:1: "), "{}", failures[0].1);
    let debug = format!("{source:?}");
    assert!(debug.contains("failures: [\"Fails\"]"), "{debug}");

    let err = ljos::create_root(&engine, source, "Fails")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains(&format!("{}:4:1: ", url_of(dir.path(), "Fails.qml"))),
        "{err}"
    );
}

#[test]
fn a_module_with_an_error_is_said_once_and_refuses_each_file_that_reaches_it() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "logic/bad.ts",
        "export enum Side { Left, Right }\nexport const limit: number = \"10\"\n",
    );
    for name in ["One.qml", "Two.qml"] {
        write(
            dir.path(),
            name,
            "import QtQuick\nimport \"logic/bad.ts\" as Bad\nItem {\n    property var n: Bad.limit\n}\n",
        );
    }
    write(dir.path(), "Fine.qml", "import QtQuick\nItem {}\n");
    let engine = ljos::engine();
    let found = ljos::dev::compile_quiet(&[dir.path()], Some(&engine)).unwrap();
    assert!(found.has_errors());

    let in_module: Vec<String> = found
        .diagnostics
        .iter()
        .filter(|d| d.key == "logic/bad.ts")
        .map(|d| {
            assert_eq!(d.path, dir.path().join("logic/bad.ts"));
            format!("{}:{}", d.line, d.column)
        })
        .collect();
    assert_eq!(in_module, ["1:8", "2:14"], "{:?}", found.diagnostics);

    let failures: Vec<(&str, &str)> = found.source.failures().collect();
    assert_eq!(failures.len(), 2, "{failures:?}");
    for (_, why) in &failures {
        assert!(why.starts_with("logic/bad.ts:1:8: "), "{why}");
    }
    let err = ljos::create_root(&engine, found.source, "One")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains(&format!(
            "{}: logic/bad.ts:1:8: ",
            url_of(dir.path(), "One.qml")
        )),
        "{err}"
    );
}

#[test]
fn an_app_hands_its_diagnostics_to_the_application() {
    let dir = checked_dir();
    let seen: Rc<RefCell<Vec<Diagnostic>>> = Rc::default();
    let into = seen.clone();
    let (engine, root) = ljos::App::new("Test")
        .qml_diagnostics(move |ds| into.borrow_mut().extend_from_slice(ds))
        .qml_dir(dir.path(), "Fine")
        .unwrap()
        .build()
        .unwrap();
    assert!(engine.is_alive(root));
    let seen = seen.borrow();
    assert!(
        seen.iter()
            .any(|d| d.key == "Fails" && d.severity == Severity::Error)
    );
    assert!(
        seen.iter()
            .any(|d| d.key == "Warns" && d.severity == Severity::Warning)
    );
}

#[test]
fn an_app_that_fails_on_errors_has_shown_them_first() {
    let dir = checked_dir();
    let seen = Rc::new(RefCell::new(0));
    let into = seen.clone();
    let err = ljos::App::new("Test")
        .qml_errors(ljos::dev::OnError::Fail)
        .qml_diagnostics(move |ds| *into.borrow_mut() += ds.len())
        .qml_dir(dir.path(), "Fine")
        .unwrap_err();
    // What failed is in the error as well as in its text.
    let ljos::dev::CompileError::Failed { errors, .. } = &err else {
        panic!("{err:?}");
    };
    assert!(errors.iter().any(|d| d.key == "Fails"), "{errors:?}");
    let err = err.to_string();
    assert!(err.contains("did not compile"), "{err}");
    assert!(err.contains("Fails.qml:4:1: error: "), "{err}");
    assert!(*seen.borrow() >= 2);
}

/// A directory a migration left both files of one name in.
fn clashing_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem { property string by: pad.by; Pad { id: pad } }\n",
    );
    write(
        dir.path(),
        "Pad.qml",
        "import QtQuick\nItem { property string by: \"qml\" }\n",
    );
    write(
        dir.path(),
        "Pad.ljos",
        "import Ljos.Ui\nItem { property string by: \"ljos\" }\n",
    );
    dir
}

#[test]
fn of_two_files_of_one_name_the_ljos_one_runs_and_the_other_is_a_warning() {
    let dir = clashing_dir();
    let engine = ljos::engine();
    let found = ljos::dev::compile_quiet(&[dir.path()], Some(&engine)).unwrap();
    assert!(!found.has_errors(), "{:?}", found.diagnostics);
    let said: Vec<_> = found
        .diagnostics
        .iter()
        .filter(|d| d.path == dir.path().join("Pad.qml"))
        .map(|d| (d.severity, d.message.as_str()))
        .collect();
    assert_eq!(
        said,
        [(Severity::Warning, "`Pad.ljos` is read in its place")]
    );
    assert_eq!(found.source.failures().count(), 0);
    assert_eq!(found.source.keys().collect::<Vec<_>>(), ["Main", "Pad"]);
    let root = ljos::create_root(&engine, found.source, "Main").unwrap();
    assert_eq!(text(&engine, root, "by"), "ljos");

    // Nor does it fail an application that wants no file to fail.
    let engine = ljos::engine();
    let source =
        ljos::dev::compile_dirs(&[dir.path()], Some(&engine), ljos::dev::OnError::Fail).unwrap();
    let root = ljos::create_root(&engine, source, "Main").unwrap();
    assert_eq!(text(&engine, root, "by"), "ljos");

    let (engine, root) = ljos::App::new("Test")
        .qml_dirs([dir.path()], "Main")
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(text(&engine, root, "by"), "ljos");
}

#[test]
fn a_ljos_file_that_cannot_be_read_is_a_warning_and_the_qml_one_beside_it_is_not_read_for_it() {
    let dir = clashing_dir();
    write(
        dir.path(),
        "Main.qml",
        "import QtQuick\nItem { property string by: \"main\" }\n",
    );
    std::fs::write(dir.path().join("Pad.ljos"), b"Item { \xff\xfe }").unwrap();
    let engine = ljos::engine();
    let found = ljos::dev::compile_quiet(&[dir.path()], Some(&engine)).unwrap();
    assert!(!found.has_errors(), "{:?}", found.diagnostics);
    for (file, why) in [
        ("Pad.ljos", "not UTF-8"),
        ("Pad.qml", "`Pad.ljos` has its name, and cannot be read"),
    ] {
        let said: Vec<_> = found
            .diagnostics
            .iter()
            .filter(|d| d.path == dir.path().join(file))
            .map(|d| (d.severity, d.message.as_str()))
            .collect();
        assert_eq!(said, [(Severity::Warning, why)], "{file}");
    }
    // Whatever names the type is told why there is none.
    assert_eq!(
        found.source.failures().collect::<Vec<_>>(),
        [("Pad", "not UTF-8")]
    );
    assert_eq!(found.source.keys().collect::<Vec<_>>(), ["Main"]);

    // Nor does it fail an application that wants no file to fail.
    let engine = ljos::engine();
    let source =
        ljos::dev::compile_dirs(&[dir.path()], Some(&engine), ljos::dev::OnError::Fail).unwrap();
    let root = ljos::create_root(&engine, source, "Main").unwrap();
    assert_eq!(text(&engine, root, "by"), "main");

    let (engine, root) = ljos::App::new("Test")
        .qml_dirs([dir.path()], "Main")
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(text(&engine, root, "by"), "main");
}

#[test]
fn a_script_that_cannot_be_read_is_a_warning_and_an_error_where_it_is_imported() {
    let dir = tempfile::tempdir().unwrap();
    let main = "import QtQuick\nItem { property string by: \"main\" }\n";
    write(dir.path(), "Main.qml", main);
    let calc = dir.path().join("calc.js");
    std::fs::write(&calc, b"function by() { \xff\xfe }").unwrap();
    let said = |of: &Path| {
        let found = ljos::dev::compile_quiet(&[dir.path()], Some(&ljos::engine())).unwrap();
        let said: Vec<_> = found
            .diagnostics
            .iter()
            .filter(|d| d.path == of)
            .map(|d| (d.severity, d.message.clone()))
            .collect();
        let failed: Vec<String> = found.source.failures().map(|(k, _)| k.to_owned()).collect();
        (said, failed)
    };
    let unread = vec![(Severity::Warning, "not UTF-8".to_owned())];
    assert_eq!(said(&calc), (unread.clone(), vec![]));
    let fails = || {
        let engine = ljos::engine();
        ljos::dev::compile_dirs(&[dir.path()], Some(&engine), ljos::dev::OnError::Fail).is_err()
    };
    assert!(!fails(), "nothing imports it");

    let imports =
        "import QtQuick\nimport \"calc.js\" as Calc\nItem { property string by: Calc.by() }\n";
    write(dir.path(), "Main.qml", imports);
    assert_eq!(said(&calc), (unread, vec!["Main".to_owned()]));
    let (of_main, _) = said(&dir.path().join("Main.qml"));
    let why = "the script \"calc.js\" is unavailable: it is not UTF-8".to_owned();
    assert!(of_main.contains(&(Severity::Error, why)), "{of_main:?}");
    assert!(fails(), "Main imports it");
}
