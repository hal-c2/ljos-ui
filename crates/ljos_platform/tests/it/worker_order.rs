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
/// of the grace a retired script has, so it is not cut off. `spin` is
/// answered at once and then never returns: retired, it is cut off.
const OLD: &str = r#"
WorkerScript.onMessage = function (message) {
    if (message === "slow") {
        const until = Date.now() + 100
        while (Date.now() < until) {}
    }
    WorkerScript.sendMessage("old " + message)
    if (message === "spin") {
        while (true) {}
    }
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
    property string events: ""
    property var worker: WorkerScript {
        id: script
        source: "qrc:/old.js"
        onReadyChanged: root.events += "ready " + script.ready + ", "
        onMessage: (answer) => {
            root.replies += answer + " "
            root.events += answer + ", "
        }
    }
    function send(text) { script.sendMessage(text) }
    function sendAndSwitch(text) { script.sendMessage(text); script.source = "qrc:/new.js" }
    function sendAndClear(text) { script.sendMessage(text); script.source = "" }
    function switchTo() { script.source = "qrc:/new.js" }
}
"#;

fn load(e: &Engine) -> ObjectId {
    use ljos_compiler::Project;
    ljos_quick::register(e);
    let platform = Platform::of(e);
    platform.register_resource("qrc:/old.js", OLD.as_bytes());
    platform.register_resource("qrc:/new.js", NEW.as_bytes());
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", MAIN);
    create(e, &project)
}

fn create(e: &Engine, project: &ljos_compiler::Project<ljos_front::QtTypeOracle>) -> ObjectId {
    use ljos_compiler::compile_file;
    let c = compile_file(project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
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

/// qml6 keeps a new source's `ready` false while the old script still
/// works on what it was sent (features/language/worker-script.feature).
#[test]
fn a_new_source_turns_ready_after_the_old_scripts_last_answer() {
    let e = Engine::new();
    let root = load(&e);
    settle(&e);
    call(&e, root, "sendAndSwitch", &["slow"]);
    settle(&e);
    let events = e.read_by_name(root, "events").to_js_string();
    assert_eq!(
        events.as_str(),
        "ready true, ready false, old slow, ready true, "
    );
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

#[test]
fn an_old_script_that_outlasts_its_grace_is_cut_off_and_the_new_one_answers() {
    let e = Engine::new();
    let root = load(&e);
    settle(&e);
    call(&e, root, "sendAndSwitch", &["spin"]);
    call(&e, root, "send", &["c"]);
    settle(&e);
    call(&e, root, "send", &["d"]);
    settle(&e);
    assert_eq!(replies(&e, root), "old spin new c new d ");
    assert_eq!(
        ljos_platform::running_workers(&e),
        1,
        "only the new script runs"
    );
}

/// A typed module that answers with its own name.
fn answers_as(name: &str) -> String {
    format!(
        "export function onMessage(message: string): string {{ return \"{name} \" + message }}\n"
    )
}

/// A `Worker` (Ljos.Core) whose `terminate` stops its workers at once,
/// where a change of `module` retires them. The spare Worker ships
/// `new.lts` with the file, so that the first may be switched to it.
const TYPED: &str = r#"
import Ljos.Core
import Ljos.Ui
Item {
    id: root
    property string replies: ""
    property bool up: worker.ready
    Worker {
        id: worker
        module: "./old.lts"
        onMessage: (answer) => root.replies += answer + " "
    }
    Worker { module: "./new.lts" }
    function send(text: string) { worker.postMessage(text) }
    function stopAndSwitch() {
        worker.terminate()
        worker.module = "./new.lts"
    }
}
"#;

#[test]
fn a_worker_stopped_then_given_a_new_module_answers_with_it() {
    use ljos_compiler::Project;
    let e = Engine::new();
    ljos_quick::register(&e);
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add_ljos("Main", TYPED);
    project.add_script("old.lts", answers_as("old"));
    project.add_script("new.lts", answers_as("new"));
    let root = create(&e, &project);
    settle(&e);
    call(&e, root, "send", &["a"]);
    settle(&e);
    call(&e, root, "stopAndSwitch", &[]);
    call(&e, root, "send", &["b"]);
    settle(&e);
    assert_eq!(replies(&e, root), "old a new b ");
    assert_eq!(
        e.read_by_name(root, "up"),
        Value::Bool(true),
        "the new module is ready"
    );
}

/// A typed module that answers with its own name, and never returns from
/// `spin`: retired, it holds back what the next module says until its
/// grace cuts it off, or it is terminated.
fn spins_as(name: &str) -> String {
    format!(
        "export function onMessage(message: string): string {{\n\
         \x20   if (message === \"spin\") {{ while (true) {{}} }}\n\
         \x20   return \"{name} \" + message\n\
         }}\n"
    )
}

/// A `Worker` whose module is switched while the old one still works, so
/// that what the new one says is held for the old one's last word.
const HELD: &str = r#"
import Ljos.Core
import Ljos.Ui
Item {
    id: root
    property string replies: ""
    Worker {
        id: worker
        module: "./old.lts"
        onMessage: (answer) => root.replies += answer + " "
    }
    Worker { module: "./new.lts" }
    function send(text: string) { worker.postMessage(text) }
    function switchTo() { worker.module = "./new.lts" }
    function stop() { worker.terminate() }
}
"#;

/// Terminating drops what a new module said while the old one, which it
/// waited for, was still ending: nothing of it is delivered, no worker
/// runs on, and the Worker comes to rest. Kept, it would wait for a last
/// word that never comes, and the Worker would never rest.
#[test]
fn a_worker_terminated_while_its_new_module_waits_on_the_old_one_comes_to_rest() {
    use ljos_compiler::Project;
    let e = Engine::new();
    ljos_quick::register(&e);
    // Longer than the wait below: the old module must still be ending when
    // it is terminated, not cut off by a grace that ran out while a loaded
    // machine started the new one.
    ljos_platform::set_retiring_grace(&e, Duration::from_secs(60));
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add_ljos("Main", HELD);
    project.add_script("old.lts", spins_as("old"));
    project.add_script("new.lts", spins_as("new"));
    let root = create(&e, &project);
    settle(&e);
    call(&e, root, "send", &["a"]);
    settle(&e);
    call(&e, root, "send", &["spin"]);
    call(&e, root, "switchTo", &[]);
    call(&e, root, "send", &["b"]);
    // Until the new module has answered `b`: its answer is in the inbox
    // before it rests, and is delivered, to be held, by the pass after.
    let platform = Platform::of(&e);
    let answered = |e: &Engine| {
        ljos_platform::workers(e).iter().any(|w| {
            w.current && w.generation == 2 && w.probe.stats().drained >= 1 && w.probe.at_rest()
        })
    };
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    assert!(
        platform.deliver_until(&e, deadline, &mut |e| answered(e)),
        "the new module answers b"
    );
    platform.deliver(&e);
    assert_eq!(
        replies(&e, root),
        "old a ",
        "the new module's answer waits for the old one's last word"
    );
    assert_eq!(ljos_platform::running_workers(&e), 3, "old, new and spare");
    call(&e, root, "stop", &[]);
    assert_eq!(
        ljos_platform::running_workers(&e),
        1,
        "the spinning old module is cut off with the new one; the spare runs on"
    );
    // `settle` asserts every Worker comes to rest: what was held is gone
    // with the workers that were waited for.
    settle(&e);
    assert_eq!(replies(&e, root), "old a ", "nothing held is delivered");
}
