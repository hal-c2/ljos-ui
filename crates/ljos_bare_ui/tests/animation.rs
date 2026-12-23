//! Animations on a virtual clock: the desktop's values at the desktop's
//! times, and no frames once nothing moves.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use ljos_bare_ui::animation::{
    self, BEZIER_SPLINE, Curve, NAMES, next_deadline, running_count, set_frame_interval,
    set_reduced_motion,
};
use ljos_compiler::{Project, compile_file};
use ljos_engine::{Engine, MapSource, ObjectId, Value};
use ljos_front::QtTypeOracle;
use ljos_runtime::{Time, VirtualClock};

struct App {
    engine: Engine,
    root: ObjectId,
    clock: Arc<VirtualClock>,
}

/// Starts at 1 s on the clock, so that a frame at "0" is never confused
/// with the time nothing ran yet.
const T0: u64 = 1000;

fn load(source: &str, reduced: bool) -> App {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    let clock = Arc::new(VirtualClock::new());
    clock.set(Time::from_millis(T0));
    engine.set_clock(Rc::new(clock.clone()));
    set_reduced_motion(&engine, reduced);
    let mut project = Project::new(QtTypeOracle);
    project.add_ljos("Main", source);
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = MapSource::new();
    files.insert("Main", c.file);
    engine.set_component_source(files);
    let root = engine
        .create_from_url("Main", None, Vec::new())
        .expect("Main.ljos creates");
    App {
        engine,
        root,
        clock,
    }
}

impl App {
    /// One frame at `ms` after [`T0`]; what the host does when it wakes.
    fn frame(&self, ms: u64) -> Option<Time> {
        let now = Time::from_millis(T0 + ms);
        self.clock.set(now);
        animation::step(&self.engine, now)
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

    fn number(&self, obj: ObjectId, prop: &str) -> f64 {
        self.engine.read_by_name(obj, prop).to_number()
    }

    /// A string of the root's.
    fn text(&self, prop: &str) -> String {
        self.engine
            .read_by_name(self.root, prop)
            .to_js_string()
            .to_string()
    }

    fn write(&self, obj: ObjectId, prop: &str, v: bool) {
        self.engine
            .write_by_name(obj, prop, Value::Bool(v))
            .expect(prop);
    }

    fn running(&self, name: &str) -> bool {
        self.engine
            .read_by_name(self.find(name), "running")
            .to_boolean()
    }
}

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() <= 1e-6, "{what}: {got}, want {want}");
}

// The curves, against what Qt 6.11 gives (the desktop's fixtures).

fn numbers(s: &str) -> Vec<f64> {
    s.split_whitespace().map_while(|w| w.parse().ok()).collect()
}

