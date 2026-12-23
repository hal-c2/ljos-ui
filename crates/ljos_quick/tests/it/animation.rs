//! Animations: the driver asks for frames only while something that shows
//! is moving, and time comes from the frame clock alone.
//!
//! The rig below stands in for a host: it renders a frame when the scene
//! says it needs one, or when the time the last frame asked to be woken at
//! has come, and at no other moment. Counting those frames is counting the
//! work an idle or a busy scene costs.

use crate::common;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use common::*;
use ljos_engine::{Engine, ObjectId, Value};
use ljos_quick::{
    AnimationPace, QuickScene, animation_paces, frames_only_while, running_animation_count,
    set_animation_frame_period,
};
use ljos_runtime::{Clock as _, Time, VirtualClock};

/// More frames than any test here may take at one moment.
const MAX_FRAMES_AT_ONCE: usize = 16;

struct Rig {
    e: Engine,
    s: QuickScene,
    clock: Arc<VirtualClock>,
    root: ObjectId,
    /// What the last frame asked for.
    wake: Option<Time>,
}

fn ms(n: u64) -> Time {
    Time::from_millis(n)
}

impl Rig {
    /// Loads `qml` and renders until the scene asks for nothing: what the
    /// first paint costs is not what is counted.
    fn new(qml: &str) -> Rig {
        let e = engine();
        let clock = Arc::new(VirtualClock::new());
        e.set_clock(Rc::new(clock.clone()));
        // A round period, so the frame times below can be written out.
        set_animation_frame_period(&e, Duration::from_millis(10));
        let root = load(&e, qml);
        let s = scene(&e, root, 200.0, 200.0);
        let mut rig = Rig {
            e,
            s,
            clock,
            root,
            wake: None,
        };
        rig.frames_now();
        rig
    }

    fn obj(&self, name: &str) -> ObjectId {
        find(&self.e, self.root, name)
    }

    fn call(&self, name: &str, method: &str) {
        self.e
            .invoke_by_name(self.obj(name), method, &[])
            .unwrap_or_else(|err| panic!("{name}.{method}(): {err}"));
    }

    fn set(&self, name: &str, prop: &str, v: Value) {
        set(&self.e, self.obj(name), prop, v);
    }

    fn num(&self, name: &str, prop: &str) -> f64 {
        num(&self.e, self.obj(name), prop)
    }

    fn flag(&self, name: &str, prop: &str) -> bool {
        get(&self.e, self.obj(name), prop).to_boolean()
    }

    fn text(&self, name: &str, prop: &str) -> String {
        get(&self.e, self.obj(name), prop)
            .to_js_string()
            .to_string()
    }

    fn flag_of(&self, o: ObjectId, prop: &str) -> bool {
        get(&self.e, o, prop).to_boolean()
    }

    /// The item a Repeater named "repeater" made for row `i`.
    fn item_at(&self, i: i32) -> ObjectId {
        self.e
            .invoke_by_name(self.obj("repeater"), "itemAt", &[Value::Int(i)])
            .ok()
            .and_then(|v| v.as_object())
            .unwrap_or_else(|| panic!("no item {i}"))
    }

    fn frame(&mut self) {
        let out = self.s.frame(&self.e, self.clock.now());
        self.wake = out.next_wake;
    }

    /// The frames the scene wants at this moment. Returns how many.
    fn frames_now(&mut self) -> usize {
        let now = self.clock.now();
        let mut frames = 0;
        while self.s.needs_frame() || self.wake.is_some_and(|t| t <= now) {
            assert!(frames < MAX_FRAMES_AT_ONCE, "the scene never settles");
            self.frame();
            frames += 1;
        }
        frames
    }

    /// Lets time pass until `end`, rendering only when the scene asks.
    /// Returns the number of frames that took.
    fn run_until(&mut self, end: Time) -> usize {
        let mut frames = self.frames_now();
        while let Some(t) = self.wake.filter(|t| *t <= end) {
            if t > self.clock.now() {
                self.clock.set(t);
            }
            self.e.advance_timers(self.clock.now());
            frames += self.frames_now();
        }
        self.clock.set(end);
        self.e.advance_timers(end);
        frames + self.frames_now()
    }

    fn idle(&self) -> bool {
        !self.s.needs_frame() && self.wake.is_none()
    }
}

const ONE: &str = r#"import QtQuick
Item {
  id: root; objectName: "root"
  property string log
  Rectangle { id: box; objectName: "box"; width: 10; height: 10 }
  NumberAnimation {
    objectName: "anim"; target: box; property: "x"; from: 0; to: 100; duration: 100
    onStarted: log += "started "
    onFinished: log += "finished "
  }
}
"#;

#[test]
fn frames_come_while_an_animation_runs_and_stop_when_it_ends() {
    let mut rig = Rig::new(ONE);
    assert!(rig.idle(), "nothing runs yet");
    assert_eq!(rig.run_until(ms(1000)), 0, "an idle scene renders nothing");

    rig.call("anim", "start");
    assert!(rig.s.needs_frame(), "starting asks for the first frame");
    // One frame at the start and one per 10 ms after it, the last of them
    // at the end.
    let frames = rig.run_until(ms(1100));
    assert_eq!(frames, 11);
    assert_eq!(rig.num("box", "x"), 100.0);
    assert_eq!(rig.text("root", "log"), "started finished ");
    assert!(!rig.flag("anim", "running"));
    assert_eq!(running_animation_count(&rig.e), 0);

    assert!(rig.idle(), "nothing is asked for once it ended");
    assert_eq!(rig.run_until(ms(60_000)), 0);
}

#[test]
fn every_frame_shows_the_value_of_its_own_time() {
    let mut rig = Rig::new(ONE);
    rig.call("anim", "start");
    rig.frames_now();
    for t in (10..=100).step_by(10) {
        rig.run_until(ms(t));
        assert_eq!(rig.num("box", "x"), t as f64, "at {t} ms");
    }
}

#[test]
fn a_paused_animation_asks_for_no_frames() {
    let mut rig = Rig::new(ONE);
    rig.call("anim", "start");
    rig.run_until(ms(40));
    assert_eq!(rig.num("box", "x"), 40.0);

    rig.call("anim", "pause");
    // The wake the last frame asked for still comes, and finds nothing to
    // do. After it, nothing.
    assert_eq!(rig.run_until(ms(1000)), 1);
    assert!(rig.idle(), "a paused animation asks for nothing");
    assert_eq!(rig.run_until(ms(10_000)), 0);
    assert_eq!(rig.num("box", "x"), 40.0);
    assert!(rig.flag("anim", "running"));
    assert_eq!(running_animation_count(&rig.e), 1);

    rig.call("anim", "resume");
    // The 60 ms that were left, a frame each 10 ms.
    let frames = rig.run_until(ms(10_030));
    assert_eq!(frames, 4);
    assert_eq!(rig.num("box", "x"), 70.0);
    rig.run_until(ms(11_000));
    assert_eq!(rig.num("box", "x"), 100.0);
    assert!(rig.idle());
}

/// A controller run on to an end moves frame by frame, and asks for nothing
/// once it is there or something else has set its progress.
#[test]
fn a_controller_run_on_to_an_end_asks_for_frames_until_it_is_there() {
    let mut rig = Rig::new(
        r#"import QtQuick
Item {
  Rectangle { id: box; objectName: "box"; width: 10; height: 10 }
  AnimationController {
    objectName: "controller"
    animation: NumberAnimation { target: box; property: "x"; from: 0; to: 100; duration: 100 }
  }
}
"#,
    );
    assert!(rig.idle(), "nothing runs yet");
    rig.call("controller", "completeToEnd");
    rig.run_until(ms(50));
    let midway = rig.num("box", "x");
    assert!(midway > 0.0 && midway < 100.0, "{midway}");
    rig.run_until(ms(200));
    assert_eq!(rig.num("box", "x"), 100.0);
    assert_eq!(rig.num("controller", "progress"), 1.0);
    assert!(rig.idle(), "nothing is asked for at the end");
    assert_eq!(rig.run_until(ms(10_000)), 0);

    rig.call("controller", "completeToBeginning");
    rig.run_until(ms(10_050));
    rig.set("controller", "progress", Value::from(0.25));
    rig.run_until(ms(10_200));
    assert_eq!(rig.num("box", "x"), 25.0);
    assert!(rig.idle(), "a progress that is set ends the run");
}

