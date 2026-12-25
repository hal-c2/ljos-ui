//! `App::user_qml` lays a user's files over the application where a
//! shell runs it. A host that opens the application with `build` or
//! `build_engine` has no loop to apply them in: it is told, never left
//! to find the setting dropped.
#![cfg(all(feature = "user-qml", feature = "shell"))]

use ljos::prelude::*;

const MAIN: &str = "import QtQuick\nItem { objectName: \"root\" }\n";

fn app(dir: &std::path::Path) -> ljos::App {
    use ljos_compiler::{Project, compile_file};
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", MAIN);
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "Main: {:?}", c.diagnostics);
    let mut pack = ljos::MapSource::new();
    pack.insert("Main", c.file);
    ljos::App::new("Shell")
        .source(pack)
        .user_qml(ljos::UserQml::dir(dir))
        .root("Main")
}

fn told(engine: &Engine) -> Vec<String> {
    engine
        .take_log()
        .into_iter()
        .filter(|e| e.level == LogLevel::Warning && e.message.contains("App::user_qml"))
        .map(|e| e.message)
        .collect()
}

#[test]
fn a_built_engine_says_it_applies_no_user_files() {
    let dir = tempfile::tempdir().expect("a directory");
    let engine = app(dir.path()).log_to_stderr(false).build_engine();
    let told = told(&engine);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("build_engine"), "{told:?}");
}

#[test]
fn a_built_application_says_it_applies_no_user_files() {
    let dir = tempfile::tempdir().expect("a directory");
    let (engine, root) = app(dir.path())
        .log_to_stderr(false)
        .build()
        .expect("the root is made");
    assert_eq!(engine.read_by_name(root, "objectName"), Value::from("root"));
    assert_eq!(told(&engine).len(), 1);
}

/// Runs `run` on its own thread, failing the test if it has not ended
/// within a limit: a run that never quits would hang the test instead.
fn within_limit<T: Send + 'static>(run: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(run());
    });
    rx.recv_timeout(std::time::Duration::from_secs(60))
        .expect("the headless run ends when the application quits")
}

#[test]
fn a_pack_laid_under_a_users_files_still_loads_its_pictures() {
    const QUITS: &str = "import QtQuick\nItem {\n    Timer { interval: 10; running: true; \
                         onTriggered: Qt.quit() }\n}\n";
    let found = within_limit(|| {
        use ljos_compiler::{Project, compile_file};
        let dir = tempfile::tempdir().expect("a directory");
        let mut project = Project::new(ljos_front::QtTypeOracle);
        project.add("Main", QUITS);
        let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
        assert!(!c.has_errors(), "Main: {:?}", c.diagnostics);
        let mut pack = ljos::MapSource::new();
        pack.insert("Main", c.file);
        pack.insert_resource("img/dot.png", b"not a picture".to_vec());
        let url = pack.resource_url("img/dot.png");
        let found = std::rc::Rc::new(std::cell::Cell::new(false));
        let seen = std::rc::Rc::clone(&found);
        let exit = ljos::App::new("Pictures")
            .source(pack)
            .user_qml(ljos::UserQml::dir(dir.path()).watch(false))
            .log_to_stderr(false)
            .run_headless_with(move |setup| {
                let platform = ljos_platform::Platform::of(setup.engine());
                seen.set(platform.resource(&url).is_some());
                setup
                    .engine()
                    .create_from_url("Main", None, Vec::new())
                    .map_err(|e| -> ljos::SetupError { e.to_string().into() })
            })
            .expect("the headless run");
        assert_eq!(exit.code(), 0);
        found.get()
    });
    assert!(found, "the pack's picture is what its URL loads");
}
