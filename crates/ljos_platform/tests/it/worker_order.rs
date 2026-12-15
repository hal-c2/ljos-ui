//! A WorkerScript whose source changes answers what was sent before the
//! change with the old script, before anything the new script says
//! (`features/language/worker-script.feature`, "A new source runs a fresh
//! script, after what was sent before it"). Each worker answers from a
//! thread of its own, so the order cannot rest on which thread is quicker:
//! here the old script is made the slower one, which is how the scenario
//! once failed on CI, and the new script's answer must still come after.
#![cfg(feature = "worker")]

use std::time::Duration;

use ljos_engine::{Engine, ObjectId, Value};
use ljos_platform::Platform;

/// Answers `slow` after spinning: long enough that the new script, started
/// after it, answers first unless the owner holds the new one back; short
/// of the grace a retired script has, so it is not cut off.
const OLD: &str = r#"
WorkerScript.onMessage = function (message) {
    if (message === "slow") {
        const until = Date.now() + 100
        while (Date.now() < until) {}
    }
    WorkerScript.sendMessage("old " + message)
}
"#;

const NEW: &str = r#"
WorkerScript.onMessage = function (message) {
    WorkerScript.sendMessage("new " + message)
}
"#;

const MAIN: &str = r#"
import QtQml
QtObject {
    id: root
    property string replies: ""
    property var worker: WorkerScript {
        id: script
        source: "qrc:/old.js"
        onMessage: (answer) => root.replies += answer + " "
    }
    function send(text) { script.sendMessage(text) }
    function sendAndSwitch(text) { script.sendMessage(text); script.source = "qrc:/new.js" }
    function sendAndClear(text) { script.sendMessage(text); script.source = "" }
    function switchTo() { script.source = "qrc:/new.js" }
}
"#;

fn load(e: &Engine) -> ObjectId {
    use ljos_compiler::{Project, compile_file};
    ljos_quick::register(e);
    let platform = Platform::of(e);
    platform.register_resource("qrc:/old.js", OLD.as_bytes());
    platform.register_resource("qrc:/new.js", NEW.as_bytes());
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", MAIN);
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = ljos_engine::MapSource::new();
    files.insert("Main", c.file);
    e.set_component_source(files);
    let root = e
        .create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|err| panic!("Main: {err}"));
    e.run_pending_calls();
    root
}

fn call(e: &Engine, root: ObjectId, method: &str, args: &[&str]) {
    let args: Vec<Value> = args.iter().map(|a| Value::from(*a)).collect();
    e.invoke_by_name(root, method, &args)
        .unwrap_or_else(|err| panic!("{method}: {err}"));
}

fn settle(e: &Engine) {
    assert!(
        ljos_platform::let_workers_run(e, Duration::from_secs(10)),
        "the workers answer everything they were sent"
    );
}

fn replies(e: &Engine, root: ObjectId) -> String {
    e.read_by_name(root, "replies")
        .to_js_string()
        .as_str()
        .to_owned()
}

#[test]
fn the_old_scripts_slow_answer_comes_before_the_new_scripts_quick_one() {
    let e = Engine::new();
    let root = load(&e);
    settle(&e);
    call(&e, root, "send", &["a"]);
    call(&e, root, "sendAndSwitch", &["slow"]);
    call(&e, root, "send", &["c"]);
    settle(&e);
    call(&e, root, "send", &["d"]);
    settle(&e);
    assert_eq!(replies(&e, root), "old a old slow new c new d ");
}

#[test]
fn a_source_cleared_then_named_again_answers_in_the_order_sent() {
    let e = Engine::new();
    let root = load(&e);
    settle(&e);
    call(&e, root, "sendAndClear", &["slow"]);
    call(&e, root, "switchTo", &[]);
    call(&e, root, "send", &["c"]);
    settle(&e);
    assert_eq!(replies(&e, root), "old slow new c ");
}

#[test]
fn a_worker_script_destroyed_with_answers_on_their_way_delivers_none() {
    let e = Engine::new();
    let root = load(&e);
    settle(&e);
    call(&e, root, "sendAndSwitch", &["slow"]);
    call(&e, root, "send", &["c"]);
    let worker = e.read_by_name(root, "worker");
    let Value::Object(worker) = worker else {
        panic!("the WorkerScript: {worker:?}");
    };
    e.destroy(worker);
    e.process_deferred_deletes();
    assert!(!e.is_alive(worker), "the WorkerScript is gone");
    settle(&e);
    assert_eq!(replies(&e, root), "");
    assert_eq!(ljos_platform::running_workers(&e), 0);
}