/// What repeats without end has no end to run on to, also where one of its
/// own scripts asks for it, which is heard only when the step is over.
#[test]
fn a_controller_asked_by_its_script_for_an_end_there_is_none_of_asks_for_no_frames() {
    let mut rig = Rig::new(
        r#"import QtQuick
Item {
  Rectangle { id: box; objectName: "box"; width: 10; height: 10 }
  AnimationController {
    id: controller; objectName: "controller"
    animation: SequentialAnimation {
      ScriptAction { script: controller.completeToEnd() }
      NumberAnimation { target: box; property: "x"; from: 0; to: 100; duration: 100; loops: Animation.Infinite }
    }
  }
}
"#,
    );
    rig.run_until(ms(50));
    assert_eq!(rig.num("box", "x"), 0.0);
    assert!(rig.idle(), "there is no end to go to");
    assert_eq!(rig.run_until(ms(10_000)), 0);
}

/// A script that moves the controller it runs under each time it runs would
/// never let the turn end.
#[test]
fn a_controller_its_own_script_keeps_moving_stops_and_says_so() {
    let mut rig = Rig::new(
        r#"import QtQuick
Item {
  AnimationController {
    id: controller; objectName: "controller"
    animation: SequentialAnimation {
      PauseAnimation { duration: 100 }
      ScriptAction { script: controller.progress = controller.progress < 0.5 ? 1 : 0 }
      PauseAnimation { duration: 100 }
    }
  }
}
"#,
    );
    rig.set("controller", "progress", Value::from(1.0));
    let said = rig.e.take_warnings();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("the animation's own scripts keep moving \"progress\""),
        "{said:?}"
    );
    rig.run_until(ms(100));
    assert!(rig.idle());
}

#[test]
fn a_stopped_animation_asks_for_no_frames() {
    let mut rig = Rig::new(ONE);
    rig.call("anim", "start");
    rig.run_until(ms(30));
    rig.call("anim", "stop");
    // The wake the last frame asked for, and no other.
    assert_eq!(rig.run_until(ms(1000)), 1);
    assert!(rig.idle());
    assert_eq!(rig.run_until(ms(10_000)), 0);
    assert_eq!(running_animation_count(&rig.e), 0);
    assert_eq!(rig.num("box", "x"), 30.0);
}

const FRAMES: &str = r#"import QtQuick
Item {
  objectName: "root"
  FrameAnimation { objectName: "frames" }
}
"#;

#[test]
fn a_frame_animation_asks_for_every_frame_only_while_it_runs() {
    let mut rig = Rig::new(FRAMES);
    assert!(rig.idle(), "a FrameAnimation not started asks for nothing");

    rig.call("frames", "start");
    // The first frame, then one each 10 ms.
    assert_eq!(rig.run_until(ms(100)), 11);
    assert_eq!(rig.num("frames", "currentFrame"), 11.0);
    assert!((rig.num("frames", "elapsedTime") - 0.1).abs() < 1e-9);
    assert!((rig.num("frames", "frameTime") - 0.01).abs() < 1e-9);

    rig.call("frames", "pause");
    assert_eq!(rig.run_until(ms(1000)), 1, "the frame asked for already");
    assert!(rig.idle(), "a paused FrameAnimation asks for nothing");
    assert_eq!(running_animation_count(&rig.e), 0);

    rig.call("frames", "resume");
    assert_eq!(rig.run_until(ms(1050)), 6);
    assert_eq!(
        rig.num("frames", "frameTime"),
        0.01,
        "the pause is no frame"
    );

    rig.call("frames", "stop");
    assert_eq!(rig.run_until(ms(2000)), 1);
    assert!(rig.idle(), "a stopped FrameAnimation asks for nothing");
    assert_eq!(rig.run_until(ms(60_000)), 0);
}

const FRAMES_AND_A_RUN: &str = r#"import QtQuick
Item {
  objectName: "root"
  Rectangle { id: box; objectName: "box"; width: 10; height: 10 }
  FrameAnimation { objectName: "frames"; running: true }
  NumberAnimation { objectName: "anim"; target: box; property: "x"; from: 0; to: 100; duration: 100 }
}
"#;

#[test]
fn a_frame_animation_wanted_by_nobody_rides_along_and_asks_for_nothing() {
    let mut rig = Rig::new(FRAMES_AND_A_RUN);
    let wanted = Rc::new(std::cell::Cell::new(false));
    let asked = Rc::clone(&wanted);
    frames_only_while(&rig.e, rig.obj("frames"), move |_| asked.get());
    rig.run_until(ms(100));
    assert!(rig.idle(), "a FrameAnimation nobody wants asks for nothing");
    let before = rig.num("frames", "currentFrame");

    rig.call("anim", "start");
    assert_eq!(rig.run_until(ms(300)), 11);
    assert_eq!(
        rig.num("frames", "currentFrame"),
        before + 11.0,
        "running, it is triggered by the frames others ask for"
    );
    assert!(rig.idle());

    // Last triggered at 200 ms, when the run ended.
    let elapsed = rig.num("frames", "elapsedTime");
    wanted.set(true);
    // What it wants is asked at each frame: something has to come.
    rig.set("box", "x", Value::Real(5.0));
    assert_eq!(
        rig.run_until(ms(400)),
        11,
        "wanted, it asks for every frame"
    );
    assert!(
        (rig.num("frames", "elapsedTime") - elapsed - 0.2).abs() < 1e-9,
        "its time went on while it asked for nothing"
    );
}

#[test]
fn a_frozen_frame_animation_goes_as_a_paused_one() {
    let mut rig = Rig::new(FRAMES);
    rig.call("frames", "start");
    rig.run_until(ms(50));
    let frames = rig.obj("frames");
    assert_eq!(
        animation_paces(&rig.e),
        vec![(frames, AnimationPace::Stepping)]
    );

    rig.e.set_frozen(rig.root, true).unwrap();
    rig.run_until(ms(100));
    assert!(rig.idle(), "frozen, it asks for no frame");
    assert_eq!(
        animation_paces(&rig.e),
        vec![(frames, AnimationPace::Paused)],
        "what wakes the application says so too"
    );

    rig.e.set_frozen(rig.root, false).unwrap();
    assert_eq!(
        animation_paces(&rig.e),
        vec![(frames, AnimationPace::Stepping)]
    );
}

#[test]
fn a_pause_inside_a_sequence_costs_one_wake() {
    let mut rig = Rig::new(
        r#"import QtQuick
Item {
  objectName: "root"
  Rectangle { id: box; objectName: "box"; width: 10; height: 10 }
  SequentialAnimation {
    objectName: "seq"
    PauseAnimation { duration: 5000 }
    NumberAnimation { target: box; property: "x"; from: 0; to: 100; duration: 100 }
  }
}
"#,
    );
    rig.call("seq", "start");
    // The frame it starts in, then nothing until the pause is over.
    assert_eq!(rig.run_until(ms(4999)), 1);
    assert_eq!(rig.wake, Some(ms(5000)));
    // The frame at 5 s, and ten more for the 100 ms.
    assert_eq!(rig.run_until(ms(6000)), 11);
    assert_eq!(rig.num("box", "x"), 100.0);
    assert!(rig.idle());
}

#[test]
fn a_behavior_asks_for_frames_only_on_the_way() {
    let mut rig = Rig::new(
        r#"import QtQuick
Item {
  objectName: "root"
  Rectangle {
    id: box; objectName: "box"; width: 10; height: 10
    Behavior on x { NumberAnimation { duration: 100 } }
  }
}
"#,
    );
    assert!(rig.idle());
    rig.set("box", "x", Value::Real(100.0));
    assert_eq!(rig.num("box", "x"), 0.0, "the value is held back");
    assert_eq!(rig.run_until(ms(50)), 6);
    assert_eq!(rig.num("box", "x"), 50.0);
    // A new value on the way: from where it is, over the whole duration.
    rig.set("box", "x", Value::Real(0.0));
    rig.run_until(ms(100));
    assert_eq!(rig.num("box", "x"), 25.0);
    rig.run_until(ms(1000));
    assert_eq!(rig.num("box", "x"), 0.0);
    assert!(rig.idle());
    assert_eq!(rig.run_until(ms(60_000)), 0);
}

