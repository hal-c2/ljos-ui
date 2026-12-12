//! A file that makes a `WorkerScript` or a `Worker` in a build without
//! the `worker` feature fails to load saying how to build the workers in
//! (`--with worker`, docs/research/14-tree-shaking.md S5), never with a
//! bare "not installed". Built only without the feature: with it the
//! workers are here.
#![cfg(not(feature = "worker"))]

use ljos_engine::{Engine, EngineError};

fn loaded(source: &str) -> Result<(), EngineError> {
    use ljos_compiler::{Project, compile_file};
    let e = Engine::new();
    ljos_quick::register(&e);
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", source);
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = ljos_engine::MapSource::new();
    files.insert("Main", c.file);
    e.set_component_source(files);
    e.create_from_url("Main", None, Vec::new()).map(|_| ())
}

fn says_how_to_build_them_in(source: &str, names: &str) {
    let err = loaded(source)
        .expect_err("a worker in a build without them")
        .to_string();
    for part in [
        names,
        "its workers were left out of this build",
        "--with worker",
        "the feature `worker` of `ljos`",
    ] {
        assert!(err.contains(part), "{part:?} in {err:?}");
    }
}

#[test]
fn a_worker_script_module_says_how_to_build_the_workers_in() {
    says_how_to_build_them_in(
        "import QtQuick\nimport QtQml.WorkerScript\nItem { WorkerScript { } }\n",
        "QtQml.WorkerScript",
    );
}

#[test]
fn a_worker_script_of_qtqml_says_how_to_build_the_workers_in() {
    says_how_to_build_them_in(
        "import QtQuick\nimport QtQml\nItem { WorkerScript { } }\n",
        "WorkerScript",
    );
}

#[test]
fn a_worker_of_ljos_core_says_how_to_build_the_workers_in() {
    says_how_to_build_them_in(
        "import QtQuick\nimport Ljos.Core\nItem { Worker { } }\n",
        "Worker",
    );
}

#[test]
fn a_build_without_workers_has_none_to_wait_on() {
    let e = Engine::new();
    ljos_quick::register(&e);
    assert!(!ljos_platform::has_workers(&e));
    assert_eq!(ljos_platform::running_workers(&e), 0);
    assert!(ljos_platform::let_workers_run(
        &e,
        std::time::Duration::from_millis(1)
    ));
}
