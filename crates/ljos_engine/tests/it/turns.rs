//! How long a turn of the UI thread takes, and what it was doing: a turn
//! past its budget warns naming what ran, and the watchdog reports a turn
//! that has not ended while it still runs.

use crate::support;

use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use ljos_engine::{JournalKind, Phase, TurnCause, Value};
use ljos_runtime::VirtualClock;
use support::engine;

const SRC: &str = r#"
import QtQuick
Item {
  objectName: "root"
  property int base: 1
  property int told: 0
  onBaseChanged: told += 1
}
"#;

const LOAD: TurnCause = TurnCause::Message {
    mailbox: "application",
    kind: Some("Load"),
};

/// Waits long enough for the watchdog to have spoken, and fails the test
/// with what it waited for rather than hang.
const PATIENCE: Duration = Duration::from_secs(30);

#[test]
fn a_turn_within_its_budget_says_nothing() {
    let h = engine();
    h.engine.set_turn_budget(Some(Duration::from_secs(60)));
    h.engine.turn(None, || ());
    assert!(h.warnings().is_empty());
}

#[test]
fn host_code_past_the_budget_warns_how_long_it_took() {
    let h = engine();
    h.engine.set_turn_budget(Some(Duration::from_millis(5)));
    h.engine
        .turn(None, || std::thread::sleep(Duration::from_millis(20)));
    let warnings = h.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let w = &warnings[0];
    assert!(
        w.starts_with("a turn of the UI thread took ")
            && w.ends_with(
                " ms, longer than its budget of 5 ms: host code run with `Engine::turn`"
            ),
        "{w}"
    );
}

#[test]
fn a_turn_takes_as_long_as_the_clock_given_says() {
    let h = engine();
    let clock = VirtualClock::new();
    h.engine.set_turn_clock(Some(Rc::new(clock.clone())));
    h.engine.set_turn_budget(Some(Duration::from_millis(100)));
    h.engine.record_turns(true);
    // At the budget is within it.
    h.engine.turn(None, || clock.advance_ms(100));
    assert!(h.warnings().is_empty());
    h.engine.turn(None, || clock.advance_ms(101));
    let warnings = h.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0]
            .starts_with("a turn of the UI thread took 101 ms, longer than its budget of 100 ms"),
        "{}",
        warnings[0]
    );
    let record = h.engine.recorded_turns().expect("recording");
    let took: Vec<_> = record.slowest.iter().map(|t| t.took.as_millis()).collect();
    assert_eq!(took, [101, 100]);
}

#[test]
fn a_turn_ends_on_the_clock_it_began_on() {
    let h = engine();
    let clock = VirtualClock::new();
    h.engine.set_turn_clock(Some(Rc::new(clock.clone())));
    h.engine.record_turns(true);
    let other = VirtualClock::new();
    other.advance_ms(60_000);
    h.engine.turn(None, || {
        clock.advance_ms(7);
        h.engine.set_turn_clock(Some(Rc::new(other.clone())));
    });
    h.engine.turn(None, || other.advance_ms(3));
    let record = h.engine.recorded_turns().expect("recording");
    let took: Vec<_> = record.slowest.iter().map(|t| t.took.as_millis()).collect();
    assert_eq!(took, [7, 3]);
}

#[test]
fn a_message_past_the_budget_is_named_by_its_kind() {
    let h = engine();
    h.engine.set_turn_budget(Some(Duration::from_millis(5)));
    h.engine
        .turn_for(LOAD, None, || std::thread::sleep(Duration::from_millis(20)));
    let warnings = h.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].ends_with("message `Load` of mailbox `application`"),
        "{}",
        warnings[0]
    );
}

#[test]
fn a_handler_past_the_budget_is_named_with_its_object_and_place() {
    let h = engine();
    let root = h.load(SRC);
    // Any handler takes longer than a nanosecond: QML has no way to sleep.
    h.engine.set_turn_budget(Some(Duration::from_nanos(1)));
    h.set(root, "base", Value::Int(2));
    let warnings = h.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let w = &warnings[0];
    assert!(w.contains("longer than its budget of 0 ms: "), "{w}");
    assert!(w.contains("handler onBaseChanged of Main \"root\""), "{w}");
    assert!(w.ends_with(" declared at file:///Main.qml:3:1"), "{w}");
}

#[test]
fn a_handler_inside_a_frame_is_named_with_its_object_and_place() {
    let h = engine();
    let root = h.load(SRC);
    h.engine.set_turn_budget(Some(Duration::from_nanos(1)));
    h.engine.turn_for(TurnCause::Frame, None, || {
        h.set(root, "base", Value::Int(2));
    });
    let warnings = h.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let w = &warnings[0];
    assert!(w.contains("a frame of the scene"), "{w}");
    assert!(w.contains("handler onBaseChanged of Main \"root\""), "{w}");
    assert!(w.ends_with(" declared at file:///Main.qml:3:1"), "{w}");
}

#[test]
fn only_the_outermost_of_nested_turns_is_timed() {
    let h = engine();
    h.engine.set_turn_budget(Some(Duration::from_millis(5)));
    h.engine.turn_for(LOAD, None, || {
        h.engine
            .turn(None, || std::thread::sleep(Duration::from_millis(20)));
    });
    let warnings = h.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].ends_with("message `Load` of mailbox `application`"));
}

#[test]
fn warnings_of_turns_close_together_are_counted_into_the_next() {
    let h = engine();
    h.engine.set_turn_budget(Some(Duration::from_nanos(1)));
    for _ in 0..3 {
        h.engine.turn(None, || ());
    }
    // The first warns; the two after it within a second are not said
    // apart, and the next one said counts them.
    assert_eq!(h.warnings().len(), 1);
}