/// A binding's new value starts the Behavior where the binding ran, not
/// at the next frame: by the time the read that ran the binding returns,
/// the animation runs and `targetValue` is the value.
#[test]
fn a_behavior_on_a_bound_property_starts_where_the_binding_runs() {
    let mut rig = Rig::new(
        r#"import QtQuick
Item {
  id: root; objectName: "root"
  property real goal: 30
  property alias gliding: move.running
  property alias smooth: glide.enabled
  property var aim: glide.targetValue
  Rectangle {
    objectName: "box"; y: root.goal
    Behavior on y { id: glide; NumberAnimation { id: move; duration: 100 } }
  }
}
"#,
    );
    assert!(rig.idle());
    rig.set("root", "goal", Value::Real(80.0));
    assert_eq!(rig.num("box", "y"), 30.0, "the value is held back");
    assert!(rig.flag("root", "gliding"), "no frame was needed");
    assert_eq!(rig.num("root", "aim"), 80.0);
    rig.run_until(ms(50));
    assert_eq!(rig.num("box", "y"), 55.0);

    // Let through, the value is there and the run is over at once.
    rig.set("root", "smooth", Value::Bool(false));
    rig.set("root", "goal", Value::Real(90.0));
    assert_eq!(rig.num("box", "y"), 90.0);
    assert!(!rig.flag("root", "gliding"));
    assert_eq!(rig.num("root", "aim"), 90.0);
    rig.frames_now();
    assert!(rig.idle());
    assert_eq!(rig.run_until(ms(60_000)), 0);
    assert_eq!(rig.num("box", "y"), 90.0);
}

const HIDDEN: &str = r#"import QtQuick
Item {
  id: root; objectName: "root"
  property string log
  Item {
    id: page; objectName: "page"; visible: false
    Rectangle { id: box; objectName: "box"; width: 10; height: 10 }
  }
  NumberAnimation {
    objectName: "anim"; target: box; property: "x"; from: 0; to: 100; duration: 200
    easing.type: Easing.InOutQuad
    onFinished: log += "finished "
  }
  NumberAnimation {
    objectName: "forever"; target: box; property: "y"; from: 0; to: 100; duration: 200
    loops: Animation.Infinite
  }
}
"#;

#[test]
fn an_animation_of_a_hidden_item_costs_its_first_and_last_frame() {
    let mut rig = Rig::new(HIDDEN);
    rig.call("anim", "start");
    // No frame in between: nobody would see the difference.
    assert_eq!(rig.run_until(ms(199)), 1);
    assert_eq!(rig.wake, Some(ms(200)));
    assert_eq!(rig.run_until(ms(1000)), 1);
    assert_eq!(rig.num("box", "x"), 100.0);
    assert_eq!(rig.text("root", "log"), "finished ");
    assert!(rig.idle());
}

#[test]
fn an_item_shown_on_the_way_is_where_an_uninterrupted_run_would_be() {
    // The same animation, seen all the way.
    let mut seen = Rig::new(HIDDEN);
    seen.set("page", "visible", Value::Bool(true));
    seen.call("anim", "start");
    assert_eq!(seen.run_until(ms(70)), 8);
    let expected = seen.num("box", "x");
    assert!(expected > 0.0 && expected < 100.0);

    let mut rig = Rig::new(HIDDEN);
    rig.call("anim", "start");
    assert_eq!(rig.run_until(ms(70)), 1);
    rig.set("page", "visible", Value::Bool(true));
    assert!(rig.s.needs_frame(), "showing the item brings a frame");
    rig.frames_now();
    assert_eq!(rig.num("box", "x"), expected);

    // From here on it is seen, and gets its frames.
    seen.run_until(ms(130));
    assert_eq!(rig.run_until(ms(130)), 6);
    assert_eq!(rig.num("box", "x"), seen.num("box", "x"));
    rig.run_until(ms(1000));
    assert_eq!(rig.num("box", "x"), 100.0);
    assert!(rig.idle());
}

#[test]
fn an_endless_animation_of_a_hidden_item_asks_for_nothing() {
    let mut rig = Rig::new(HIDDEN);
    rig.call("forever", "start");
    assert_eq!(rig.run_until(ms(60_050)), 1);
    assert!(rig.idle(), "no wake, however long it runs");
    assert!(rig.flag("forever", "running"));

    // 60 050 ms is a quarter into a 200 ms pass.
    rig.set("page", "visible", Value::Bool(true));
    rig.frames_now();
    assert_eq!(rig.num("box", "y"), 25.0);
    assert!(!rig.idle(), "shown, it asks for frames again");
    assert_eq!(rig.run_until(ms(60_100)), 5);
    assert_eq!(rig.num("box", "y"), 50.0);

    rig.set("page", "visible", Value::Bool(false));
    rig.frames_now();
    assert!(rig.idle(), "hidden again, it asks for nothing");
    assert_eq!(rig.run_until(ms(120_000)), 0);
}

/// Animations of properties of their own that nothing follows, as a
/// design tool writes for a phase it means to bind later: `spin` goes on
/// for ever, `once` for 100 ms.
const UNWATCHED: &str = r#"import QtQuick
Item {
  id: root; objectName: "root"
  property string log
  property real seen: -1
  property int heard: 0
  NumberAnimation {
    id: spin; objectName: "spin"; target: spin; property: "phase"
    property real phase: 0
    from: 0; to: 360; duration: 1000; loops: Animation.Infinite
  }
  NumberAnimation {
    id: once; objectName: "once"; target: once; property: "phase"
    property real phase: 0
    from: 0; to: 100; duration: 100
    onFinished: root.log += "finished "
  }
  function follow() { root.seen = Qt.binding(function() { return spin.phase }) }
  function listen() { spin.phaseChanged.connect(function() { root.heard++ }) }
}
"#;

/// `got` is `want`, but for how a step's arithmetic rounds.
#[track_caller]
fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-9, "{got} is not {want}");
}

#[test]
fn an_endless_animation_nobody_watches_asks_for_no_frames() {
    let mut rig = Rig::new(UNWATCHED);
    rig.call("spin", "start");
    assert!(rig.run_until(ms(10_000)) <= 1, "at most its first frame");
    assert!(rig.idle(), "no frame and no wake, however long it runs");
    assert!(rig.flag("spin", "running"));
}

#[test]
fn an_animation_nobody_watches_has_the_value_of_its_time_when_read() {
    let mut rig = Rig::new(UNWATCHED);
    rig.call("spin", "start");
    rig.run_until(ms(10_250));
    // A quarter into the eleventh pass.
    near(rig.num("spin", "phase"), 90.0);
    rig.run_until(ms(10_500));
    near(rig.num("spin", "phase"), 180.0);
    assert!(rig.idle(), "a read asks for nothing it does not need");
}

#[test]
fn a_binding_that_comes_to_an_unwatched_animation_catches_it_up_and_keeps_it_going() {
    let mut rig = Rig::new(UNWATCHED);
    rig.call("spin", "start");
    rig.run_until(ms(10_250));
    rig.call("root", "follow");
    // The binding reads it when it is first read itself.
    near(rig.num("root", "seen"), 90.0);
    assert!(!rig.idle(), "followed, it asks for frames again");
    assert!(rig.frames_now() >= 1);
    assert_eq!(rig.run_until(ms(10_300)), 5);
    near(rig.num("root", "seen"), 108.0);
}

#[test]
fn a_change_handler_keeps_an_animation_going_frame_by_frame() {
    let mut rig = Rig::new(UNWATCHED);
    rig.call("spin", "start");
    rig.run_until(ms(250));
    rig.call("root", "listen");
    rig.frames_now();
    let before = rig.num("root", "heard");
    assert_eq!(rig.run_until(ms(350)), 10);
    assert_eq!(
        rig.num("root", "heard") - before,
        10.0,
        "told of every frame's"
    );
    near(rig.num("spin", "phase"), 126.0);
}

