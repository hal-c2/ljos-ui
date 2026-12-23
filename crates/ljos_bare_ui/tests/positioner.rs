//! `Row`, `Column`, `Grid` and `Flow` on a device run their `populate`,
//! `add` and `move` transitions, and a `Flow` tells its children where
//! they are (`Positioner`), as the desktop's do: the scenarios of
//! `features/tooling/small-devices.feature`, with their numbers.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use ljos_bare_ui::animation;
use ljos_compiler::{Project, compile_file};
use ljos_engine::{Engine, MapSource, ObjectId, Value};
use ljos_front::QtTypeOracle;
use ljos_runtime::{Time, VirtualClock};

struct App {
    engine: Engine,
    root: ObjectId,
    clock: Arc<VirtualClock>,
    /// How far after [`T0`] the frames have run.
    ran: Cell<u64>,
}

/// Starts at 1 s on the clock, as `tests/animation.rs` does.
const T0: u64 = 1000;

fn load(file: &str, source: &str) -> App {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    let clock = Arc::new(VirtualClock::new());
    clock.set(Time::from_millis(T0));
    engine.set_clock(Rc::new(clock.clone()));
    let mut project = Project::new(QtTypeOracle);
    project.add_file(file, source).expect("a component file");
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = MapSource::new();
    files.insert("Main", c.file);
    engine.set_component_source(files);
    let root = engine
        .create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|e| panic!("Main creates: {e:?}"));
    App {
        engine,
        root,
        clock,
        ran: Cell::new(0),
    }
}

impl App {
    /// The frames up to `ms` after [`T0`], 16 ms apart, as a host steps.
    fn run_to(&self, ms: u64) {
        // A run begun outside a frame takes its start from the next one;
        // a frame now, where the load or the change was, makes the times
        // below the transitions' own.
        let now = Time::from_millis(T0 + self.ran.get());
        self.clock.set(now);
        animation::step(&self.engine, now);
        while self.ran.get() < ms {
            self.ran.set((self.ran.get() + 16).min(ms));
            let now = Time::from_millis(T0 + self.ran.get());
            self.clock.set(now);
            animation::step(&self.engine, now);
        }
    }

    fn find(&self, name: &str) -> ObjectId {
        let mut stack = vec![self.root];
        while let Some(o) = stack.pop() {
            if self
                .engine
                .read_by_name(o, "objectName")
                .to_js_string()
                .as_str()
                == name
            {
                return o;
            }
            stack.extend(self.engine.children(o));
        }
        panic!("no object named {name}")
    }

    fn at(&self, name: &str) -> [f64; 2] {
        let o = self.find(name);
        ["x", "y"].map(|p| self.engine.read_by_name(o, p).to_number())
    }

    fn number(&self, name: &str, prop: &str) -> f64 {
        self.engine.read_by_name(self.find(name), prop).to_number()
    }

    fn set(&self, name: &str, prop: &str, v: Value) {
        self.engine
            .write_by_name(self.find(name), prop, v)
            .unwrap_or_else(|e| panic!("{name}.{prop}: {e}"));
    }
}

/// Four children of 20 by 20 in `kind`, the last of no width, with the
/// scenario's transitions: each linear, over 200 ms.
fn positioned(kind: &str, more: &str) -> String {
    format!(
        r##"
import Ljos.Ui
import Ljos.Layout
Item {{
  {kind} {{
    spacing: 4{more}
    populate: Transition {{ NumberAnimation {{ properties: "x,y"; from: 0; duration: 200 }} }}
    add: Transition {{ NumberAnimation {{ property: "opacity"; from: 0; to: 1; duration: 200 }} }}
    move: Transition {{ NumberAnimation {{ properties: "x,y"; duration: 200 }} }}
    Rectangle {{ objectName: "a"; width: 20; height: 20 }}
    Rectangle {{ objectName: "b"; width: 20; height: 20 }}
    Rectangle {{ objectName: "c"; width: 20; height: 20 }}
    Rectangle {{ objectName: "late"; width: 0; height: 20 }}
  }}
}}
"##
    )
}