/// `"amplitude":2,"period":0.5` in a fixture label.
fn parameter(label: &str, name: &str) -> Option<f64> {
    let rest = &label[label.find(&format!("\"{name}\":"))? + name.len() + 3..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn check(curve: &Curve, label: &str, times: &[f64], values: &[f64]) {
    assert_eq!(times.len(), values.len(), "{label}");
    let tolerance = if curve.ty == BEZIER_SPLINE {
        5e-4
    } else {
        2e-6
    };
    for (t, want) in times.iter().zip(values) {
        let got = curve.value(*t);
        assert!(
            (got - want).abs() <= tolerance,
            "{label} at {t}: {got}, Qt has {want}"
        );
    }
}

const EASING_QT: &str = include_str!("../../ljos_quick/src/animation/fixtures/easing_qt.txt");
const EASING_DENSE_QT: &str =
    include_str!("../../ljos_quick/src/animation/fixtures/easing_dense_qt.txt");
const TIMES: [f64; 9] = [0.0, 0.1, 0.25, 0.4, 0.5, 0.6, 0.75, 0.9, 1.0];

fn curve_named(name: &str) -> i32 {
    NAMES
        .iter()
        .position(|n| *n == name)
        .expect("a known curve") as i32
}

#[test]
fn every_curve_matches_qt() {
    let mut seen = 0;
    for line in EASING_QT.lines() {
        let (label, values) = line.split_once(": ").expect("label: values");
        let mut curve = Curve::default();
        if let Some(name) = label.strip_prefix("Bezier ") {
            curve.ty = BEZIER_SPLINE;
            curve.bezier = if name == "ease" {
                vec![0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
            } else {
                vec![0.3, 0.0, 0.2, 0.6, 0.5, 0.5, 0.7, 0.4, 0.9, 1.3, 1.0, 1.0]
            };
        } else {
            let name = label.split(['=', '{']).next().expect("a name");
            curve.ty = curve_named(name);
            if let Some(a) = parameter(label, "amplitude") {
                curve.amplitude = a;
            }
            if let Some(p) = parameter(label, "period") {
                curve.period = p;
            }
            if let Some(o) = parameter(label, "overshoot") {
                curve.overshoot = o;
            }
        }
        check(&curve, label, &TIMES, &numbers(values));
        seen += 1;
    }
    assert_eq!(seen, 60);
}

#[test]
fn the_curves_with_corners_match_qt_all_along() {
    let times: Vec<f64> = (0..=40).map(|j| f64::from(j) / 40.0).collect();
    let mut seen = 0;
    for line in EASING_DENSE_QT.lines() {
        let (name, values) = line.split_once(": ").expect("name: values");
        let curve = Curve {
            ty: curve_named(name),
            ..Curve::default()
        };
        check(&curve, name, &times, &numbers(values));
        seen += 1;
    }
    assert_eq!(seen, 16);
}

// Runs on the clock.

/// Qt's OutCubic at [`TIMES`].
fn out_cubic() -> Vec<f64> {
    let line = EASING_QT
        .lines()
        .find(|l| l.starts_with("OutCubic="))
        .expect("OutCubic in the fixture");
    numbers(line.split_once(": ").expect("label: values").1)
}

const SLIDE: &str = r#"
import Ljos.Ui

Rectangle {
    width: 200
    height: 100
    Rectangle {
        objectName: "box"
        width: 10
        height: 10
        NumberAnimation on x {
            objectName: "slide"
            from: 0
            to: 100
            duration: 1000
            easing.type: Easing.OutCubic
        }
    }
}
"#;

#[test]
fn an_out_cubic_number_animation_has_the_desktops_values_at_its_times() {
    let app = load(SLIDE, false);
    let boxed = app.find("box");
    assert!(app.running("slide"), "an animation `on` a property starts");
    close(app.number(boxed, "x"), 0.0, "x at the start");
    // It begins with the first frame after it started, as the desktop's.
    assert_eq!(next_deadline(&app.engine), Some(Time::ZERO));
    app.frame(0);
    let want = out_cubic();
    for (t, w) in TIMES.iter().zip(&want) {
        let ms = (t * 1000.0).round() as u64;
        app.frame(ms);
        close(app.number(boxed, "x"), 100.0 * w, &format!("x at {ms} ms"));
    }
    assert!(!app.running("slide"), "done at its duration");
    assert_eq!(next_deadline(&app.engine), None, "nothing runs, no frame");
    assert_eq!(app.frame(1100), None, "and nothing else wakes the program");
    close(app.number(boxed, "x"), 100.0, "x stays at the end");
}

#[test]
fn frames_come_at_the_interval_the_program_sets() {
    let app = load(SLIDE, false);
    assert_eq!(
        app.frame(0),
        Some(Time::from_millis(T0 + 33)),
        "about 30 frames a second by default"
    );
    set_frame_interval(&app.engine, Duration::from_millis(50));
    assert_eq!(app.frame(33), Some(Time::from_millis(T0 + 83)));
}

const DIAL: &str = r#"
import Ljos.Ui

Rectangle {
    width: 100
    height: 100
    Rectangle {
        objectName: "dial"
        width: 50
        height: 50
        rotation: 0
        Behavior on rotation {
            NumberAnimation {
                objectName: "turn"
                duration: 200
                easing.type: Easing.OutCubic
            }
        }
    }
}
"#;

#[test]
fn a_behavior_on_rotation_follows_a_write() {
    let app = load(DIAL, false);
    let dial = app.find("dial");
    assert_eq!(next_deadline(&app.engine), None, "nothing to animate into");
    assert_eq!(running_count(&app.engine), 0);

    app.engine
        .write_by_name(dial, "rotation", Value::Real(90.0))
        .expect("rotation is written");
    close(app.number(dial, "rotation"), 0.0, "held back at first");
    assert!(app.running("turn"));
    assert!(next_deadline(&app.engine).is_some(), "a frame is asked for");

    app.frame(0);
    app.frame(100);
    // OutCubic at a half.
    close(app.number(dial, "rotation"), 90.0 * 0.875, "half way");

    // A new value while it runs: from where it is, over the whole
    // duration again, from the next frame on.
    app.engine
        .write_by_name(dial, "rotation", Value::Real(0.0))
        .expect("rotation is written");
    let from = 90.0 * 0.875;
    app.frame(150);
    close(app.number(dial, "rotation"), from, "the new run begins");
    app.frame(200);
    close(
        app.number(dial, "rotation"),
        from + (0.0 - from) * 0.578125,
        "a quarter of the way back",
    );
    app.frame(350);
    close(
        app.number(dial, "rotation"),
        0.0,
        "back where it was written",
    );
    assert!(!app.running("turn"));
    assert_eq!(next_deadline(&app.engine), None, "done, no more frames");
}

const PULSE: &str = r#"
import Ljos.Ui

Rectangle {
    width: 100
    height: 100
    Rectangle {
        id: glow
        objectName: "glow"
        width: 50
        height: 50
    }
    SequentialAnimation {
        objectName: "pulse"
        running: true
        loops: Animation.Infinite
        NumberAnimation { target: glow; property: "opacity"; to: 0.2; duration: 400 }
        PauseAnimation { duration: 200 }
        NumberAnimation { target: glow; property: "opacity"; to: 1; duration: 400 }
    }
}
"#;

#[test]
fn a_sequence_without_end_runs_its_children_in_turn_until_stopped() {
    let app = load(PULSE, false);
    let glow = app.find("glow");
    app.frame(0);
    app.frame(200);
    close(app.number(glow, "opacity"), 0.6, "half way down");
    app.frame(500);
    close(app.number(glow, "opacity"), 0.2, "down, in the pause");
    app.frame(800);
    close(app.number(glow, "opacity"), 0.6, "half way up");
    app.frame(1200);
    close(app.number(glow, "opacity"), 0.6, "half way down again");
    assert!(next_deadline(&app.engine).is_some());

    app.engine
        .invoke_by_name(app.find("pulse"), "stop", &[])
        .expect("stop()");
    assert!(!app.running("pulse"));
    assert_eq!(next_deadline(&app.engine), None, "stopped, no more frames");
    assert_eq!(app.frame(1300), None);
    close(app.number(glow, "opacity"), 0.6, "left where it was");
}

const CALM: &str = r#"
import Ljos.Ui

Rectangle {
    width: 200
    height: 100
    Rectangle {
        objectName: "box"
        width: 10
        height: 10
        NumberAnimation on x { objectName: "slide"; to: 100; duration: 1000 }
        NumberAnimation on opacity { objectName: "fade"; from: 0; to: 1; duration: 1000 }
    }
}
"#;

#[test]
fn reduced_motion_takes_what_moves_to_its_end_and_cuts_fades_short() {
    let app = load(CALM, true);
    let boxed = app.find("box");
    close(
        app.number(boxed, "x"),
        100.0,
        "a move is at its end at once",
    );
    app.frame(0);
    app.frame(75);
    close(app.number(boxed, "opacity"), 0.5, "a fade still fades");
    app.frame(150);
    close(app.number(boxed, "opacity"), 1.0, "in 150 ms");
    assert!(!app.running("slide") && !app.running("fade"));
    assert_eq!(next_deadline(&app.engine), None);
}

const CHIP: &str = r##"
import Ljos.Ui

Rectangle {
    id: root
    width: 100
    height: 100
    property bool active: false
    property real value: 0
    property real shown: root.value
    Behavior on shown {
        NumberAnimation { duration: 400; easing.type: Easing.OutCubic }
    }
    Rectangle {
        objectName: "chip"
        width: 50
        height: 50
        fill: root.active ? "blue" : "red"
        Behavior on fill {
            ColorAnimation { objectName: "tint"; duration: 200 }
        }
    }
    Rectangle {
        objectName: "still"
        width: 10
        height: 10
        x: root.value
        Behavior on x {
            enabled: false
            NumberAnimation { duration: 400 }
        }
    }
    Rectangle { objectName: "half"; fill: "#7f007f" }
    Rectangle { objectName: "blue"; fill: "blue" }
}
"##;

#[test]
fn a_behavior_follows_its_binding() {
    let app = load(CHIP, false);
    let root = app.root;
    assert_eq!(next_deadline(&app.engine), None, "created still");

    app.engine
        .write_by_name(root, "value", Value::Real(100.0))
        .expect("value is written");
    close(app.number(root, "shown"), 0.0, "held back");
    app.frame(0);
    app.frame(200);
    close(app.number(root, "shown"), 87.5, "OutCubic at a half");
    app.frame(400);
    close(app.number(root, "shown"), 100.0, "there");
    assert_eq!(next_deadline(&app.engine), None);
}

#[test]
fn a_color_behavior_blends_the_channels() {
    let app = load(CHIP, false);
    let chip = app.find("chip");
    let fill = |name: &str| app.engine.read_by_name(app.find(name), "fill");
    app.engine
        .write_by_name(app.root, "active", Value::Bool(true))
        .expect("active is written");
    assert!(app.running("tint"));
    app.frame(0);
    app.frame(100);
    assert_eq!(
        app.engine.read_by_name(chip, "fill"),
        fill("half"),
        "half way"
    );
    app.frame(200);
    assert_eq!(app.engine.read_by_name(chip, "fill"), fill("blue"), "there");
    assert_eq!(next_deadline(&app.engine), None);
}

#[test]
fn a_behavior_that_is_not_enabled_lets_the_value_through() {
    let app = load(CHIP, false);
    let still = app.find("still");
    app.engine
        .write_by_name(app.root, "value", Value::Real(40.0))
        .expect("value is written");
    close(app.number(still, "x"), 40.0, "at once");
}

const SPIN: &str = r#"
import Ljos.Ui

Rectangle {
    id: root
    width: 100
    height: 100
    property bool held: false
    property real spin: 0
    NumberAnimation on spin {
        objectName: "turntable"
        from: 0
        to: 360
        duration: 3600
        loops: Animation.Infinite
        paused: root.held
    }
}
"#;

#[test]
fn a_paused_animation_takes_no_frames() {
    let app = load(SPIN, false);
    app.frame(0);
    app.frame(100);
    close(app.number(app.root, "spin"), 10.0, "turning");
    app.engine
        .write_by_name(app.root, "held", Value::Bool(true))
        .expect("held is written");
    assert_eq!(next_deadline(&app.engine), None, "paused: no frames");
    assert_eq!(app.frame(5000), None);
    close(app.number(app.root, "spin"), 10.0, "where it was paused");
    app.engine
        .write_by_name(app.root, "held", Value::Bool(false))
        .expect("held is written");
    assert!(next_deadline(&app.engine).is_some());
    app.frame(5000);
    app.frame(5100);
    close(app.number(app.root, "spin"), 20.0, "on from there");
}

const RELAY: &str = r#"
import Ljos.Ui

Rectangle {
    id: root
    width: 100
    height: 100
    property real a: 0
    property real b: 0
    property int stops: 0
    NumberAnimation on a {
        objectName: "first"
        to: 10
        duration: 100
        onStopped: root.stops += 1
        onFinished: second.start()
    }
    NumberAnimation {
        id: second
        objectName: "second"
        target: root
        property: "b"
        to: 20
        duration: 100
    }
}
"#;

/// A handler of the end of one run that starts another, as a relay does:
/// the frame lets go of its runs before it calls the handler, so the new
/// run is taken on and goes from the next frame.
#[test]
fn an_animation_started_when_another_finishes_runs() {
    let app = load(RELAY, false);
    app.frame(0);
    app.frame(100);
    close(app.number(app.root, "a"), 10.0, "the first at its end");
    assert!(!app.running("first"));
    assert_eq!(app.number(app.root, "stops"), 1.0);
    assert!(app.running("second"), "started by the first's end");
    app.frame(150);
    app.frame(250);
    close(app.number(app.root, "b"), 20.0, "the second at its end");
    assert!(!app.running("second"));
}

const NEVER: &str = r#"
import Ljos.Ui

Rectangle {
    id: root
    width: 100
    height: 100
    property real h: 0
    property string log: ""
    NumberAnimation {
        id: never
        objectName: "never"
        target: root
        property: "h"
        from: 50
        to: 100
        duration: 100
        loops: 0
        onStopped: root.log += "stopped "
        onFinished: root.log += "finished "
    }
}
"#;

/// `loops: 0`, as on the desktop: the animation runs without end and
/// without effect, and a run that changes nothing takes no frames.
#[test]
fn an_animation_with_no_loops_changes_nothing_though_it_reports_running() {
    for to_end in [false, true] {
        let app = load(NEVER, false);
        let never = app.find("never");
        app.engine
            .write_by_name(never, "alwaysRunToEnd", Value::Bool(to_end))
            .expect("alwaysRunToEnd");
        app.engine
            .write_by_name(never, "running", Value::Bool(true))
            .expect("running");
        assert_eq!(app.frame(0), None, "{to_end}: no frames");
        app.frame(1000);
        assert!(app.running("never"), "{to_end}");
        close(app.number(app.root, "h"), 0.0, "neither from nor to");
        app.engine
            .write_by_name(never, "running", Value::Bool(false))
            .expect("running");
        assert!(!app.running("never"), "{to_end}");
        app.frame(1100);
        let log = app.engine.read_by_name(app.root, "log").to_js_string();
        let want = if to_end {
            "stopped finished "
        } else {
            "stopped "
        };
        assert_eq!(log.as_str(), want, "{to_end}");
        assert_eq!(next_deadline(&app.engine), None, "{to_end}");
    }
}

const BOUNCE: &str = r#"
import Ljos.Ui

Rectangle {
    id: root
    width: 100
    height: 100
    property real spot: 0
    Behavior on spot {
        id: follow
        onTargetValueChanged: {
            if (follow.targetValue === 50) {
                root.spot = 80
            }
        }
        NumberAnimation { objectName: "glide"; duration: 100 }
    }
}
"#;

/// A `targetValue` handler that writes the property hands the Behavior a
/// newer value: the run goes there, and the older value does not take
/// its place once the handler is done.
#[test]
fn a_value_written_while_the_target_changes_is_where_the_behavior_goes() {
    let app = load(BOUNCE, false);
    app.engine
        .write_by_name(app.root, "spot", Value::Real(50.0))
        .expect("spot is written");
    assert!(app.running("glide"));
    app.frame(0);
    app.frame(100);
    app.frame(200);
    close(app.number(app.root, "spot"), 80.0, "the newer value");
    assert!(!app.running("glide"));
}

const ELSEWHERE: &str = r#"
import Ljos.Ui

Rectangle {
    id: root
    width: 100
    height: 100
    property real spot: 0
    property real other: 0
    Behavior on spot {
        NumberAnimation {
            objectName: "aside"
            target: root
            property: "other"
            to: 100
            duration: 100
        }
    }
}
"#;

/// A Behavior whose animation moves another property, as on the desktop:
/// its own value goes in at once, and the animation still runs.
#[test]
fn a_behavior_animating_another_property_lets_its_own_through_and_runs() {
    let app = load(ELSEWHERE, false);
    app.engine
        .write_by_name(app.root, "spot", Value::Real(30.0))
        .expect("spot is written");
    close(app.number(app.root, "spot"), 30.0, "at once");
    assert!(app.running("aside"));
    app.frame(0);
    app.frame(100);
    close(app.number(app.root, "other"), 100.0, "the other moved");
    assert!(!app.running("aside"));
}

/// An animation with no loops, run to its end and started again before
/// the next frame, as `restart()` does: it simply runs again, and the
/// stop it was given is forgotten.
#[test]
fn an_animation_with_no_loops_started_again_after_a_stop_runs_on() {
    let app = load(NEVER, false);
    let never = app.find("never");
    let set = |running: bool| {
        app.engine
            .write_by_name(never, "running", Value::Bool(running))
            .expect("running");
    };
    app.engine
        .write_by_name(never, "alwaysRunToEnd", Value::Bool(true))
        .expect("alwaysRunToEnd");
    set(true);
    app.frame(0);
    set(false);
    set(true);
    app.frame(100);
    app.frame(1000);
    assert!(app.running("never"));
    let log = app.engine.read_by_name(app.root, "log").to_js_string();
    assert_eq!(log.as_str(), "", "neither stopped nor finished");

    set(false);
    app.frame(1100);
    let log = app.engine.read_by_name(app.root, "log").to_js_string();
    assert_eq!(log.as_str(), "stopped finished ");
}

const EMPTIED: &str = r#"
import Ljos.Ui

Rectangle {
    id: root
    width: 100
    height: 100
    property list<int> marks: [1, 2]
    property list<int> none: []
    property bool cleared: false
    property list<int> shown: cleared ? root.none : [3]
    Behavior on marks {
        PropertyAnimation { objectName: "swap"; duration: 100 }
    }
    Behavior on shown {
        PropertyAnimation { objectName: "fade"; duration: 100 }
    }
}
"#;

fn length(app: &App, prop: &str) -> Option<usize> {
    match app.engine.read_by_name(app.root, prop) {
        Value::List(l) => Some(l.len()),
        _ => None,
    }
}

/// Every empty list is a new value, though no two compare equal: a
/// Behavior still takes its property there, whether written or handed
/// over by a binding.
#[test]
fn a_behavior_takes_its_property_to_an_empty_list() {
    let app = load(EMPTIED, false);
    app.engine
        .write_by_name(app.root, "marks", Value::list(Vec::new()))
        .expect("marks is written");
    for ms in [0, 100, 200] {
        app.frame(ms);
    }
    assert_eq!(length(&app, "marks"), Some(0), "written");
    assert!(!app.running("swap"));

    app.engine
        .write_by_name(app.root, "cleared", Value::Bool(true))
        .expect("cleared is written");
    for ms in [300, 400, 500] {
        app.frame(ms);
    }
    assert_eq!(length(&app, "shown"), Some(0), "from the binding");
    assert!(!app.running("fade"));
}

const TWICE: &str = r#"
import Ljos.Ui

Rectangle {
    id: root
    width: 100
    height: 100
    property real z2: 0
    NumberAnimation {
        objectName: "twice"
        target: root
        property: "z2"
        from: 0
        to: 100
        duration: 200
        loops: 2
        alwaysRunToEnd: true
    }
}
"#;

/// Stopped and started again twice in the same pass, a run of two loops
/// still has two from that pass: the loops it was given, not the ones the
/// first start counted from there.
#[test]
fn an_animation_started_again_twice_in_one_pass_keeps_the_loops_it_was_given() {
    let app = load(TWICE, false);
    let twice = app.find("twice");
    let set = |running: bool| {
        app.engine
            .write_by_name(twice, "running", Value::Bool(running))
            .expect("running");
    };
    set(true);
    app.frame(0);
    app.frame(300);
    for _ in 0..2 {
        set(false);
        set(true);
    }
    app.frame(590);
    assert!(app.running("twice"), "in its last pass");
    app.frame(610);
    assert!(!app.running("twice"), "two passes from the one it was in");
}

const AGAIN: &str = r#"
import Ljos.Ui

Rectangle {
    id: root
    width: 100
    height: 100
    property real w: 0
    property bool again: false
    property string log: ""
    NumberAnimation {
        id: once
        objectName: "once"
        target: root
        property: "w"
        from: 0
        to: 100
        duration: 100
        alwaysRunToEnd: true
        onStopped: {
            root.log += "stopped "
            if (!root.again) {
                root.again = true
                once.running = true
            }
        }
    }
}
"#;

/// Started again after its end came but before the frame that would have
/// seen it: catching up ends the run, and a `stopped` handler that starts
/// it again owns the animation from there. The start that caught it up
/// adds no run of its own.
#[test]
fn a_start_that_catches_up_a_run_its_handler_restarts_adds_no_second_run() {
    let app = load(AGAIN, false);
    let once = app.find("once");
    let set = |running: bool| {
        app.engine
            .write_by_name(once, "running", Value::Bool(running))
            .expect("running");
    };
    set(true);
    app.frame(0);
    app.frame(50);
    set(false);
    app.clock.set(Time::from_millis(T0 + 150));
    set(true);
    assert_eq!(running_count(&app.engine), 1, "the handler's run alone");
    assert!(app.running("once"));
    let log = app.engine.read_by_name(app.root, "log").to_js_string();
    assert_eq!(log.as_str(), "stopped ");
}

/// An animation with no loops stopped to its end and started again
/// before the next frame forgets the stop, though the clock moved on in
/// between: its end is that frame, not a time.
#[test]
fn an_animation_with_no_loops_started_again_after_the_clock_moved_runs_on() {
    let app = load(NEVER, false);
    let never = app.find("never");
    let set = |running: bool| {
        app.engine
            .write_by_name(never, "running", Value::Bool(running))
            .expect("running");
    };
    app.engine
        .write_by_name(never, "alwaysRunToEnd", Value::Bool(true))
        .expect("alwaysRunToEnd");
    set(true);
    app.frame(0);
    set(false);
    app.clock.set(Time::from_millis(T0 + 50));
    set(true);
    app.frame(100);
    assert!(app.running("never"));
    let log = app.engine.read_by_name(app.root, "log").to_js_string();
    assert_eq!(log.as_str(), "", "neither stopped nor finished");
}

const AGAIN_FROM_INSIDE: &str = r#"
import Ljos.Ui

Rectangle {
    id: root
    width: 100
    height: 100
    property real a: 0
    property real b: 0
    property bool againOff: false
    property bool againMoved: false
    property bool completeMoved: false
    property bool replaceMoved: false
    property bool stopMoved: false
    property string log: ""
    onBChanged: {
        if (root.replaceMoved) {
            root.replaceMoved = false
            moved.complete()
            moved.restart()
        }
        if (root.stopMoved) {
            root.stopMoved = false
            moved.complete()
            moved.stop()
        }
        if (root.againMoved) {
            root.againMoved = false
            moved.running = true
        }
        if (root.completeMoved) {
            root.completeMoved = false
            moved.complete()
        }
    }
    NumberAnimation {
        id: off
        objectName: "off"
        target: root
        property: "a"
        from: 0
        to: 100
        duration: 200
        loops: 2
        alwaysRunToEnd: true
        onRunningChanged: {
            if (!off.running && root.againOff) {
                root.againOff = false
                off.running = true
            }
        }
    }
    NumberAnimation {
        id: moved
        objectName: "moved"
        target: root
        property: "b"
        from: 0
        to: 100
        duration: 200
        loops: 2
        alwaysRunToEnd: true
        onStarted: root.log += "started "
        onStopped: root.log += "stopped "
        onFinished: root.log += "finished "
    }
}
"#;

/// Started again from its own `running` handler, which the stop that cut
/// its loops calls: it has all its loops again, counted from the pass it
/// is in, as a start after the stop returns gives it.
#[test]
fn an_animation_started_again_from_its_running_handler_keeps_all_its_loops() {
    let app = load(AGAIN_FROM_INSIDE, false);
    let off = app.find("off");
    app.engine
        .write_by_name(off, "running", Value::Bool(true))
        .expect("running");
    app.frame(0);
    app.frame(100);
    app.engine
        .write_by_name(app.root, "againOff", Value::Bool(true))
        .expect("againOff");
    app.engine
        .write_by_name(off, "running", Value::Bool(false))
        .expect("running");
    assert!(app.running("off"), "the handler started it again");
    app.frame(300);
    assert!(app.running("off"), "two passes from the first");
    app.frame(410);
    assert!(!app.running("off"));
}

/// Started again from a handler of a value it writes while a pause brings
/// it to now: the step that wrote the value holds its timeline, and gives
/// it the loops again once it lets it go.
#[test]
fn an_animation_started_again_from_a_handler_of_its_value_keeps_all_its_loops() {
    let app = load(AGAIN_FROM_INSIDE, false);
    let moved = app.find("moved");
    let write = |obj: ObjectId, prop: &str, v: bool| {
        app.engine
            .write_by_name(obj, prop, Value::Bool(v))
            .expect(prop);
    };
    write(moved, "running", true);
    app.frame(0);
    app.frame(50);
    write(moved, "running", false);
    write(app.root, "againMoved", true);
    app.clock.set(Time::from_millis(T0 + 100));
    write(moved, "paused", true);
    assert!(
        !app.engine.read_by_name(app.root, "againMoved").to_boolean(),
        "the handler ran"
    );
    write(moved, "paused", false);
    // Resumed between frames, it goes on from the next one.
    app.frame(100);
    app.frame(250);
    assert!(app.running("moved"), "two passes from the first");
    app.frame(410);
    assert!(!app.running("moved"));
}

/// `complete()` from a handler of a value it writes while a pause brings
/// it to now: the step that wrote the value holds its timeline, and the
/// run completes once it lets it go, as one completed from anywhere else.
#[test]
fn an_animation_completed_from_a_handler_of_its_value_ends_there() {
    let app = load(AGAIN_FROM_INSIDE, false);
    let moved = app.find("moved");
    let write = |obj: ObjectId, prop: &str, v: bool| {
        app.engine
            .write_by_name(obj, prop, Value::Bool(v))
            .expect(prop);
    };
    write(moved, "running", true);
    app.frame(0);
    app.frame(50);
    write(app.root, "completeMoved", true);
    app.clock.set(Time::from_millis(T0 + 100));
    write(moved, "paused", true);
    assert!(
        !app.engine
            .read_by_name(app.root, "completeMoved")
            .to_boolean(),
        "the handler ran"
    );
    assert!(!app.running("moved"), "completed");
    assert_eq!(app.engine.read_by_name(app.root, "b").to_number(), 100.0);
    assert!(!app.engine.read_by_name(moved, "paused").to_boolean());
}

/// `moved` begun, and at 50 ms a handler of its value told to do `what`
/// the next time it hears one.
fn told(what: &str) -> (App, ObjectId) {
    let app = load(AGAIN_FROM_INSIDE, false);
    let moved = app.find("moved");
    app.write(moved, "running", true);
    app.frame(0);
    app.frame(50);
    app.write(app.root, what, true);
    (app, moved)
}

/// A handler that completes the run and starts it again leaves a new run,
/// whether the value came in a frame, a pause or a stop: what it asked of
/// the first is not done to the second.
#[test]
fn an_animation_completed_and_started_again_by_a_handler_of_its_value_runs_on() {
    let (app, _) = told("replaceMoved");
    app.frame(100);
    assert!(app.running("moved"), "the frame leaves the new run going");
    assert_eq!(app.text("log"), "started stopped finished started ");
    app.frame(400);
    assert!(app.running("moved"), "its two passes are from 100 ms");
    app.frame(510);
    assert!(!app.running("moved"));
    assert_eq!(
        app.text("log"),
        "started stopped finished started stopped finished "
    );

    let (app, moved) = told("replaceMoved");
    app.clock.set(Time::from_millis(T0 + 100));
    app.write(moved, "paused", true);
    assert!(app.running("moved"), "the pause leaves the new run going");
    assert!(
        app.engine.read_by_name(moved, "paused").to_boolean(),
        "and it is what pauses"
    );
    assert_eq!(app.number(app.root, "b"), 0.0, "at its start");
    app.write(moved, "paused", false);
    app.frame(100);
    app.frame(400);
    assert!(app.running("moved"));
    app.frame(510);
    assert!(!app.running("moved"));
    assert_eq!(app.number(app.root, "b"), 100.0);

    let (app, moved) = told("replaceMoved");
    app.clock.set(Time::from_millis(T0 + 100));
    app.write(moved, "running", false);
    assert!(!app.running("moved"), "the stop is the new run's");
    assert_eq!(app.text("log"), "started stopped finished started ");
    app.frame(100);
    app.frame(310);
    assert_eq!(
        app.text("log"),
        "started stopped finished started stopped finished ",
        "which goes to the end of its first pass"
    );
}

/// One completed and then stopped by a handler is over at its end value,
/// with one `stopped`.
#[test]
fn an_animation_completed_and_stopped_by_a_handler_of_its_value_ends_at_its_end() {
    for paused in [false, true] {
        let (app, moved) = told("stopMoved");
        if paused {
            app.clock.set(Time::from_millis(T0 + 100));
            app.write(moved, "paused", true);
        } else {
            app.frame(100);
        }
        assert!(!app.running("moved"));
        assert!(!app.engine.read_by_name(moved, "paused").to_boolean());
        assert_eq!(app.number(app.root, "b"), 100.0);
        assert_eq!(app.text("log"), "started stopped finished ");
    }
}

/// The value the cut run ends on starts it again: that end is none any
/// more, in a frame as in a pause.
#[test]
fn an_animation_started_again_by_a_handler_of_its_last_value_runs_on() {
    for paused in [false, true] {
        let app = load(AGAIN_FROM_INSIDE, false);
        let moved = app.find("moved");
        app.write(moved, "running", true);
        app.frame(0);
        app.frame(50);
        app.write(moved, "running", false);
        app.write(app.root, "againMoved", true);
        if paused {
            app.clock.set(Time::from_millis(T0 + 200));
            app.write(moved, "paused", true);
            app.write(moved, "paused", false);
        }
        app.frame(200);
        assert!(
            !app.engine.read_by_name(app.root, "againMoved").to_boolean(),
            "the handler ran"
        );
        assert!(app.running("moved"));
        assert_eq!(app.text("log"), "started ", "neither stopped nor finished");
        app.frame(350);
        assert!(app.running("moved"));
        app.frame(900);
        assert!(!app.running("moved"));
        assert_eq!(app.text("log"), "started stopped finished ");
    }
}

const READ_ONLY_TARGETS: &str = r#"
import Ljos.Ui

Rectangle {
    id: root
    width: 100
    height: 100
    Item {
        id: inner
        objectName: "inner"
        property int size: 10
    }
    Item {
        id: holder
        readonly property alias size: inner.size
    }
    NumberAnimation {
        objectName: "aliased"
        target: holder
        property: "size"
        from: 0
        to: 500
        duration: 50
    }
    NumberAnimation {
        objectName: "nowhere"
        target: holder
        property: "size"
        from: 0
        duration: 50
    }
}
"#;

/// What a file may not assign, an animation that names it does not move
/// either, as on the desktop: it warns and runs on.
#[test]
fn an_animation_that_names_a_read_only_property_leaves_it_and_warns() {
    let app = load(READ_ONLY_TARGETS, false);
    let aliased = app.find("aliased");
    app.engine.take_log();
    app.engine
        .write_by_name(aliased, "running", Value::Bool(true))
        .expect("running");
    app.frame(0);
    app.frame(25);
    assert!(app.running("aliased"), "it runs all the same");
    app.frame(100);
    let inner = app.find("inner");
    close(app.number(inner, "size"), 10.0, "size");
    let warned: Vec<String> = app
        .engine
        .take_log()
        .into_iter()
        .map(|l| l.message)
        .collect();
    assert!(
        warned
            .iter()
            .any(|w| w.contains("Cannot animate read-only property \"size\"")),
        "{warned:?}"
    );
}

/// Without a `to` it has nowhere to take the property, and Qt does not
/// warn of it.
#[test]
fn an_animation_without_an_end_says_nothing_of_a_read_only_property() {
    let app = load(READ_ONLY_TARGETS, false);
    let nowhere = app.find("nowhere");
    app.engine.take_log();
    app.write(nowhere, "running", true);
    app.frame(0);
    app.frame(100);
    close(app.number(app.find("inner"), "size"), 10.0, "size");
    let said = app.engine.take_log();
    assert!(said.is_empty(), "{said:?}");
}