#[test]
fn a_finite_animation_nobody_watches_finishes_on_time_with_one_wake() {
    let mut rig = Rig::new(UNWATCHED);
    rig.call("once", "start");
    assert!(
        rig.run_until(ms(99)) <= 1,
        "nothing between its start and end"
    );
    assert_eq!(rig.text("root", "log"), "");
    assert!(rig.flag("once", "running"));
    assert_eq!(rig.run_until(ms(100)), 1, "one wake, at its end");
    assert_eq!(rig.text("root", "log"), "finished ");
    assert!(!rig.flag("once", "running"));
    assert_eq!(rig.num("once", "phase"), 100.0);
    assert!(rig.idle());
}

/// What qml6 showed, tick for tick; the format is described where the
/// motion itself is tested (`animation/smooth.rs`).
const SMOOTHED_QT: &str = include_str!("../../src/animation/fixtures/smoothed_qt.txt");

/// qml6 prints five decimals.
const SMOOTHED_TOLERANCE: f64 = 2e-5;

/// The whole path from QML to the property: the Behavior hands the value
/// over, the animation plans the way, the driver shows it frame by frame,
/// and a second value on the way starts from the speed of the first.
#[test]
fn a_smoothed_behavior_shows_what_qt_shows_tick_for_tick() {
    let mut checked = 0;
    for line in SMOOTHED_QT.lines().filter(|l| !l.trim().is_empty()) {
        let mut words = line.split_whitespace();
        let mut head = || words.next().unwrap();
        let (velocity, duration, easing) = (head(), head(), head());
        let mode = match head() {
            "1" => "Immediate",
            "2" => "Sync",
            _ => "Eased",
        };
        let second: f64 = [head(), head()][1].parse().unwrap();
        let mut rig = Rig::new(&format!(
            r#"import QtQuick
Item {{
  objectName: "root"
  property real v: 0
  Behavior on v {{
    SmoothedAnimation {{
      velocity: {velocity}; duration: {duration}; maximumEasingTime: {easing}
      reversingMode: SmoothedAnimation.{mode}
    }}
  }}
}}
"#
        ));
        rig.set("root", "v", Value::Real(100.0));
        rig.frames_now();
        for word in words {
            if word == "|" {
                rig.set("root", "v", Value::Real(second));
                rig.frames_now();
                continue;
            }
            let (at, value) = word.split_once(':').unwrap();
            let at = ms(at.parse::<f64>().unwrap().round() as u64);
            let value: f64 = value.parse().unwrap();
            if at > rig.clock.now() {
                rig.clock.set(at);
                rig.frame();
            }
            let got = rig.num("root", "v");
            assert!(
                (got - value).abs() <= SMOOTHED_TOLERANCE,
                "{line:.40}: at {at:?} Qt shows {value}, this shows {got}"
            );
            checked += 1;
        }
        rig.run_until(ms(10_000));
        assert!(rig.idle(), "{line:.40}: there, it asks for nothing");
    }
    assert!(checked > 1000, "only {checked} values in the fixture");
}

const SMOOTHED: &str = r#"import QtQuick
Item {
  objectName: "root"
  Rectangle {
    objectName: "box"; width: 10; height: 10
    Behavior on x { SmoothedAnimation { velocity: 100 } }
  }
  Item {
    objectName: "page"; visible: false
    Rectangle {
      objectName: "unseen"; width: 10; height: 10
      Behavior on x { SmoothedAnimation { velocity: 100 } }
    }
  }
}
"#;

#[test]
fn a_smoothed_animation_asks_for_frames_only_on_the_way() {
    let mut rig = Rig::new(SMOOTHED);
    rig.set("box", "x", Value::Real(10.0));
    // A tenth of a second at one frame every 10 ms, and the frame it
    // starts in.
    assert_eq!(rig.run_until(ms(100)), 11);
    assert_eq!(rig.num("box", "x"), 10.0);
    assert!(rig.idle());
    assert_eq!(rig.run_until(ms(60_000)), 0);
}

#[test]
fn a_smoothed_animation_of_a_hidden_item_costs_its_first_and_last_frame() {
    let mut rig = Rig::new(SMOOTHED);
    rig.set("unseen", "x", Value::Real(10.0));
    assert_eq!(rig.run_until(ms(99)), 1);
    assert_eq!(rig.wake, Some(ms(100)));
    assert_eq!(rig.run_until(ms(1000)), 1);
    assert_eq!(rig.num("unseen", "x"), 10.0);
    assert!(rig.idle());
}

#[test]
fn a_smoothed_animation_shown_on_the_way_is_where_an_uninterrupted_run_would_be() {
    let mut seen = Rig::new(SMOOTHED);
    seen.set("box", "x", Value::Real(100.0));
    seen.run_until(ms(400));
    let mut rig = Rig::new(SMOOTHED);
    rig.set("unseen", "x", Value::Real(100.0));
    rig.run_until(ms(400));
    rig.set("page", "visible", Value::Bool(true));
    rig.frames_now();
    assert_eq!(rig.num("unseen", "x"), seen.num("box", "x"));
    // And it turns towards a new value from the speed it would have had.
    seen.set("box", "x", Value::Real(0.0));
    rig.set("unseen", "x", Value::Real(0.0));
    seen.run_until(ms(500));
    rig.run_until(ms(500));
    assert_eq!(rig.num("unseen", "x"), seen.num("box", "x"));
    assert!(seen.num("box", "x") > 32.0, "it was still going up");
}

/// What qml6 shows for a `SpringAnimation` in a `Behavior` (see the
/// fixture's own test in `animation/spring.rs` for how a line reads).
const SPRING_QT: &str = include_str!("../../src/animation/fixtures/spring_qt.txt");

/// qml6 prints five decimals.
const SPRING_TOLERANCE: f64 = 2e-5;

#[test]
fn a_spring_behavior_shows_what_qt_shows_tick_for_tick() {
    let mut checked = 0;
    for line in SPRING_QT.lines().filter(|l| !l.trim().is_empty()) {
        let mut words = line.split_whitespace();
        let mut head = || words.next().unwrap();
        let (spring, damping, mass) = (head(), head(), head());
        let (velocity, epsilon, modulus, start) = (head(), head(), head(), head());
        let mut rig = Rig::new(&format!(
            r#"import QtQuick
Item {{
  objectName: "root"
  property real v: {start}
  property bool going: anim.running
  Behavior on v {{
    SpringAnimation {{
      id: anim
      spring: {spring}; damping: {damping}; mass: {mass}
      velocity: {velocity}; epsilon: {epsilon}; modulus: {modulus}
    }}
  }}
}}
"#
        ));
        let mut ends = true;
        // Each tick after the last new value, and whether it was running.
        let mut seen: Vec<(Time, bool)> = Vec::new();
        while let Some(word) = words.next() {
            if word == "|" {
                let to: f64 = words.next().unwrap().parse().unwrap();
                rig.set("root", "v", Value::Real(to));
                rig.frames_now();
                seen.clear();
                continue;
            }
            if let Some(end) = word.strip_prefix("end:") {
                match end.parse::<u64>() {
                    // Qt says it is over at this tick and not before.
                    Ok(end) => {
                        for (at, going) in &seen {
                            assert_eq!(*going, *at < ms(end), "{line:.40}: going at {at:?}");
                        }
                        rig.run_until(ms(end));
                        assert!(!rig.flag("root", "going"), "{line:.40}: going at {end} ms");
                    }
                    Err(_) => ends = false,
                }
                continue;
            }
            let (at, value) = word.split_once(':').unwrap();
            let at = ms(at.parse().unwrap());
            let value: f64 = value.parse().unwrap();
            if at > rig.clock.now() {
                rig.clock.set(at);
                rig.frame();
            }
            let got = rig.num("root", "v");
            assert!(
                (got - value).abs() <= SPRING_TOLERANCE,
                "{line:.40}: at {at:?} Qt shows {value}, this shows {got}"
            );
            if seen.last().is_none_or(|(last, _)| *last < at) {
                seen.push((at, rig.flag("root", "going")));
            }
            checked += 1;
        }
        if ends {
            rig.run_until(ms(60_000));
            assert!(rig.idle(), "{line:.40}: at rest, it asks for nothing");
        }
    }
    assert!(checked > 1000, "only {checked} values in the fixture");
}