const KINDS: [(&str, &str, [[f64; 2]; 3]); 4] = [
    ("Row", "", [[0.0, 0.0], [24.0, 0.0], [48.0, 0.0]]),
    ("Column", "", [[0.0, 0.0], [0.0, 24.0], [0.0, 48.0]]),
    (
        "Grid",
        "; columns: 2",
        [[0.0, 0.0], [24.0, 0.0], [0.0, 24.0]],
    ),
    (
        "Flow",
        "; width: 50",
        [[0.0, 0.0], [24.0, 0.0], [0.0, 24.0]],
    ),
];

#[track_caller]
fn near(got: [f64; 2], want: [f64; 2], what: &str) {
    assert!(
        (got[0] - want[0]).abs() <= 0.5 && (got[1] - want[1]).abs() <= 0.5,
        "{what}: at {got:?}, want {want:?}"
    );
}

#[test]
fn each_positioner_brings_its_children_in_from_where_populate_starts() {
    for (kind, more, places) in KINDS {
        let app = load("Main.ljos", &positioned(kind, more));
        app.run_to(100);
        for (name, place) in ["a", "b", "c"].into_iter().zip(places) {
            near(
                app.at(name),
                place.map(|p| p / 2.0),
                &format!("{kind} {name} half way"),
            );
        }
        app.run_to(300);
        for (name, place) in ["a", "b", "c"].into_iter().zip(places) {
            near(app.at(name), place, &format!("{kind} {name} there"));
        }
    }
}

#[test]
fn a_child_that_leaves_moves_the_rest_and_one_that_joins_fades_in() {
    for (kind, more, places) in KINDS {
        let app = load("Main.ljos", &positioned(kind, more));
        app.run_to(300);
        app.set("a", "width", Value::Real(0.0));
        app.set("late", "width", Value::Real(20.0));
        // b, c and late take the places a, b and c had.
        app.run_to(400);
        near(
            app.at("b"),
            [0, 1].map(|i| (places[1][i] + places[0][i]) / 2.0),
            &format!("{kind} b moving"),
        );
        let fading = app.number("late", "opacity");
        assert!(
            (fading - 0.5).abs() <= 0.05,
            "{kind} late fades in: {fading}"
        );
        app.run_to(600);
        near(app.at("b"), places[0], &format!("{kind} b moved"));
        near(app.at("c"), places[1], &format!("{kind} c moved"));
        near(app.at("late"), places[2], &format!("{kind} late there"));
        assert_eq!(app.number("late", "opacity"), 1.0, "{kind} late shown");
    }
}

#[test]
fn a_positioner_without_transitions_places_at_once() {
    let app = load(
        "Main.ljos",
        r#"
import Ljos.Ui
import Ljos.Layout
Row {
  spacing: 4
  Rectangle { objectName: "a"; width: 20; height: 20 }
  Rectangle { objectName: "b"; width: 20; height: 20 }
}
"#,
    );
    near(app.at("b"), [24.0, 0.0], "b");
    app.set("a", "width", Value::Real(0.0));
    near(app.at("b"), [0.0, 0.0], "b at once");
}

#[test]
fn a_flows_children_know_their_index_and_whether_they_come_first_or_last() {
    let app = load(
        "Main.qml",
        r#"
import QtQuick
Flow {
  width: 50; spacing: 4
  Item { objectName: "a"; width: 20; height: 20; property int index: Positioner.index; property bool first: Positioner.isFirstItem; property bool last: Positioner.isLastItem }
  Item { objectName: "none"; width: 0; height: 20; property int index: Positioner.index; property bool first: Positioner.isFirstItem; property bool last: Positioner.isLastItem }
  Item { objectName: "b"; width: 20; height: 20; property int index: Positioner.index; property bool first: Positioner.isFirstItem; property bool last: Positioner.isLastItem }
  Item { objectName: "c"; width: 20; height: 20; property int index: Positioner.index; property bool first: Positioner.isFirstItem; property bool last: Positioner.isLastItem }
}
"#,
    );
    let told = |name: &str| {
        let o = app.find(name);
        let e = &app.engine;
        (
            e.read_by_name(o, "index").to_number(),
            e.read_by_name(o, "first").to_boolean(),
            e.read_by_name(o, "last").to_boolean(),
        )
    };
    assert_eq!(told("a"), (0.0, true, false));
    assert_eq!(told("none"), (-1.0, false, false), "one not placed");
    assert_eq!(told("b"), (1.0, false, false));
    assert_eq!(told("c"), (2.0, false, true));
    // One that joins takes its place in the count.
    app.set("none", "width", Value::Real(20.0));
    assert_eq!(told("none"), (1.0, false, false));
    assert_eq!(told("c"), (3.0, false, true));
}

