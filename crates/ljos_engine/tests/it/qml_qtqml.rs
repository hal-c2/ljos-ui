//! The QtQml module: `Connections`, `Timer`, `Qt.callLater`, `QtObject`.

use crate::support;

use std::cell::Cell;
use std::rc::Rc;

use ljos_engine::Value;
use ljos_runtime::Clock;
use support::engine;

#[test]
fn connections_run_handlers_for_the_targets_signals() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  id: root
  signal ping(int n)
  property int got: 0
  Connections {
    target: root
    function onPing(n) { root.got = n }
  }
}
"#,
    );
    h.engine
        .emit_by_name(root, "ping", &[Value::Int(7)])
        .unwrap();
    assert_eq!(h.num(root, "got"), 7.0);
    assert!(h.warnings().is_empty());
}

#[test]
fn connections_follow_a_new_target_and_can_be_disabled() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  id: root
  property int hits: 0
  property bool on: true
  property Item which: a
  Item { id: a; objectName: "a"; signal ping() }
  Item { id: b; objectName: "b"; signal ping() }
  Connections {
    target: root.which
    enabled: root.on
    function onPing() { root.hits++ }
  }
}
"#,
    );
    let (a, b) = (h.find(root, "a"), h.find(root, "b"));
    h.engine.emit_by_name(a, "ping", &[]).unwrap();
    h.engine.emit_by_name(b, "ping", &[]).unwrap();
    assert_eq!(h.num(root, "hits"), 1.0);
    h.set(root, "which", Value::Object(b));
    h.engine.emit_by_name(a, "ping", &[]).unwrap();
    h.engine.emit_by_name(b, "ping", &[]).unwrap();
    assert_eq!(h.num(root, "hits"), 2.0);
    h.set(root, "on", Value::Bool(false));
    h.engine.emit_by_name(b, "ping", &[]).unwrap();
    assert_eq!(h.num(root, "hits"), 2.0);
}

#[test]
fn connections_warn_about_an_unknown_signal_unless_told_not_to() {
    let h = engine();
    h.load(
        r#"import QtQuick
Item {
  id: root
  Connections { target: root; function onNothing() {} }
  Connections { target: root; ignoreUnknownSignals: true; function onAlsoNothing() {} }
}
"#,
    );
    let w = h.warnings();
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(
        w[0].contains("Detected function \"onNothing\" in Connections element"),
        "{w:?}"
    );
}

#[test]
fn a_repeating_timer_triggers_every_interval() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  Timer { interval: 100; running: true; repeat: true; onTriggered: ticks++ }
}
"#,
    );
    h.pass_ms(99);
    assert_eq!(h.num(root, "ticks"), 0.0);
    h.pass_ms(1);
    assert_eq!(h.num(root, "ticks"), 1.0);
    h.pass_ms(450);
    assert_eq!(h.num(root, "ticks"), 5.0);
}

/// When a repeating timer next fires, as the engine holds it: the host's
/// wake is rounded, this is not.
fn due(h: &support::Harness) -> Option<ljos_runtime::Time> {
    h.engine.running_timers().first().and_then(|t| t.due)
}

/// A handler that ran long finds a repeating timer several intervals
/// behind: it triggers once and keeps its phase, as qml6 does, rather
/// than replaying every interval that came due while the engine was busy.
#[test]
fn a_repeating_timer_held_up_by_a_slow_handler_triggers_once_and_keeps_its_phase() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  Timer { interval: 100; running: true; repeat: true; onTriggered: ticks++ }
}
"#,
    );
    // Other work at 100 ms holds the engine up for 250 ms, as a slow
    // handler on the real clock does.
    let clock = h.clock.clone();
    h.engine
        .call_at(ljos_runtime::Time::from_millis(100), move |_| {
            clock.advance(std::time::Duration::from_millis(250));
        });
    h.clock.set(ljos_runtime::Time::from_millis(100));
    h.engine
        .advance_timers(ljos_runtime::Time::from_millis(100));
    assert_eq!(h.num(root, "ticks"), 1.0);
    // Its runs at 200 and 300 came due while the engine was busy: one,
    // late, stands for them.
    let late = h.clock.now();
    assert_eq!(late, ljos_runtime::Time::from_millis(350));
    h.engine.advance_timers(late);
    assert_eq!(h.num(root, "ticks"), 2.0);
    assert_eq!(due(&h), Some(ljos_runtime::Time::from_millis(400)));
    // Back on its phase: every 100 ms from 400 on.
    h.pass_ms(250);
    assert_eq!(h.num(root, "ticks"), 5.0);
    assert_eq!(due(&h), Some(ljos_runtime::Time::from_millis(700)));
}