const SPRUNG: &str = r#"import QtQuick
Item {
  objectName: "root"
  property int whole: 0
  Behavior on whole { SpringAnimation { spring: 2; damping: 0.2 } }
  Rectangle {
    objectName: "box"; width: 10; height: 10
    Behavior on x { SpringAnimation { spring: 2; damping: 0.2 } }
    Behavior on y { SpringAnimation { } }
  }
  Item {
    objectName: "page"; visible: false
    Rectangle {
      objectName: "unseen"; width: 10; height: 10
      Behavior on x { SpringAnimation { spring: 2 } }
    }
  }
}
"#;

#[test]
fn a_spring_asks_for_frames_until_it_rests_and_then_for_nothing() {
    let mut rig = Rig::new(SPRUNG);
    rig.set("box", "x", Value::Real(100.0));
    assert!(
        rig.run_until(ms(1000)) >= 100,
        "a frame each period on the way"
    );
    rig.run_until(ms(3000));
    assert_eq!(rig.num("box", "x"), 100.0);
    assert_eq!(running_animation_count(&rig.e), 0);
    assert!(rig.idle());
    assert_eq!(rig.run_until(ms(60_000)), 0);
}

#[test]
fn a_spring_without_a_spring_and_a_velocity_costs_one_frame() {
    let mut rig = Rig::new(SPRUNG);
    rig.set("box", "y", Value::Real(100.0));
    rig.frames_now();
    assert_eq!(rig.num("box", "y"), 0.0);
    assert_eq!(running_animation_count(&rig.e), 0);
    assert!(rig.idle());
}

#[test]
fn a_spring_that_never_rests_asks_for_nothing_while_its_item_is_hidden() {
    let mut rig = Rig::new(SPRUNG);
    rig.set("unseen", "x", Value::Real(100.0));
    rig.frames_now();
    assert_eq!(running_animation_count(&rig.e), 1);
    assert_eq!(rig.run_until(ms(60_000)), 0, "nobody sees it swing");
}

#[test]
fn a_spring_on_a_whole_number_goes_on_from_the_place_it_was_at() {
    // The property can only show the place rounded; a new value on the
    // way must not make the spring set out from the rounded place.
    let mut rig = Rig::new(SPRUNG);
    let mut real = Rig::new(SPRUNG);
    rig.set("root", "whole", Value::Int(100));
    real.set("box", "x", Value::Real(100.0));
    rig.run_until(ms(200));
    real.run_until(ms(200));
    rig.set("root", "whole", Value::Int(20));
    real.set("box", "x", Value::Real(20.0));
    for at in [300, 450, 700] {
        rig.run_until(ms(at));
        real.run_until(ms(at));
        assert_eq!(rig.num("root", "whole"), real.num("box", "x").round());
    }
}

const ANIMATOR: &str = r#"import QtQuick
Item {
  id: root; objectName: "root"
  property int moves: 0
  Rectangle { id: box; objectName: "box"; width: 10; height: 10; onXChanged: root.moves++ }
  XAnimator { objectName: "anim"; target: box; from: 0; to: 100; duration: 100 }
}
"#;

#[test]
fn an_animator_moves_the_picture_and_writes_its_property_once() {
    let mut rig = Rig::new(ANIMATOR);
    let node = rig.s.node_of(rig.obj("box")).expect("the box is drawn");
    let drawn_x = |rig: &Rig| {
        rig.s
            .render_tree()
            .node(node)
            .unwrap()
            .local()
            .translation()
            .x
    };

    rig.call("anim", "start");
    rig.run_until(ms(50));
    assert!(
        (drawn_x(&rig) - 50.0).abs() < 11.0,
        "drawn at {}",
        drawn_x(&rig)
    );
    assert_eq!(rig.num("box", "x"), 0.0, "the property waits for the end");
    assert_eq!(rig.num("root", "moves"), 0.0);

    let frames = rig.run_until(ms(1000));
    assert!(frames <= 6, "{frames} frames for the last 50 ms");
    assert_eq!(rig.num("box", "x"), 100.0);
    assert_eq!(rig.num("root", "moves"), 1.0);
    assert_eq!(drawn_x(&rig), 100.0);
    assert_eq!(running_animation_count(&rig.e), 0);
    assert!(rig.idle(), "nothing is asked for once it ended");
    assert_eq!(rig.run_until(ms(60_000)), 0);
}

#[test]
fn an_animator_stopped_on_the_way_is_drawn_where_its_property_is() {
    let mut rig = Rig::new(ANIMATOR);
    let node = rig.s.node_of(rig.obj("box")).expect("the box is drawn");
    rig.call("anim", "start");
    rig.run_until(ms(40));
    rig.call("anim", "stop");
    rig.frames_now();
    let x = rig.num("box", "x");
    assert!(x > 20.0 && x < 60.0, "x is {x}");
    let drawn = rig
        .s
        .render_tree()
        .node(node)
        .unwrap()
        .local()
        .translation()
        .x;
    assert_eq!(drawn, x);
    assert!(rig.idle());
}

const MANY: &str = r#"import QtQuick
Item {
  Repeater {
    model: 40
    Rectangle {
      width: 10; height: 10
      NumberAnimation on y { from: 0; to: 100; duration: 1000; loops: Animation.Infinite }
    }
  }
  Rectangle {
    objectName: "box"; width: 10; height: 10
    Behavior on x { NumberAnimation { duration: 100 } }
  }
}
"#;

#[test]
fn restarts_and_ends_among_many_runs_leave_each_run_once() {
    // A run that is replaced or ends is dropped from the driver's list
    // later, not at once: what the list says must not show the difference.
    let mut rig = Rig::new(MANY);
    assert_eq!(running_animation_count(&rig.e), 40);
    for i in 1..=50 {
        rig.set("box", "x", Value::from(f64::from(i)));
        assert_eq!(running_animation_count(&rig.e), 41, "after write {i}");
    }
    let runs = ljos_quick::running_animations(&rig.e);
    let anims: std::collections::HashSet<_> = runs.iter().map(|(a, _)| *a).collect();
    assert_eq!(
        (runs.len(), anims.len()),
        (41, 41),
        "each run once: {runs:?}"
    );
    rig.run_until(ms(200));
    assert_eq!(rig.num("box", "x"), 50.0);
    assert_eq!(running_animation_count(&rig.e), 40);
}

const KEYED: &str = r#"import QtQuick
Item {
  id: root; objectName: "root"
  property var rows: [{ id: "a" }]
  Repeater {
    objectName: "repeater"
    model: root.rows; key: "id"
    enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 200 } }
    exit: Transition { NumberAnimation { property: "opacity"; to: 0; duration: 200 } }
    Item { objectName: modelData.id; width: 20; height: 20 }
  }
}
"#;

fn rows(ids: &[&str]) -> Value {
    Value::list(
        ids.iter()
            .map(|id| Value::map([("id", Value::from(*id))]))
            .collect(),
    )
}

#[test]
fn rows_that_leave_at_once_each_exit_and_go() {
    let mut rig = Rig::new(KEYED);
    rig.set("root", "rows", rows(&["a", "b", "c"]));
    rig.run_until(ms(400));
    rig.set("root", "rows", rows(&["c"]));
    rig.run_until(ms(800));
    assert_eq!(rig.num("repeater", "count"), 1.0);
    let children = list(&rig.e, rig.root, "children");
    assert_eq!(children.len(), 2, "the Repeater and c: {children:?}");
    assert!(rig.idle());
}

#[test]
fn rows_that_come_at_once_each_enter_to_the_end() {
    let mut rig = Rig::new(KEYED);
    rig.set("root", "rows", rows(&["a", "b", "c"]));
    rig.run_until(ms(400));
    for i in 1..3 {
        let item = rig.item_at(i);
        assert_eq!(num(&rig.e, item, "opacity"), 1.0, "item {i}");
    }
    assert!(rig.idle());
}

#[test]
fn exits_ended_on_the_way_still_let_their_items_go() {
    let mut rig = Rig::new(KEYED);
    rig.set("root", "rows", rows(&["a", "b", "c"]));
    rig.run_until(ms(400));
    rig.set("root", "rows", rows(&["c"]));
    rig.run_until(ms(450));
    assert_eq!(list(&rig.e, rig.root, "children").len(), 4);
    let exit = get(&rig.e, rig.obj("repeater"), "exit")
        .as_object()
        .expect("an exit");
    assert!(rig.flag_of(exit, "running"));
    ljos_quick::stop_transition(&rig.e, exit);
    rig.frames_now();
    assert_eq!(list(&rig.e, rig.root, "children").len(), 2);
    assert!(!rig.flag_of(exit, "running"));
}