#[test]
fn a_fade_in_finishes_though_its_flow_places_it_again_where_it_is() {
    let app = load(
        "Main.qml",
        r#"
import QtQuick
Flow {
  width: 100; spacing: 4
  add: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 200 } }
  Item { objectName: "a"; width: 20; height: 20 }
  Item { objectName: "late"; width: 0; height: 20 }
}
"#,
    );
    app.run_to(50);
    app.set("late", "width", Value::Real(20.0));
    app.run_to(100);
    // A pass for the Flow's own width, which leaves late where it is.
    app.engine
        .write_by_name(app.root, "width", Value::Real(110.0))
        .expect("width");
    app.run_to(400);
    assert_eq!(app.number("late", "opacity"), 1.0, "late faded in");
}

/// What a file may not assign, a transition that names it leaves and
/// warns of, once a run, and moves the rest; without a `to` to take it to,
/// it says nothing.
#[test]
fn a_transition_that_names_a_read_only_property_moves_the_rest() {
    for (to, warnings) in [("to: 1; ", 1), ("", 0)] {
        for (kind, when) in [
            ("Row", "add"),
            ("Row", "populate"),
            ("Column", "add"),
            ("Flow", "populate"),
        ] {
            let app = load(
                "Main.qml",
                &format!(
                    r#"
import QtQuick
{kind} {{
  {when}: Transition {{
    NumberAnimation {{ properties: "shut,opacity"; from: 0; {to}duration: 200 }}
  }}
  Item {{
    objectName: "a"; width: 20; height: 20; visible: {}
    readonly property real shut: 5
  }}
}}
"#,
                    when == "populate"
                ),
            );
            if when == "add" {
                app.run_to(0);
                app.set("a", "visible", Value::Bool(true));
            }
            app.run_to(100);
            let half = app.number("a", "opacity");
            assert!(half > 0.4 && half < 0.6, "{kind} {when}: opacity {half}");
            assert_eq!(app.number("a", "shut"), 5.0, "{kind} {when}, midway");
            app.run_to(400);
            assert_eq!(app.number("a", "opacity"), 1.0, "{kind} {when}");
            assert_eq!(app.number("a", "shut"), 5.0, "{kind} {when}");
            let log = app.engine.take_log();
            let said = log
                .iter()
                .filter(|l| {
                    l.message
                        .contains("Cannot animate read-only property \"shut\"")
                })
                .count();
            assert_eq!(said, warnings, "{kind} {when} {to}: {log:?}");
        }
    }
}

#[test]
fn a_flow_given_a_move_later_moves_what_it_placed_before() {
    let app = load(
        "Main.qml",
        r#"
import QtQuick
Flow {
  width: 100; spacing: 4
  property Transition later: Transition { NumberAnimation { properties: "x,y"; duration: 200 } }
  Item { objectName: "a"; width: 20; height: 20 }
  Item { objectName: "b"; width: 20; height: 20 }
}
"#,
    );
    near(app.at("b"), [24.0, 0.0], "b placed at once");
    let later = app.engine.read_by_name(app.root, "later");
    app.engine
        .write_by_name(app.root, "move", later)
        .expect("move");
    app.set("a", "width", Value::Real(0.0));
    app.run_to(100);
    near(app.at("b"), [12.0, 0.0], "b moving, not populated");
}

#[test]
fn a_transition_with_no_loops_leaves_its_child_to_be_placed() {
    let app = load(
        "Main.ljos",
        r#"
import Ljos.Ui
import Ljos.Layout
Row {
  spacing: 4
  populate: Transition { NumberAnimation { properties: "x"; from: 0; duration: 200; loops: 0 } }
  Rectangle { objectName: "a"; width: 20; height: 20 }
  Rectangle { objectName: "b"; width: 20; height: 20 }
}
"#,
    );
    app.run_to(300);
    near(app.at("b"), [24.0, 0.0], "b placed");
}