/// A slow turn between timers, such as an input handler or the rest of a
/// frame, holds the timer up as a slow handler does: it fires once, late.
#[test]
fn a_repeating_timer_held_up_by_a_slow_turn_triggers_once_and_keeps_its_phase() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  Timer { interval: 100; running: true; repeat: true; onTriggered: ticks++ }
}
"#,
    );
    h.pass_ms(100);
    assert_eq!(h.num(root, "ticks"), 1.0);
    h.engine
        .turn(None, || {
            h.clock.advance(std::time::Duration::from_millis(250))
        })
        .unwrap();
    let late = h.clock.now();
    h.engine.advance_timers(late);
    assert_eq!(h.num(root, "ticks"), 2.0);
    assert_eq!(due(&h), Some(ljos_runtime::Time::from_millis(400)));
}

/// Work earlier in the same `advance_timers` call holds a timer up: its
/// next run, due during that work, is dropped then, not fired late next.
#[test]
fn a_repeating_timer_skips_runs_due_during_earlier_work_in_its_call() {
    let h = engine();
    // Armed before the timer, so it runs first when both are due at 100.
    let clock = h.clock.clone();
    h.engine
        .call_at(ljos_runtime::Time::from_millis(100), move |_| {
            clock.advance(std::time::Duration::from_millis(250));
        });
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  Timer { interval: 50; running: true; repeat: true; onTriggered: ticks++ }
}
"#,
    );
    h.pass_ms(50);
    assert_eq!(h.num(root, "ticks"), 1.0);
    h.clock.set(ljos_runtime::Time::from_millis(100));
    h.engine
        .advance_timers(ljos_runtime::Time::from_millis(100));
    assert_eq!(h.clock.now(), ljos_runtime::Time::from_millis(350));
    // 150 to 350 came while the call's earlier work ran.
    assert_eq!(h.num(root, "ticks"), 2.0);
    assert_eq!(due(&h), Some(ljos_runtime::Time::from_millis(400)));
}

/// The same inside a turn: what the turn did before `advance_timers` is
/// busy time although the turn is only noted when it ends.
#[test]
fn a_repeating_timer_skips_runs_due_during_earlier_work_in_its_turn() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  Timer { interval: 50; running: true; repeat: true; onTriggered: ticks++ }
}
"#,
    );
    h.pass_ms(50);
    assert_eq!(h.num(root, "ticks"), 1.0);
    h.clock.set(ljos_runtime::Time::from_millis(100));
    h.engine
        .turn(None, || {
            h.clock.advance(std::time::Duration::from_millis(250));
            h.engine
                .advance_timers(ljos_runtime::Time::from_millis(100));
        })
        .unwrap();
    assert_eq!(h.num(root, "ticks"), 2.0);
    assert_eq!(due(&h), Some(ljos_runtime::Time::from_millis(400)));
}

/// Time that passed while the engine was idle, as a virtual clock that
/// jumps several intervals in one frame, is caught up on: every run that
/// came due fires.
#[test]
fn a_repeating_timer_catches_up_on_time_that_passed_at_rest() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  Timer { interval: 100; running: true; repeat: true; onTriggered: ticks++ }
}
"#,
    );
    let later = ljos_runtime::Time::from_millis(350);
    h.clock.set(later);
    h.engine.advance_timers(later);
    assert_eq!(h.num(root, "ticks"), 3.0);
    assert_eq!(due(&h), Some(ljos_runtime::Time::from_millis(400)));
}

/// Runs that came due at rest are caught up on although a turn ran after
/// them: only what came due inside the turn is dropped.
#[test]
fn a_repeating_timer_catches_up_on_runs_due_at_rest_before_a_slow_turn() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  Timer { interval: 100; running: true; repeat: true; onTriggered: ticks++ }
}
"#,
    );
    h.clock.set(ljos_runtime::Time::from_millis(350));
    h.engine
        .turn(None, || {
            h.clock.advance(std::time::Duration::from_millis(100))
        })
        .unwrap();
    let late = h.clock.now();
    h.engine.advance_timers(late);
    // 100, 200 and 300 came at rest; 400 came inside the turn.
    assert_eq!(h.num(root, "ticks"), 3.0);
    assert_eq!(due(&h), Some(ljos_runtime::Time::from_millis(500)));
}