fn passages(rig: &Rig) -> (ObjectId, ObjectId) {
    let of = |name| {
        get(&rig.e, rig.obj("repeater"), name)
            .as_object()
            .expect("a transition")
    };
    (of("enter"), of("exit"))
}

#[test]
fn a_row_that_leaves_on_its_way_in_ends_its_enter_and_goes() {
    let mut rig = Rig::new(KEYED);
    let (enter, exit) = passages(&rig);
    rig.set("root", "rows", rows(&["a", "b"]));
    rig.run_until(ms(50));
    assert!(rig.flag_of(enter, "running"));
    rig.set("root", "rows", rows(&["a"]));
    rig.run_until(ms(2000));
    assert!(!rig.flag_of(enter, "running"), "b's enter is over");
    assert!(!rig.flag_of(exit, "running"));
    assert_eq!(rig.num("repeater", "count"), 1.0);
    let children = list(&rig.e, rig.root, "children");
    assert_eq!(children.len(), 2, "the Repeater and a: {children:?}");
    assert!(rig.idle());
}

#[test]
fn stopping_the_enter_of_a_row_on_its_way_out_lets_it_go() {
    let mut rig = Rig::new(KEYED);
    let (enter, exit) = passages(&rig);
    rig.set("root", "rows", rows(&["a", "b"]));
    rig.run_until(ms(50));
    rig.set("root", "rows", rows(&["a"]));
    rig.run_until(ms(100));
    assert!(rig.flag_of(exit, "running"));
    ljos_quick::stop_transition(&rig.e, enter);
    rig.run_until(ms(2000));
    let children = list(&rig.e, rig.root, "children");
    assert_eq!(children.len(), 2, "b's exit ran to its end: {children:?}");
    assert!(!rig.flag_of(exit, "running"));
    assert!(rig.idle());
}

#[test]
fn with_reduced_motion_rows_that_leave_at_once_each_fade_and_go() {
    let mut rig = Rig::new(
        r#"import QtQuick
Item {
  id: root; objectName: "root"
  property var rows: [{ id: "a" }, { id: "b" }, { id: "c" }]
  Repeater {
    objectName: "repeater"
    model: root.rows; key: "id"
    exit: Transition { NumberAnimation { property: "x"; to: 100; duration: 200 } }
    Item { objectName: modelData.id; width: 20; height: 20 }
  }
}
"#,
    );
    ljos_quick::update_system_prefs(&rig.e, |p| p.reduced_motion = true);
    let items: Vec<ObjectId> = (0..2).map(|i| rig.item_at(i)).collect();
    rig.set("root", "rows", rows(&["c"]));
    rig.run_until(ms(rig.clock.now().as_micros() / 1000 + 50));
    for &item in &items {
        let o = num(&rig.e, item, "opacity");
        assert!(o < 1.0 && o > 0.0, "{o} is not on the way out");
        assert_eq!(num(&rig.e, item, "x"), 0.0, "it fades where it is");
    }
    rig.run_until(ms(rig.clock.now().as_micros() / 1000 + 1000));
    assert_eq!(list(&rig.e, rig.root, "children").len(), 2);
    assert!(rig.idle());
}

#[test]
fn a_repeater_without_a_key_lets_rows_in_and_out_without_passages() {
    let mut rig = Rig::new(
        r#"import QtQuick
Item {
  id: root; objectName: "root"
  ListModel { id: lm; objectName: "lm"; ListElement { name: "a" } ListElement { name: "b" } }
  Repeater {
    objectName: "repeater"
    model: lm
    enter: Transition { objectName: "enter"; NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 200 } }
    exit: Transition { objectName: "exit"; NumberAnimation { property: "opacity"; to: 0; duration: 200 } }
    Item { width: 20; height: 20 }
  }
}
"#,
    );
    rig.e
        .invoke_by_name(
            rig.obj("lm"),
            "append",
            &[Value::map([("name", Value::from("c"))])],
        )
        .expect("append");
    rig.frames_now();
    assert!(!rig.flag("enter", "running"));
    assert_eq!(num(&rig.e, rig.item_at(2), "opacity"), 1.0);
    rig.e
        .invoke_by_name(rig.obj("lm"), "remove", &[Value::Int(0)])
        .expect("remove");
    rig.frames_now();
    assert!(!rig.flag("exit", "running"));
    assert_eq!(list(&rig.e, rig.root, "children").len(), 3);
}

const TWICE_TO_END: &str = r#"import QtQuick
Item {
  id: root; objectName: "root"
  Rectangle { id: box; objectName: "box"; width: 10; height: 10 }
  NumberAnimation {
    objectName: "twice"; target: box; property: "x"; from: 0; to: 100
    duration: 200; loops: 2; alwaysRunToEnd: true
  }
}
"#;

/// Stopped and started again twice in the same pass, a run of two loops
/// still has two from that pass: the loops it was given, not the ones the
/// first start counted from there.
#[test]
fn an_animation_started_again_twice_in_one_pass_keeps_the_loops_it_was_given() {
    let mut rig = Rig::new(TWICE_TO_END);
    rig.call("twice", "start");
    rig.run_until(ms(300));
    for _ in 0..2 {
        rig.call("twice", "stop");
        rig.call("twice", "start");
    }
    rig.run_until(ms(590));
    assert!(rig.flag("twice", "running"), "in its last pass");
    rig.run_until(ms(610));
    assert!(
        !rig.flag("twice", "running"),
        "two passes from the one it was in"
    );
}

