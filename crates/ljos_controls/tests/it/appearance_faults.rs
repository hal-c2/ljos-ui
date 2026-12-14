//! `Appearance` reads the window's, `Colors`, where no item gives a member.
//! Read while the script heap is full, what `Colors` holds faults, and what
//! read `Appearance` meanwhile reads the window's once there is room again
//! (issue #1366). The module's `Colors` runs no script while it is made, so
//! the heap faults its bindings, which are tried again, rather than its
//! making; a `Colors` an application exported with script of its own is not
//! made at all, and is made again once its wait is over.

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

/// An item that imports nothing of `Ljos.Design`: made and called first,
/// it starts the script runtime, so the heap can be bounded before anything
/// reads `Colors`.
const WARM: &str = r#"
import QtQuick
Item {
    function litter(n) {
        for (let i = 0; i < n; i++) { const a = { b: [i, i + 1, "x" + i] }; a.self = a }
    }
}
"#;

/// A `Colors` an application exported with script of its own, as `ljos
/// design export` lets one be.
fn own_colors() -> String {
    let mut s = String::from(
        "pragma Singleton\nimport QtQuick\nQtObject {\n    property real seedHue: 240\n    \
         property bool dark: false\n    property bool highContrast: false\n    \
         property color accent: \"#3366cc\"\n",
    );
    for i in 0..40 {
        s.push_str(&format!(
            "    function f{i}(a, b) {{ const t = [a, b, \"row {i}\"]; return t.map(x => String(x) + {i}).join(\"-\") }}\n"
        ));
    }
    s.push_str("    Component.onCompleted: seedHue = 200 + f0(1, 2).length\n}\n");
    s
}

/// `Main` made with no room left on the heap and [`own_colors`] over the
/// module's, so that the first read of `Colors` is made under it.
fn load_with_the_heap_full(e: &Engine) -> ObjectId {
    use ljos_compiler::{Project, compile_file};
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", MAIN);
    project.add("Warm", WARM);
    let mut files = ljos_engine::MapSource::new();
    for name in ["Main", "Warm"] {
        let c = compile_file(&project, name).unwrap_or_else(|d| panic!("{d:?}"));
        assert!(!c.has_errors(), "{:?}", c.diagnostics);
        files.insert(name, c.file);
    }
    project.add("Ljos/Design/Colors", &own_colors());
    let c = compile_file(&project, "Ljos/Design/Colors").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut over = ljos_engine::MapSource::new();
    over.insert("Ljos/Design/Colors", c.file);
    e.add_component_library_over(over);
    e.set_component_source(files);
    let warm = e
        .create_from_url("Warm", None, Vec::new())
        .unwrap_or_else(|err| panic!("Warm: {err}"));
    e.invoke_by_name(warm, "litter", &[Value::from(0.0)])
        .unwrap();
    assert!(e.collect_garbage());
    let held = e.script_memory().unwrap().bytes;
    assert!(e.set_script_heap_limit(Some(held)));
    e.create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|err| panic!("Main: {err}"))
}

/// What read `Appearance` while `Colors` could not be made reads it once
/// it is: the lookup that found none is what the timer tells, so it has to
/// be a tracked read.
#[test]
fn appearance_read_while_the_window_colors_could_not_be_made_reads_them_once_made() {
    let e = Engine::new();
    ljos_quick::register(&e);
    ljos_controls::register(&e);
    let clock = Arc::new(VirtualClock::new());
    e.set_clock(Rc::new(clock.clone()));
    let root = load_with_the_heap_full(&e);
    let on = e.find_property(root, "on").unwrap();
    e.write(root, on, Value::Bool(true), WriteKind::Imperative)
        .unwrap();
    assert_eq!(accent(&e, root), Color::INVALID, "no window's accent yet");
    let warned = e.take_warnings();
    assert!(
        warned
            .iter()
            .any(|w| w.contains("the singleton Colors is not available")),
        "{warned:?}"
    );
    assert!(e.set_script_heap_limit(None));
    while e.next_timer_deadline().is_some() && accent(&e, root) == Color::INVALID {
        let wait = wait_out(&e, &clock);
        assert!(wait <= Duration::from_secs(60), "{wait:?}");
    }
    assert_eq!(
        accent(&e, root),
        Color::from_rgba8(0x33, 0x66, 0xcc, 0xff),
        "the window's accent"
    );
    assert_eq!(e.next_timer_deadline(), None, "nothing more to wait for");
}