/// What some work arms runs up to `by` in one call, and a repeating timer
/// among it still runs once there: the work was busy until `by`, so its
/// next run is the first of its phase after that.
#[test]
fn a_repeating_timer_armed_by_some_work_triggers_once_up_to_its_by() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  Timer { id: t; interval: 100; repeat: true; onTriggered: ticks++ }
  function begin() { t.start() }
}
"#,
    );
    let first = h.engine.next_timer_id();
    h.engine.invoke_by_name(root, "begin", &[]).unwrap();
    let made = first..h.engine.next_timer_id();
    h.engine.advance_timers_made(
        ljos_runtime::Time::ZERO,
        made,
        ljos_runtime::Time::from_millis(350),
    );
    assert_eq!(h.num(root, "ticks"), 1.0);
    assert_eq!(due(&h), Some(ljos_runtime::Time::from_millis(400)));
}

/// Asks for itself again at `at` each time it runs, as an animation whose
/// clock has been taken from it does, up to a bound of its own: a call that
/// ran every one of them would never return.
fn ask_again(e: &ljos_engine::Engine, at: ljos_runtime::Time, runs: Rc<Cell<u32>>) {
    e.call_at(at, move |e| {
        runs.set(runs.get() + 1);
        if runs.get() < 1000 {
            ask_again(e, at, runs);
        }
    });
}

#[test]
fn a_call_that_asks_again_at_a_time_past_runs_once_a_turn() {
    let h = engine();
    h.clock.advance_ms(100);
    let now = h.clock.now();
    for at in [40, 100] {
        let runs = Rc::new(Cell::new(0));
        ask_again(
            &h.engine,
            ljos_runtime::Time::from_millis(at),
            Rc::clone(&runs),
        );
        h.engine.advance_timers(now);
        assert_eq!(runs.get(), 1, "asked for at {at} ms");
        // It is still due, so the host makes its next turn at once.
        assert!(h.engine.next_timer_deadline().is_some_and(|t| t <= now));
        h.engine.advance_timers(now);
        assert_eq!(runs.get(), 2, "asked for at {at} ms");
    }
}

/// Two calls that ask for each other at a time past are no way round it.
#[test]
fn calls_that_ask_for_each_other_at_a_time_past_run_once_a_turn() {
    fn ask(e: &ljos_engine::Engine, at: u64, other: u64, runs: Rc<Cell<u32>>) {
        e.call_at(ljos_runtime::Time::from_millis(at), move |e| {
            runs.set(runs.get() + 1);
            if runs.get() < 1000 {
                ask(e, other, at, runs);
            }
        });
    }
    let h = engine();
    h.clock.advance_ms(100);
    let runs = Rc::new(Cell::new(0));
    ask(&h.engine, 40, 60, Rc::clone(&runs));
    h.engine.advance_timers(h.clock.now());
    // 40 asks for 60, which is after it; 60 asks for 40, which is not.
    assert_eq!(runs.get(), 2);
}

/// A clock that jumped is caught up on in one call: what each run asks for
/// is after the run that asked.
#[test]
fn calls_asked_for_one_after_another_are_caught_up_on_in_one_turn() {
    fn tick(e: &ljos_engine::Engine, at: ljos_runtime::Time, runs: Rc<Cell<u32>>) {
        e.call_at(at, move |e| {
            runs.set(runs.get() + 1);
            tick(e, at + std::time::Duration::from_millis(16), runs);
        });
    }
    let h = engine();
    let runs = Rc::new(Cell::new(0));
    tick(
        &h.engine,
        ljos_runtime::Time::from_millis(16),
        Rc::clone(&runs),
    );
    h.clock.advance_ms(160);
    h.engine.advance_timers(h.clock.now());
    assert_eq!(runs.get(), 10);
    assert_eq!(
        h.engine.next_timer_deadline(),
        Some(ljos_runtime::Time::from_millis(176))
    );
}

