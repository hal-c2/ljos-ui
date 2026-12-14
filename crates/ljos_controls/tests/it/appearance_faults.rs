//! `Appearance` reads the window's, `Colors`, where no item gives a member.
//! Read while the script heap is full, what `Colors` holds faults, and what
//! read `Appearance` meanwhile reads the window's once there is room again
//! (issue #1366). `Colors` runs no script while it is made, so the heap
//! faults its bindings, which are tried again, rather than its making.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use ljos_engine::{Color, Engine, ObjectId, Value, WriteKind};
use ljos_runtime::{Clock, VirtualClock};

const MAIN: &str = r#"
import QtQuick
import Ljos.Design
Item {
    id: root
    objectName: "root"
    property bool on: false
    property color accent: root.on ? Appearance.accent : "transparent"
    function litter(n) {
        for (let i = 0; i < n; i++) { const a = { b: [i, i + 1, "x" + i] }; a.self = a }
    }
}
"#;

fn load(e: &Engine) -> ObjectId {
    use ljos_compiler::{Project, compile_file};
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", MAIN);
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = ljos_engine::MapSource::new();
    files.insert("Main", c.file);
    e.set_component_source(files);
    e.create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|err| panic!("Main: {err}"))
}

fn accent(e: &Engine, root: ObjectId) -> Color {
    let p = e.find_property(root, "accent").expect("accent");
    match e.read(root, p) {
        Value::Color(c) => c,
        other => panic!("accent is {other:?}"),
    }
}

/// Runs the timers due next: what faulted is tried again once its wait is
/// over.
fn wait_out(e: &Engine, clock: &VirtualClock) -> Duration {
    let due = e.next_timer_deadline().expect("it is tried again");
    let wait = due.saturating_since(clock.now());
    clock.set(due);
    e.advance_timers(clock.now());
    wait
}

#[test]
fn appearance_read_while_the_heap_was_full_reads_the_window_once_there_is_room() {
    let e = Engine::new();
    ljos_quick::register(&e);
    ljos_controls::register(&e);
    let clock = Arc::new(VirtualClock::new());
    e.set_clock(Rc::new(clock.clone()));
    let root = load(&e);
    // The heap a few kilobytes from full: what `Colors` holds does not fit.
    e.invoke_by_name(root, "litter", &[Value::from(0.0)])
        .unwrap();
    assert!(e.collect_garbage());
    let held = e.script_memory().unwrap().bytes;
    assert!(e.set_script_heap_limit(Some(held + 4 * 1024)));
    let on = e.find_property(root, "on").unwrap();
    e.write(root, on, Value::Bool(true), WriteKind::Imperative)
        .unwrap();
    assert_eq!(
        accent(&e, root),
        Color::INVALID,
        "the window's accent faulted"
    );
    let warned = e.take_warnings();
    assert!(
        warned
            .iter()
            .any(|w| w.contains("JS heap limit exceeded") && w.contains("Colors.qml")),
        "{warned:?}"
    );
    assert!(e.set_script_heap_limit(None));
    while e.next_timer_deadline().is_some() && accent(&e, root) == Color::INVALID {
        let wait = wait_out(&e, &clock);
        assert!(wait <= Duration::from_secs(60), "{wait:?}");
    }
    assert_ne!(accent(&e, root), Color::INVALID, "the window's accent");
}