const AGAIN_TO_END: &str = r#"import QtQuick
Item {
  id: root; objectName: "root"
  property bool again
  property string log
  Rectangle { id: box; objectName: "box"; width: 10; height: 10 }
  NumberAnimation {
    id: once; objectName: "once"; target: box; property: "x"; from: 0; to: 100
    duration: 100; alwaysRunToEnd: true
    onStopped: {
      log += "stopped "
      if (!again) { again = true; once.start() }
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
    let mut rig = Rig::new(AGAIN_TO_END);
    rig.call("once", "start");
    rig.run_until(ms(50));
    rig.call("once", "stop");
    rig.clock.set(ms(150));
    rig.call("once", "start");
    assert_eq!(
        running_animation_count(&rig.e),
        1,
        "the handler's run alone"
    );
    assert!(rig.flag("once", "running"));
    assert_eq!(rig.text("root", "log"), "stopped ");
}

const NEVER_TO_END: &str = r#"import QtQuick
Item {
  id: root; objectName: "root"
  property string log
  Rectangle { id: box; objectName: "box"; width: 10; height: 10 }
  NumberAnimation {
    objectName: "never"; target: box; property: "x"; from: 50; to: 100
    duration: 100; loops: 0; alwaysRunToEnd: true
    onStopped: log += "stopped "
    onFinished: log += "finished "
  }
}
"#;

/// An animation with no loops stopped to its end and started again
/// before the next frame forgets the stop, though the clock moved on in
/// between: its end is that frame, not a time.
#[test]
fn an_animation_with_no_loops_started_again_after_the_clock_moved_runs_on() {
    let mut rig = Rig::new(NEVER_TO_END);
    rig.call("never", "start");
    rig.frames_now();
    rig.call("never", "stop");
    rig.clock.set(ms(50));
    rig.call("never", "start");
    rig.run_until(ms(200));
    assert!(rig.flag("never", "running"));
    assert_eq!(rig.text("root", "log"), "", "neither stopped nor finished");
}

const AGAIN_FROM_INSIDE: &str = r#"import QtQuick
Item {
  id: root; objectName: "root"
  property bool againOff
  property bool againMoved
  property bool againScript
  property string ask
  property string log
  Rectangle { id: box; objectName: "box"; width: 10; height: 10 }
  NumberAnimation {
    id: off; objectName: "off"; target: box; property: "x"; from: 0; to: 100
    duration: 200; loops: 2; alwaysRunToEnd: true
    onRunningChanged: if (!running && againOff) { againOff = false; off.start() }
  }
  NumberAnimation {
    id: moved; objectName: "moved"; target: box; property: "y"; from: 0; to: 100
    duration: 200; loops: 2; alwaysRunToEnd: true
    onStarted: log += "started "
    onStopped: log += "stopped "
    onFinished: log += "finished "
  }
  function tell(anim) {
    const asked = ask.split(" ")
    ask = ""
    for (const one of asked) if (one) anim[one]()
  }
  Connections {
    target: box
    function onYChanged() {
      if (againMoved) { againMoved = false; moved.start() }
      root.tell(moved)
    }
  }
  SequentialAnimation {
    id: asking; objectName: "asking"
    onStarted: log += "started "
    onStopped: log += "stopped "
    onFinished: log += "finished "
    NumberAnimation { target: box; property: "z"; from: 0; to: 100; duration: 100 }
    ScriptAction { script: root.tell(asking) }
    NumberAnimation { target: box; property: "z"; to: 200; duration: 100 }
  }
  SequentialAnimation {
    id: scripted; objectName: "scripted"; loops: 2; alwaysRunToEnd: true
    PauseAnimation { duration: 100 }
    ScriptAction { script: if (againScript) { againScript = false; scripted.start() } }
    PauseAnimation { duration: 100 }
  }
}
"#;

/// Started again from its own `running` handler, which the stop that cut
/// its loops calls: it has all its loops again, counted from the pass it
/// is in, as a start after the stop returns gives it.
#[test]
fn an_animation_started_again_from_its_running_handler_keeps_all_its_loops() {
    let mut rig = Rig::new(AGAIN_FROM_INSIDE);
    rig.call("off", "start");
    rig.run_until(ms(100));
    rig.set("root", "againOff", Value::Bool(true));
    rig.call("off", "stop");
    assert!(rig.flag("off", "running"), "the handler started it again");
    rig.run_until(ms(300));
    assert!(rig.flag("off", "running"), "two passes from the first");
    rig.run_until(ms(410));
    assert!(!rig.flag("off", "running"));
}

/// Started again from a handler of a value it writes while a pause brings
/// it to now: the step that wrote the value has its timeline, and gives
/// it the loops again once it is done with it.
#[test]
fn an_animation_started_again_from_a_handler_of_its_value_keeps_all_its_loops() {
    let mut rig = Rig::new(AGAIN_FROM_INSIDE);
    rig.call("moved", "start");
    rig.run_until(ms(50));
    rig.call("moved", "stop");
    rig.set("root", "againMoved", Value::Bool(true));
    rig.clock.set(ms(100));
    rig.call("moved", "pause");
    assert!(!rig.flag("root", "againMoved"), "the handler ran");
    rig.call("moved", "resume");
    rig.run_until(ms(300));
    assert!(rig.flag("moved", "running"), "two passes from the first");
    // Resumed between frames, it went on from the next one.
    rig.run_until(ms(450));
    assert!(!rig.flag("moved", "running"));
}

/// `moved` begun, and at 50 ms a handler of its value told to call `ask`
/// on it the next time it hears one.
fn told(ask: &str) -> Rig {
    let mut rig = Rig::new(AGAIN_FROM_INSIDE);
    rig.call("moved", "start");
    rig.run_until(ms(50));
    rig.set("root", "ask", Value::from(ask));
    rig
}

/// A handler that completes the run and starts it again leaves a new run,
/// whether the value came in a frame, a pause or a stop: what it asked of
/// the first is not done to the second.
#[test]
fn an_animation_completed_and_started_again_by_a_handler_of_its_value_runs_on() {
    for ask in ["complete restart", "complete start"] {
        let mut rig = told(ask);
        rig.run_until(ms(100));
        assert!(rig.flag("moved", "running"), "{ask}: the new run");
        assert_eq!(
            rig.text("root", "log"),
            "started stopped finished started ",
            "{ask}"
        );
        rig.run_until(ms(430));
        assert!(rig.flag("moved", "running"), "{ask}: two passes of its own");
        rig.run_until(ms(500));
        assert!(!rig.flag("moved", "running"), "{ask}");
        assert_eq!(rig.num("box", "y"), 100.0, "{ask}");

        let mut rig = told(ask);
        rig.clock.set(ms(100));
        rig.call("moved", "pause");
        assert!(rig.flag("moved", "running"), "{ask}: the new run, paused");
        assert!(rig.flag("moved", "paused"), "{ask}");
        assert_eq!(rig.num("box", "y"), 0.0, "{ask}: at its start");
        rig.call("moved", "resume");
        rig.run_until(ms(450));
        assert!(rig.flag("moved", "running"), "{ask}");
        rig.run_until(ms(550));
        assert!(!rig.flag("moved", "running"), "{ask}");
        assert_eq!(rig.num("box", "y"), 100.0, "{ask}");

        let mut rig = told(ask);
        rig.clock.set(ms(100));
        rig.call("moved", "stop");
        assert!(!rig.flag("moved", "running"), "{ask}: the new run stopped");
        assert_eq!(
            rig.text("root", "log"),
            "started stopped finished started ",
            "{ask}"
        );
        rig.run_until(ms(350));
        assert_eq!(
            rig.text("root", "log"),
            "started stopped finished started stopped finished ",
            "{ask}: at the end of its first pass"
        );
    }
}

/// One completed and then stopped by a handler is over at its end value,
/// with one `stopped`.
#[test]
fn an_animation_completed_and_stopped_by_a_handler_of_its_value_ends_at_its_end() {
    for ask in ["complete", "complete stop"] {
        for paused in [false, true] {
            let mut rig = told(ask);
            if paused {
                rig.clock.set(ms(100));
                rig.call("moved", "pause");
            } else {
                rig.run_until(ms(100));
            }
            assert!(!rig.flag("moved", "running"), "{ask}");
            assert!(!rig.flag("moved", "paused"), "{ask}");
            assert_eq!(rig.num("box", "y"), 100.0, "{ask}");
            assert_eq!(
                rig.text("root", "log"),
                "started stopped finished ",
                "{ask}"
            );
        }
    }
}

/// The value the cut run ends on starts it again: that end is none any
/// more, in a frame as in a pause.
#[test]
fn an_animation_started_again_by_a_handler_of_its_last_value_runs_on() {
    for paused in [false, true] {
        let mut rig = Rig::new(AGAIN_FROM_INSIDE);
        rig.call("moved", "start");
        rig.run_until(ms(150));
        rig.call("moved", "stop");
        rig.set("root", "againMoved", Value::Bool(true));
        // Past the end of the pass, so that the value heard is its last.
        rig.clock.set(ms(260));
        if paused {
            rig.call("moved", "pause");
            rig.call("moved", "resume");
        }
        rig.frames_now();
        assert!(!rig.flag("root", "againMoved"), "the handler ran");
        assert!(rig.flag("moved", "running"));
        assert_eq!(
            rig.text("root", "log"),
            "started ",
            "neither stopped nor finished"
        );
        rig.run_until(ms(1000));
        assert!(!rig.flag("moved", "running"));
        assert_eq!(rig.text("root", "log"), "started stopped finished ");
    }
}

/// What an animation's own script asks of it, as qml6 6.12.1 does it:
/// completed, it is over there, and started again after that it is a new
/// run.
#[test]
fn an_animation_its_own_script_completes_is_over_and_may_start_again() {
    for (ask, again) in [
        ("complete", false),
        ("complete stop", false),
        ("complete start", true),
        ("complete restart", true),
    ] {
        let mut rig = Rig::new(AGAIN_FROM_INSIDE);
        rig.set("root", "ask", Value::from(ask));
        rig.call("asking", "start");
        rig.run_until(ms(120));
        assert_eq!(rig.text("root", "ask"), "", "{ask}: the script ran");
        assert_eq!(rig.flag("asking", "running"), again, "{ask}");
        let once = "started stopped finished ";
        if again {
            assert_eq!(rig.text("root", "log"), format!("{once}started "), "{ask}");
        }
        rig.run_until(ms(500));
        assert!(!rig.flag("asking", "running"), "{ask}");
        assert_eq!(rig.num("box", "z"), 200.0, "{ask}");
        assert_eq!(
            rig.text("root", "log"),
            once.repeat(1 + usize::from(again)),
            "{ask}"
        );
    }
}

/// Started again by one of its own scripts while it runs out: the step
/// the script runs in has its timeline taken out, and gives it the loops
/// again when it puts it back.
#[test]
fn an_animation_started_again_by_its_own_script_keeps_all_its_loops() {
    let mut rig = Rig::new(AGAIN_FROM_INSIDE);
    rig.call("scripted", "start");
    rig.run_until(ms(50));
    rig.set("root", "againScript", Value::Bool(true));
    rig.call("scripted", "stop");
    rig.run_until(ms(150));
    assert!(!rig.flag("root", "againScript"), "the script ran");
    rig.run_until(ms(350));
    assert!(rig.flag("scripted", "running"), "two passes from the first");
    rig.run_until(ms(410));
    assert!(!rig.flag("scripted", "running"));
}

/// The same, when one frame takes the run past the end its stop gave it:
/// that end is none once the script has started it again, and its loops
/// count from the pass the frame took it to, as a start in that frame's
/// handlers would count them.
#[test]
fn an_animation_its_own_script_starts_again_runs_on_past_the_end_its_stop_gave_it() {
    let mut rig = Rig::new(AGAIN_FROM_INSIDE);
    rig.call("scripted", "start");
    rig.run_until(ms(50));
    rig.set("root", "againScript", Value::Bool(true));
    rig.call("scripted", "stop");
    rig.clock.set(ms(250));
    rig.frames_now();
    assert!(!rig.flag("root", "againScript"), "the script ran");
    assert!(rig.flag("scripted", "running"), "past the cut end");
    rig.run_until(ms(590));
    assert!(
        rig.flag("scripted", "running"),
        "two passes from the second"
    );
    rig.run_until(ms(610));
    assert!(!rig.flag("scripted", "running"));
}

const READ_ONLY_TARGETS: &str = r#"import QtQuick
Item {
  id: root; objectName: "root"
  Text { id: label; objectName: "label"; text: "hello" }
  Item { id: inner; objectName: "inner"; property int size: 10 }
  Item { id: holder; readonly property alias size: inner.size }
  NumberAnimation {
    objectName: "wide"; target: label; property: "implicitWidth"
    from: 0; to: 500; duration: 50
  }
  NumberAnimation {
    objectName: "both"; target: label; properties: "implicitWidth,x"
    from: 0; to: 40; duration: 50
  }
  NumberAnimation {
    objectName: "aliased"; target: holder; property: "size"
    from: 0; to: 500; duration: 50
  }
  PropertyAction {
    objectName: "tall"; target: label; property: "implicitHeight"; value: 77
  }
  NumberAnimation {
    objectName: "nowhere"; target: label; property: "implicitWidth"
    from: 0; duration: 50
  }
  PropertyAction {
    objectName: "nothing"; target: label; property: "implicitHeight"
  }
}
"#;

/// What a file may not assign, an animation that names it does not move
/// either: Qt 6.11 warns, and the animation runs on with what else it
/// names.
#[test]
fn an_animation_that_names_a_read_only_property_moves_the_rest_and_warns() {
    let mut rig = Rig::new(READ_ONLY_TARGETS);
    let width = rig.num("label", "implicitWidth");
    let height = rig.num("label", "implicitHeight");
    rig.e.take_log();
    for name in ["wide", "both", "aliased", "tall"] {
        rig.call(name, "start");
    }
    assert!(rig.flag("wide", "running"), "it runs all the same");
    rig.run_until(ms(200));
    assert_eq!(rig.num("label", "implicitWidth"), width);
    assert_eq!(rig.num("label", "implicitHeight"), height);
    assert_eq!(rig.num("inner", "size"), 10.0);
    assert_eq!(rig.num("label", "x"), 40.0, "what else it names moves");
    let warned: Vec<String> = rig
        .e
        .take_log()
        .into_iter()
        .filter(|l| l.level >= ljos_engine::LogLevel::Warning)
        .map(|l| l.message)
        .collect();
    for (ty, name) in [
        ("NumberAnimation", "implicitWidth"),
        ("NumberAnimation", "size"),
        ("PropertyAction", "implicitHeight"),
    ] {
        let want = format!("QML {ty}: Cannot animate read-only property \"{name}\"");
        assert!(
            warned.iter().any(|w| w.contains(&want)),
            "{want} in {warned:?}"
        );
    }
}

/// Without an end of its own to take the property to, it says nothing.
#[test]
fn an_animation_without_an_end_says_nothing_of_a_read_only_property() {
    let mut rig = Rig::new(READ_ONLY_TARGETS);
    let width = rig.num("label", "implicitWidth");
    let height = rig.num("label", "implicitHeight");
    rig.e.take_log();
    for name in ["nowhere", "nothing"] {
        rig.call(name, "start");
    }
    rig.run_until(ms(200));
    assert_eq!(rig.num("label", "implicitWidth"), width);
    assert_eq!(rig.num("label", "implicitHeight"), height);
    let said = rig.e.take_log();
    assert!(said.is_empty(), "{said:?}");
}

/// In a transition too, whether it is a state's, a positioner's or a
/// view's, and however what it names came to be in it: Qt 6.12 warns only
/// where the animation has an end of its own.
#[test]
fn a_transition_that_names_a_read_only_property_moves_the_rest() {
    let state = |animation: &str| {
        format!(
            r#"import QtQuick
Item {{
  id: root; objectName: "root"
  Item {{ id: held; objectName: "held"; readonly property real shut: 5 }}
  states: State {{ name: "on"; PropertyChanges {{ target: held; opacity: 0.5 }} }}
  transitions: Transition {{ {animation} }}
}}
"#
        )
    };
    let positioner = |when: &str, animation: &str| {
        format!(
            r#"import QtQuick
Item {{
  objectName: "root"
  Column {{
    {when}: Transition {{ {animation} }}
    Item {{
      objectName: "held"; width: 9; height: 9; visible: {}
      readonly property real shut: 5
    }}
  }}
}}
"#,
            when == "populate"
        )
    };
    let view = |animation: &str| {
        format!(
            r#"import QtQuick
Item {{
  objectName: "root"
  ListView {{
    width: 99; height: 99; model: 1
    populate: Transition {{ {animation} }}
    delegate: Item {{ objectName: "held"; width: 9; height: 9; readonly property real shut: 5 }}
  }}
}}
"#
        )
    };
    let number = |to: &str| {
        format!(r#"NumberAnimation {{ properties: "shut,opacity"; from: 0; {to}duration: 50 }}"#)
    };
    for (source, warnings) in [
        (
            state(r#"NumberAnimation { target: held; property: "shut"; to: 9; duration: 50 }"#),
            1,
        ),
        (
            state(r#"NumberAnimation { target: held; property: "shut"; duration: 50 }"#),
            0,
        ),
        (
            state(r#"PropertyAction { target: held; property: "shut"; value: 9 }"#),
            1,
        ),
        (
            state(r#"PropertyAction { target: held; property: "shut" }"#),
            0,
        ),
        (positioner("add", &number("to: 0.5; ")), 1),
        (positioner("populate", &number("to: 0.5; ")), 1),
        (positioner("add", &number("")), 0),
        (view(&number("to: 0.5; ")), 1),
        (view(&number("")), 0),
    ] {
        let mut rig = Rig::new(&source);
        if source.contains("states:") {
            rig.set("root", "state", Value::from("on"));
        } else if !rig.flag("held", "visible") {
            rig.frames_now();
            rig.set("held", "visible", Value::Bool(true));
        }
        rig.run_until(ms(30));
        assert_eq!(rig.num("held", "shut"), 5.0, "midway: {source}");
        rig.run_until(ms(300));
        assert_eq!(rig.num("held", "shut"), 5.0, "{source}");
        let ends = if warnings == 1 || source.contains("states:") {
            0.5
        } else {
            1.0
        };
        assert_eq!(rig.num("held", "opacity"), ends, "{source}");
        let log = rig.e.take_log();
        let said = log
            .iter()
            .filter(|l| {
                l.message
                    .contains("Cannot animate read-only property \"shut\"")
            })
            .count();
        assert_eq!(said, warnings, "{source}: {log:?}");
    }
}