/// A 0 ms timer its own handler starts again triggers once a turn, and
/// other timers come in between, as Qt's do.
#[test]
fn a_timer_of_no_interval_started_again_by_its_handler_triggers_once_a_turn() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  property int others: 0
  Timer { id: t; interval: 0; running: true; onTriggered: { ticks++; if (ticks < 1000) t.restart() } }
  Timer { interval: 1; running: true; onTriggered: others++ }
}
"#,
    );
    h.clock.advance_ms(1);
    let now = h.clock.now();
    h.engine.advance_timers(now);
    assert_eq!(h.num(root, "others"), 1.0);
    let first = h.num(root, "ticks");
    assert!(first <= 2.0, "ticked {first} times in one turn");
    h.engine.advance_timers(now);
    assert_eq!(h.num(root, "ticks"), first + 1.0);
}

#[test]
fn a_single_shot_timer_stops_after_triggering() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  property alias active: t.running
  Timer { id: t; interval: 50; running: true; onTriggered: ticks++ }
}
"#,
    );
    h.pass_ms(500);
    assert_eq!(h.num(root, "ticks"), 1.0);
    assert_eq!(h.get(root, "active"), Value::Bool(false));
    // Nothing is scheduled any more: the engine sleeps.
    assert_eq!(h.engine.next_timer_deadline(), None);
}

#[test]
fn a_stopped_or_spent_timer_is_not_listed_as_running() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  Timer { id: tick; interval: 250; repeat: true; running: true }
  Timer { id: once; interval: 50; running: true }
  function halt() { tick.stop() }
}
"#,
    );
    assert_eq!(h.engine.running_timers().len(), 2);
    h.pass_ms(100);
    let left = h.engine.running_timers();
    assert_eq!(left.len(), 1, "the single shot fired");
    assert!(left[0].due.is_some());
    h.engine.invoke_by_name(root, "halt", &[]).unwrap();
    assert!(h.engine.running_timers().is_empty(), "stopped");
}

#[test]
fn timer_start_stop_restart_and_triggered_on_start() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  Timer { id: t; interval: 100; repeat: true; triggeredOnStart: true; onTriggered: ticks++ }
  function go() { t.start() }
  function halt() { t.stop() }
  function again() { t.restart() }
}
"#,
    );
    h.pass_ms(1000);
    assert_eq!(h.num(root, "ticks"), 0.0);
    h.engine.invoke_by_name(root, "go", &[]).unwrap();
    h.engine.invoke_by_name(root, "go", &[]).unwrap();
    // Posted, as in Qt: it fires on the next turn, once.
    assert_eq!(h.num(root, "ticks"), 0.0);
    h.pass_ms(0);
    assert_eq!(h.num(root, "ticks"), 1.0, "triggered on start");
    h.pass_ms(250);
    assert_eq!(h.num(root, "ticks"), 3.0);
    h.engine.invoke_by_name(root, "halt", &[]).unwrap();
    h.pass_ms(500);
    assert_eq!(h.num(root, "ticks"), 3.0);
    h.engine.invoke_by_name(root, "again", &[]).unwrap();
    h.pass_ms(0);
    assert_eq!(h.num(root, "ticks"), 4.0);
}

#[test]
fn a_destroyed_timer_never_fires() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int ticks: 0
  Timer { id: t; objectName: "t"; interval: 10; running: true; repeat: true; onTriggered: ticks++ }
}
"#,
    );
    let t = h.find(root, "t");
    h.engine.destroy_now(t);
    h.pass_ms(100);
    assert_eq!(h.num(root, "ticks"), 0.0);
    assert_eq!(h.engine.next_timer_deadline(), None);
}

#[test]
fn stopping_the_next_timer_wakes_the_host_and_another_does_not() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  Timer { id: soon; interval: 100; running: true }
  Timer { id: late; interval: 900; running: true }
  function stopLate() { late.stop() }
  function stopSoon() { soon.stop() }
}
"#,
    );
    let woke = std::rc::Rc::new(std::cell::Cell::new(0));
    let w = woke.clone();
    h.engine.set_timer_wake(move || w.set(w.get() + 1));
    // Its deadline was not the one the host waits for.
    h.engine.invoke_by_name(root, "stopLate", &[]).unwrap();
    assert_eq!(woke.get(), 0);
    // The host waits for this one: it is told, and asks again.
    h.engine.invoke_by_name(root, "stopSoon", &[]).unwrap();
    assert_eq!(woke.get(), 1);
    assert_eq!(h.engine.next_timer_deadline(), None);
}