#[test]
fn a_delayed_run_moves_the_child_it_was_started_for() {
    let app = load(
        "Main.qml",
        r#"
import QtQuick
Row {
  spacing: 4
  move: Transition {
    SequentialAnimation {
      PauseAnimation { duration: 50 }
      NumberAnimation { target: ViewTransition.item; property: "x"; duration: 100 }
    }
  }
  Item { objectName: "a"; width: 20; height: 20 }
  Item { objectName: "b"; width: 20; height: 20 }
  Item { objectName: "c"; width: 20; height: 20 }
}
"#,
    );
    app.run_to(10);
    // b and c move at once; by the end of the pause the attached item
    // names c, the last one started.
    app.set("a", "width", Value::Real(0.0));
    app.run_to(300);
    near(app.at("b"), [0.0, 0.0], "b moved");
    near(app.at("c"), [24.0, 0.0], "c moved");
}

/// `kind` moving `b` over 200 ms, beside a Column without transitions.
fn leaving(kind: &str, more: &str, other: &str) -> String {
    format!(
        r##"
import Ljos.Ui
import Ljos.Layout
Item {{
  {kind} {{
    spacing: 4{more}
    move: Transition {{ NumberAnimation {{ properties: "x,y"; duration: 200 }} }}
    Rectangle {{ objectName: "a"; width: 20; height: 20 }}
    Rectangle {{ objectName: "b"; width: 20; height: 20 }}
  }}
  {other}
}}
"##
    )
}

#[test]
fn a_child_that_leaves_mid_move_stays_where_its_new_parent_puts_it() {
    let column = r#"Column { objectName: "other"; y: 100; spacing: 4; Rectangle { width: 20; height: 30 } }"#;
    for (kind, more, _) in KINDS {
        let app = load("Main.ljos", &leaving(kind, more, column));
        app.run_to(50);
        app.set("a", "width", Value::Real(0.0));
        app.run_to(150);
        let other = app.find("other");
        app.set("b", "parent", Value::Object(other));
        near(app.at("b"), [0.0, 34.0], &format!("{kind} b in the column"));
        app.run_to(500);
        near(app.at("b"), [0.0, 34.0], &format!("{kind} b stays there"));
    }
}

#[test]
fn a_run_its_new_parent_begins_goes_on_when_the_child_leaves() {
    let row = r#"Row {
    objectName: "other"; y: 100
    add: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 200 } }
  }"#;
    for (kind, more, _) in KINDS {
        let app = load("Main.ljos", &leaving(kind, more, row));
        app.run_to(50);
        app.set("a", "width", Value::Real(0.0));
        app.run_to(150);
        let other = app.find("other");
        app.set("b", "parent", Value::Object(other));
        app.run_to(250);
        let fading = app.number("b", "opacity");
        assert!(
            (fading - 0.5).abs() <= 0.1,
            "{kind} b fades in in its new row: {fading}"
        );
        app.run_to(500);
        assert_eq!(app.number("b", "opacity"), 1.0, "{kind} b shown");
        near(app.at("b"), [0.0, 0.0], &format!("{kind} b in the row"));
    }
}

#[test]
fn a_child_that_leaves_a_flow_keeps_what_it_was_told() {
    let app = load(
        "Main.qml",
        r#"
import QtQuick
Item {
  Flow {
    width: 50; spacing: 4
    Item { objectName: "a"; width: 20; height: 20 }
    Item { objectName: "b"; width: 20; height: 20; property int index: Positioner.index; property bool first: Positioner.isFirstItem; property bool last: Positioner.isLastItem }
    Item { objectName: "c"; width: 20; height: 20; property int index: Positioner.index; property bool first: Positioner.isFirstItem; property bool last: Positioner.isLastItem }
  }
  Item { objectName: "away" }
  Flow { objectName: "other"; width: 50; Item { width: 20; height: 20 } }
}
"#,
    );
    let told = |name: &str| {
        let o = app.find(name);
        let e = &app.engine;
        (
            e.read_by_name(o, "index").to_number(),
            e.read_by_name(o, "first").to_boolean(),
            e.read_by_name(o, "last").to_boolean(),
        )
    };
    assert_eq!(told("c"), (2.0, false, true));
    let away = app.find("away");
    app.set("c", "parent", Value::Object(away));
    // Qt 6.12: what a child was told stays when it leaves (measured).
    assert_eq!(told("c"), (2.0, false, true), "c keeps its last place");
    assert_eq!(told("b"), (1.0, false, true), "b comes last now");
    // One that goes to another Flow is told its place there.
    let other = app.find("other");
    app.set("b", "parent", Value::Object(other));
    assert_eq!(told("b"), (1.0, false, true), "b in the other Flow");
}