#[test]
fn the_journal_lists_host_work_with_its_time() {
    let h = engine();
    h.engine.set_journaled(true);
    h.engine
        .turn_for(LOAD, None, || std::thread::sleep(Duration::from_millis(2)));
    let j = h.engine.take_journal();
    let host: Vec<_> = j
        .entries
        .iter()
        .filter(|e| e.kind == JournalKind::Host)
        .collect();
    assert_eq!(host.len(), 1, "{:?}", j.entries);
    assert_eq!(host[0].type_name.as_ref() as &str, "application");
    assert_eq!(host[0].name.as_ref() as &str, "Load");
    assert!(host[0].took.unwrap() >= Duration::from_millis(2));
}

#[test]
fn another_thread_reads_the_turn_in_progress_and_its_phase() {
    let h = engine();
    let marker = h.engine.turn_marker();
    assert!(marker.in_progress().is_none(), "no turn runs yet");
    let seen = h.engine.turn_for(LOAD, None, || {
        let _layout = h.engine.enter_phase(Phase::Layout);
        let m = marker.clone();
        std::thread::spawn(move || m.in_progress())
            .join()
            .expect("the reader ends")
    });
    let turn = seen.expect("returns").expect("a turn was in progress");
    assert_eq!(turn.phase, Phase::Layout);
    assert_eq!(turn.started_by, "message `Load` of mailbox `application`");
    assert!(marker.in_progress().is_none(), "the turn ended");
    assert_eq!(marker.phase(), Phase::Idle);
}

#[test]
fn the_watchdog_reports_a_blocked_turn_before_it_ends() {
    let h = engine();
    let marker = h.engine.watch_turns(Duration::from_millis(20));
    let (tx, rx) = mpsc::channel::<String>();
    marker.set_reporter(move |text| {
        let _ = tx.send(text.to_owned());
    });
    // The turn cannot end before the watchdog spoke: it waits for that.
    let report = h
        .engine
        .turn_for(LOAD, None, || {
            let _layout = h.engine.enter_phase(Phase::Layout);
            rx.recv_timeout(PATIENCE)
        })
        .expect("returns")
        .expect("the watchdog reported the turn while it ran");
    assert!(
        report.starts_with("the UI thread is stuck: turn "),
        "{report}"
    );
    assert!(
        report.contains("message `Load` of mailbox `application`"),
        "{report}"
    );
    assert!(report.ends_with("is in phase layout"), "{report}");
    // And when it does end, the app's log says so with its time.
    let warnings = h.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].ends_with("; the watchdog reported it while it ran"),
        "{}",
        warnings[0]
    );
}

#[test]
fn a_watchdog_report_within_the_budget_does_not_claim_it_was_exceeded() {
    let h = engine();
    h.engine.set_turn_budget(Some(Duration::from_secs(60)));
    let marker = h.engine.watch_turns(Duration::from_millis(20));
    let (tx, rx) = mpsc::channel::<String>();
    marker.set_reporter(move |text| {
        let _ = tx.send(text.to_owned());
    });
    h.engine.turn(None, || {
        rx.recv_timeout(PATIENCE)
            .expect("the watchdog reported the turn while it ran");
    });

    let warnings = h.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let w = &warnings[0];
    assert!(!w.contains("longer than its budget"), "{w}");
    assert!(
        w.ends_with("; the watchdog reported it while it ran"),
        "{w}"
    );
}

thread_local! {
    static NAMED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// An `objectName` that runs a turn of its own when it is read, as a lazy
/// binding with a side effect could.
fn naming_starts_a_turn(
    e: &ljos_engine::Engine,
    _: ljos_engine::ObjectId,
    _: ljos_engine::PropIndex,
) -> Value {
    NAMED.with(|n| n.set(n.get() + 1));
    let naming = TurnCause::Message {
        mailbox: "naming",
        kind: None,
    };
    e.turn_for(naming, None, || ());
    Value::String("named".into())
}

#[test]
fn a_turn_started_while_a_recorded_turn_is_named_leaves_its_warning_alone() {
    let h = engine();
    let root = h.load(SRC);
    h.engine
        .make_on_read_by(
            root,
            ljos_engine::QtObject::OBJECT_NAME.index,
            naming_starts_a_turn,
        )
        .expect("root is alive");
    h.engine.record_turns(true);
    h.engine.set_turn_budget(Some(Duration::from_secs(60)));
    let marker = h.engine.watch_turns(Duration::from_millis(20));
    let (tx, rx) = mpsc::channel::<String>();
    marker.set_reporter(move |text| {
        let _ = tx.send(text.to_owned());
    });
    NAMED.with(|n| n.set(0));
    h.engine.turn_for(LOAD, Some(root), || {
        rx.recv_timeout(PATIENCE)
            .expect("the watchdog reported the turn while it ran");
    });
    // The record names the turn, which reads objectName, which runs a
    // turn of its own after this one's depth is back at 0.
    assert!(NAMED.with(std::cell::Cell::get) >= 1, "the turn was named");
    let record = h.engine.recorded_turns().expect("recording");
    assert_eq!(record.turns, 2, "{record:?}");
    assert!(
        record.slowest.first().is_some_and(|t| t
            .started_by
            .starts_with("message `Load` of mailbox `application`")),
        "{record:?}"
    );
    // The warning is the watched turn's: its cause and its watchdog
    // report, not the naming turn's.
    let warnings = h.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let w = &warnings[0];
    assert!(
        w.contains(": message `Load` of mailbox `application` of "),
        "{w}"
    );
    assert!(!w.contains("naming"), "{w}");
    assert!(
        w.ends_with("; the watchdog reported it while it ran"),
        "{w}"
    );
}