#[test]
fn call_later_runs_once_after_the_current_work() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int runs: 0
  function bump() { runs++ }
  Component.onCompleted: { Qt.callLater(bump); Qt.callLater(bump); console.log("now", runs) }
}
"#,
    );
    assert_eq!(h.num(root, "runs"), 0.0);
    assert!(h.engine.has_pending_calls());
    // Due at once, and nothing is once it ran: the host sleeps again.
    assert!(h.engine.next_timer_deadline().is_some());
    h.engine.run_pending_calls();
    assert_eq!(h.num(root, "runs"), 1.0);
    assert_eq!(h.log(), vec!["now 0"]);
    assert_eq!(h.engine.next_timer_deadline(), None);
}

#[test]
fn a_call_queued_while_the_queue_runs_waits_a_frame() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property int runs: 0
  function again() { runs++; if (runs < 1000) Qt.callLater(again) }
  Component.onCompleted: Qt.callLater(again)
}
"#,
    );
    h.engine.run_pending_calls();
    assert_eq!(h.num(root, "runs"), 1.0);
    // Queued again, for the next frame: not due yet, and the host is
    // woken for it, not polled.
    assert!(h.engine.has_pending_calls());
    assert!(!h.engine.has_due_calls());
    h.engine.run_pending_calls();
    assert_eq!(h.num(root, "runs"), 1.0);
    let due = h.engine.next_timer_deadline().expect("a deadline");
    assert!(due > h.engine.now());
    h.pass_ms(100);
    let runs = h.num(root, "runs");
    assert!((6.0..=7.0).contains(&runs), "ran {runs} times in 100 ms");
}

#[test]
fn qt_object_holds_properties_and_object_name() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property QtObject store: QtObject { objectName: "store"; property int count: 2 }
  property int seen: store.count * 3
  property string name: store.objectName
}
"#,
    );
    assert_eq!(h.num(root, "seen"), 6.0);
    assert_eq!(h.get(root, "name").to_js_string().as_str(), "store");
}

#[test]
fn a_deleted_object_reads_as_null_in_js() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property Item kid: Item { objectName: "kid" }
  function isNull() { return kid === null }
}
"#,
    );
    let kid = h.get(root, "kid").as_object().unwrap();
    h.engine.destroy_now(kid);
    let r = h.engine.invoke_by_name(root, "isNull", &[]).unwrap();
    assert_eq!(r, Value::Bool(true));
}

#[test]
fn a_timers_parent_is_the_object_it_is_declared_in() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  id: root
  Item {
    objectName: "panel"
    property int ticks: 0
    property int step: 3
    Timer {
      id: timer
      objectName: "timer"
      property int twice: parent.step * 2
      running: true; repeat: true; interval: 50
      onTriggered: parent.ticks += parent.step
    }
  }
  property bool has: "parent" in timer
  property string name: timer.parent.objectName
}
"#,
    );
    let (panel, timer) = (h.find(root, "panel"), h.find(root, "timer"));
    assert_eq!(h.get(timer, "parent"), Value::Object(panel));
    assert_eq!(h.num(timer, "twice"), 6.0);
    assert_eq!(h.get(root, "has"), Value::Bool(true));
    assert_eq!(h.get(root, "name"), Value::from("panel"));
    h.pass_ms(120);
    assert_eq!(h.num(panel, "ticks"), 6.0);
    assert!(h.warnings().is_empty());
}

#[test]
fn a_timers_parent_follows_its_owner() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  Item { objectName: "a" }
  Item {
    objectName: "b"
    Timer { id: timer; objectName: "timer" }
  }
  property string name: timer.parent ? timer.parent.objectName : "none"
}
"#,
    );
    let (a, timer) = (h.find(root, "a"), h.find(root, "timer"));
    assert_eq!(h.get(root, "name"), Value::from("b"));
    h.engine.set_owner(timer, Some(a)).unwrap();
    assert_eq!(h.get(root, "name"), Value::from("a"));
    h.engine.set_owner(timer, None).unwrap();
    assert_eq!(h.get(root, "name"), Value::from("none"));
}

#[test]
fn parent_inside_a_plain_object_is_the_component_roots_parent() {
    // A `QtObject` has no `parent` property in Qt, so the name is looked
    // up further out and found on the component's root object.
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  id: root
  Item {
    id: inner
    objectName: "inner"
    Item {
      objectName: "panel"
      QtObject {
        objectName: "plain"
        property bool rootsParent: parent === root.parent
        property bool panel: parent !== null && parent.objectName === "panel"
      }
    }
  }
}
"#,
    );
    let plain = h.find(root, "plain");
    assert_eq!(h.get(plain, "rootsParent"), Value::Bool(true));
    assert_eq!(h.get(plain, "panel"), Value::Bool(false));
    assert!(h.warnings().is_empty());
}

const WALL_CLOCK_QML: &str = r#"import QtQuick
Item {
  property double now: Date.now()
  property double made: new Date().getTime()
  property double fixed: new Date(2020, 0, 2).getTime()
  property double parsed: Date.parse("2020-01-02T00:00:00Z")
  property bool isDate: new Date() instanceof Date
}
"#;

#[test]
fn a_pinned_wall_clock_is_what_date_reads_and_moves_with_the_clock() {
    let h = engine();
    h.engine.set_wall_clock_origin(Some(1_791_741_429_000.0));
    assert_eq!(h.engine.wall_clock_ms(), Some(1_791_741_429_000.0));
    let root = h.load(WALL_CLOCK_QML);
    assert_eq!(h.num(root, "now"), 1_791_741_429_000.0);
    assert_eq!(h.num(root, "made"), 1_791_741_429_000.0);
    assert_eq!(h.get(root, "isDate"), Value::Bool(true));
    h.pass_ms(1500);
    assert_eq!(h.engine.wall_clock_ms(), Some(1_791_741_430_500.0));
    // Dates made from arguments are not the clock's business.
    let unpinned = engine();
    let plain = unpinned.load(WALL_CLOCK_QML);
    assert_eq!(h.num(root, "fixed"), unpinned.num(plain, "fixed"));
    assert_eq!(h.num(root, "parsed"), 1_577_923_200_000.0);
}

#[test]
fn an_unpinned_wall_clock_is_the_systems() {
    let h = engine();
    assert_eq!(h.engine.wall_clock_ms(), None);
    let root = h.load(WALL_CLOCK_QML);
    let system = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0;
    assert!((h.num(root, "now") - system).abs() < 60_000.0);
    h.engine.set_wall_clock_origin(Some(0.0));
    h.engine.set_wall_clock_origin(None);
    assert_eq!(h.engine.wall_clock_ms(), None);
}

/// Only a pinned clock puts a function in front of the engine's `Date`:
/// an application on the machine's clock pays nothing for `new Date`.
#[test]
fn an_unpinned_wall_clock_puts_nothing_in_front_of_date() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  function source() { return Date.toString() }
  function pinned() { return new Date().getTime() }
}
"#,
    );
    let native = |h: &support::Harness| match h.engine.invoke_by_name(root, "source", &[]).unwrap()
    {
        Value::String(s) => s.contains("[native code]"),
        v => panic!("{v:?} {:?}", h.warnings()),
    };
    assert!(native(&h));
    h.engine.set_wall_clock_origin(Some(1_791_741_429_000.0));
    assert!(!native(&h));
    assert_eq!(
        h.engine.invoke_by_name(root, "pinned", &[]).unwrap(),
        Value::from(1_791_741_429_000.0)
    );
    h.engine.set_wall_clock_origin(None);
    assert!(native(&h));
}

/// A native deadline a display period away keeps to its time, as a short
/// `Timer` does: the slack that lets timers share a wake would make it a
/// quarter of a period late. A longer one still has that slack.
#[test]
fn a_call_due_within_a_few_frames_is_given_no_slack() {
    let h = engine();
    let now = h.engine.now();
    h.engine
        .call_at(now + std::time::Duration::from_micros(16_667), |_| {});
    assert_eq!(
        h.engine.next_timer_deadline(),
        Some(now + std::time::Duration::from_millis(17)),
        "on its 1 ms boundary"
    );

    let h = engine();
    let now = h.engine.now();
    h.engine
        .call_at(now + std::time::Duration::from_millis(100), |_| {});
    assert_eq!(
        h.engine.next_timer_deadline(),
        Some(now + std::time::Duration::from_millis(104)),
        "may wait for others near it"
    );
}
