//! What a device's panel, crown and button read reaches the handlers a
//! program gives its items, as on the desktop: a tap on a chip presses it,
//! the button is Escape to the focused item, the crown turns a `Wheel`, a
//! finger dragged far enough drags.

use std::rc::Rc;
use std::sync::Arc;

use ljos_bare::{ButtonEvent, Input, Phase, TouchEvent};
use ljos_bare_ui::input::{active_focus_item, deliver};
use ljos_compiler::{Project, compile_file};
use ljos_engine::{Engine, MapSource, ObjectId, Value};
use ljos_front::QtTypeOracle;
use ljos_runtime::VirtualClock;

struct App {
    engine: Engine,
    clock: Arc<VirtualClock>,
    root: ObjectId,
}

fn load(source: &str) -> App {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    let clock = Arc::new(VirtualClock::new());
    engine.set_clock(Rc::new(Arc::clone(&clock)));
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
        clock,
        root,
    }
}

impl App {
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

    fn read(&self, name: &str, prop: &str) -> Value {
        self.engine.read_by_name(self.find(name), prop)
    }

    fn num(&self, name: &str, prop: &str) -> f64 {
        self.read(name, prop)
            .as_number()
            .unwrap_or_else(|| panic!("{name}.{prop} is not a number"))
    }

    fn touch(&self, phase: Phase, x: u16, y: u16) -> bool {
        deliver(
            &self.engine,
            self.root,
            Input::Touch(TouchEvent { phase, x, y }),
        )
    }

    fn tap(&self, x: u16, y: u16) {
        self.touch(Phase::Down, x, y);
        self.touch(Phase::Up, x, y);
    }

    fn button(&self, e: ButtonEvent) -> bool {
        deliver(&self.engine, self.root, Input::Button(e))
    }

    fn wait_ms(&self, ms: u64) {
        self.clock.advance_ms(ms);
        self.engine.advance_timers(self.engine.now());
    }
}

/// A watch face in small: a chip that counts its presses, a focused root
/// whose keys and crown are counted, as the smartwatch's `Main` has them.
const WATCH: &str = r#"
import Ljos.Ui

Rectangle {
    id: root
    objectName: "root"
    width: 200
    height: 200
    focus: true

    property int presses: 0
    property int doubles: 0
    property int longs: 0
    property int lastKey: 0
    property int notches: 0
    property bool wheelActive: wheel.active

    Keys.onPressed: (event: KeyEvent) => {
        root.lastKey = event.key
        event.accepted = event.key === Key.Escape
    }

    Wheel {
        id: wheel
        objectName: "wheel"
        onWheel: (event: WheelEvent) => {
            root.notches += Math.round(-event.angleDelta.y / 120)
        }
    }

    Item {
        id: chip
        objectName: "chip"
        x: 20
        y: 20
        width: 60
        height: 40

        signal pressed()
        onPressed: root.presses += 1
        property bool down: tap.pressed

        Tap {
            id: tap
            objectName: "tap"
            onTapped: chip.pressed()
            onDoubleTapped: root.doubles += 1
            onLongPressed: root.longs += 1
        }
    }

    Rectangle {
        objectName: "cover"
        x: 120
        y: 20
        width: 60
        height: 40
        fill: "red"
    }
}
"#;

#[test]
fn a_tap_on_a_chip_reaches_its_handler() {
    let app = load(WATCH);
    assert!(app.touch(Phase::Down, 30, 30), "the chip's Tap heard it");
    assert_eq!(app.read("chip", "down"), Value::Bool(true));
    assert!(app.touch(Phase::Up, 30, 30));
    assert_eq!(app.read("chip", "down"), Value::Bool(false));
    assert_eq!(app.num("root", "presses"), 1.0);
    assert_eq!(app.num("tap", "tapCount"), 1.0);
}

#[test]
fn a_tap_beside_the_chip_presses_nothing() {
    let app = load(WATCH);
    assert!(!app.touch(Phase::Down, 150, 150));
    app.touch(Phase::Up, 150, 150);
    // An item over another hides nothing from a Tap it has none of: still
    // none pressed.
    app.tap(130, 30);
    assert_eq!(app.num("root", "presses"), 0.0);
}

#[test]
fn a_finger_let_go_off_the_chip_is_no_tap() {
    let app = load(WATCH);
    app.touch(Phase::Down, 30, 30);
    app.touch(Phase::Move, 34, 33);
    assert_eq!(
        app.read("chip", "down"),
        Value::Bool(true),
        "within the drag distance"
    );
    app.touch(Phase::Move, 70, 30);
    assert_eq!(
        app.read("chip", "down"),
        Value::Bool(false),
        "a drag is no tap"
    );
    app.touch(Phase::Up, 70, 30);
    assert_eq!(app.num("root", "presses"), 0.0);
}

#[test]
fn two_quick_taps_are_a_double_tap_and_a_slow_one_is_not() {
    let app = load(WATCH);
    app.tap(30, 30);
    app.wait_ms(200);
    app.tap(32, 31);
    assert_eq!(app.num("tap", "tapCount"), 2.0);
    assert_eq!(app.num("root", "doubles"), 1.0);
    assert_eq!(app.num("root", "presses"), 2.0, "each tap is a tap");
    app.wait_ms(500);
    app.tap(30, 30);
    assert_eq!(app.num("tap", "tapCount"), 1.0);
    assert_eq!(app.num("root", "doubles"), 1.0);
}

#[test]
fn a_press_held_long_is_a_long_press_and_no_tap() {
    let app = load(WATCH);
    app.touch(Phase::Down, 30, 30);
    app.wait_ms(500);
    assert_eq!(app.num("root", "longs"), 0.0);
    app.wait_ms(400);
    assert_eq!(app.num("root", "longs"), 1.0);
    assert!(app.num("tap", "timeHeld") >= 0.8);
    app.touch(Phase::Up, 30, 30);
    assert_eq!(app.num("root", "presses"), 0.0);
    assert_eq!(app.num("tap", "timeHeld"), -1.0);
}

#[test]
fn the_button_is_escape_to_the_focused_item() {
    let app = load(WATCH);
    assert_eq!(active_focus_item(&app.engine, app.root), Some(app.root));
    assert_eq!(app.read("root", "activeFocus"), Value::Bool(true));
    assert!(app.button(ButtonEvent::Press(0)), "Escape is accepted");
    assert_eq!(app.num("root", "lastKey"), f64::from(0x0100_0000));
    assert!(
        !app.button(ButtonEvent::Release(0)),
        "nothing takes the release"
    );
}

#[test]
fn the_crown_turns_the_wheel_a_notch_a_detent() {
    let app = load(WATCH);
    assert!(app.button(ButtonEvent::Turn(2)));
    assert_eq!(
        app.num("root", "notches"),
        2.0,
        "clockwise is down the list"
    );
    assert_eq!(app.read("root", "wheelActive"), Value::Bool(true));
    app.button(ButtonEvent::Turn(-1));
    assert_eq!(app.num("root", "notches"), 1.0);
    app.wait_ms(150);
    assert_eq!(
        app.read("root", "wheelActive"),
        Value::Bool(false),
        "still for 0.1 s"
    );
}

const KEYS: &str = r#"
import Ljos.Ui

Item {
    id: root
    objectName: "root"
    width: 100
    height: 100
    property int outer: 0
    property int inner: 0
    property int escapes: 0
    Keys.onPressed: (event: KeyEvent) => {
        root.outer = event.key
        event.accepted = true
    }

    Item {
        objectName: "field"
        focus: true
        width: 50
        height: 50
        Keys.onPressed: (event: KeyEvent) => {
            root.inner = event.key
            event.accepted = false
        }
        Keys.onEscapePressed: root.escapes += 1
    }
}
"#;

#[test]
fn a_key_the_focused_item_lets_go_reaches_the_item_it_is_in() {
    let app = load(KEYS);
    let field = app.find("field");
    assert_eq!(active_focus_item(&app.engine, app.root), Some(field));
    assert_eq!(app.read("field", "activeFocus"), Value::Bool(true));
    assert!(ljos_bare_ui::input::deliver_key(
        &app.engine,
        app.root,
        0x20,
        true
    ));
    assert_eq!(app.num("root", "inner"), 32.0);
    assert_eq!(app.num("root", "outer"), 32.0, "passed on to the root");

    // Escape has a handler of its own on the field: taken there.
    app.button(ButtonEvent::Press(0));
    assert_eq!(app.num("root", "escapes"), 1.0);
    assert_eq!(app.num("root", "outer"), 32.0, "not passed on");
}

const SWIPE: &str = r#"
import Ljos.Ui

Item {
    id: root
    width: 200
    height: 200
    Item {
        id: pages
        objectName: "pages"
        width: 200
        height: 200
        property real dx: 0
        property int moves: 0
        property bool dragging: swipe.active
        Drag {
            id: swipe
            objectName: "swipe"
            onTranslationChanged: {
                pages.dx = swipe.translation.x
                pages.moves += 1
            }
        }
        Item {
            id: button
            objectName: "button"
            x: 10
            y: 10
            width: 80
            height: 80
            property int taps: 0
            Tap { onTapped: button.taps += 1 }
        }
    }
}
"#;

#[test]
fn a_finger_dragged_far_enough_drags_and_is_no_tap() {
    let app = load(SWIPE);
    app.touch(Phase::Down, 50, 50);
    app.touch(Phase::Move, 45, 50);
    assert_eq!(
        app.read("pages", "dragging"),
        Value::Bool(false),
        "not yet past 10"
    );
    app.touch(Phase::Move, 20, 52);
    assert_eq!(app.read("pages", "dragging"), Value::Bool(true));
    assert_eq!(app.num("pages", "dx"), -30.0);
    assert_eq!(
        app.num("pages", "x"),
        -30.0,
        "the target, its parent, moved"
    );
    assert_eq!(app.num("pages", "y"), 2.0);
    app.touch(Phase::Move, 10, 52);
    assert_eq!(app.num("pages", "dx"), -40.0);
    assert_eq!(app.num("pages", "moves"), 2.0);
    app.touch(Phase::Up, 10, 52);
    assert_eq!(app.read("pages", "dragging"), Value::Bool(false));
    assert_eq!(app.num("pages", "x"), -40.0, "it stays where it was let go");
    assert_eq!(app.num("button", "taps"), 0.0, "the drag took the tap");
    let swipe = app.find("swipe");
    assert_eq!(
        app.engine.read_by_name(swipe, "persistentTranslation"),
        Value::Vector2d(ljos_engine::Vector2d { x: -40.0, y: 2.0 })
    );
}

#[test]
fn a_short_touch_in_a_draggable_page_taps() {
    let app = load(SWIPE);
    app.tap(50, 50);
    assert_eq!(app.num("button", "taps"), 1.0);
    assert_eq!(app.num("pages", "x"), 0.0);
}

/// Where a finger lifts just past the chip's edge, within the drag
/// distance, no policy taps, and all but `ReleaseWithinBounds` let go of
/// the press as soon as the finger leaves.
#[test]
fn a_tap_let_go_just_off_its_item_is_no_tap() {
    for (policy, name, held) in [
        (0, "DragThreshold", false),
        (1, "WithinBounds", false),
        (2, "ReleaseWithinBounds", true),
        (3, "DragWithinBounds", false),
    ] {
        let app = load(WATCH);
        app.engine
            .write_by_name(app.find("tap"), "gesturePolicy", Value::Int(policy))
            .expect("gesturePolicy");
        app.touch(Phase::Down, 76, 56);
        // 7 px on, 3 px past the chip's right edge at 80.
        app.touch(Phase::Move, 83, 58);
        assert_eq!(app.read("chip", "down"), Value::Bool(held), "{name}");
        app.touch(Phase::Up, 83, 58);
        assert_eq!(app.num("root", "presses"), 0.0, "{name}");
        assert_eq!(app.read("chip", "down"), Value::Bool(false), "{name}");
    }
}

/// The handler's margin is part of where a tap may be let go.
#[test]
fn a_tap_let_go_in_the_margin_of_its_handler_taps() {
    for policy in 0..4 {
        for (margin, taps) in [(5.0, 1.0), (2.0, 0.0)] {
            let app = load(WATCH);
            let tap = app.find("tap");
            app.engine
                .write_by_name(tap, "gesturePolicy", Value::Int(policy))
                .expect("gesturePolicy");
            app.engine
                .write_by_name(tap, "margin", Value::Real(margin))
                .expect("margin");
            app.touch(Phase::Down, 76, 56);
            app.touch(Phase::Move, 83, 58);
            app.touch(Phase::Up, 83, 58);
            assert_eq!(app.num("root", "presses"), taps, "{policy}, {margin}");
        }
    }
}

/// Where a tap may be let go ends just before the chip's far edge, at 80,
/// and with a margin just on the margin's. One below 0 takes nothing away.
#[test]
fn the_far_edge_is_off_the_item_and_in_the_margin() {
    for policy in 0..4 {
        for (margin, x, taps) in [
            (0.0, 79, 1.0),
            (0.0, 80, 0.0),
            (3.0, 80, 1.0),
            (3.0, 83, 1.0),
            (3.0, 84, 0.0),
            (-4.0, 79, 1.0),
            (-4.0, 80, 0.0),
        ] {
            let app = load(WATCH);
            let tap = app.find("tap");
            app.engine
                .write_by_name(tap, "gesturePolicy", Value::Int(policy))
                .expect("gesturePolicy");
            app.engine
                .write_by_name(tap, "margin", Value::Real(margin))
                .expect("margin");
            app.touch(Phase::Down, 76, 56);
            app.touch(Phase::Move, x, 56);
            app.touch(Phase::Up, x, 56);
            assert_eq!(
                app.num("root", "presses"),
                taps,
                "policy {policy}, margin {margin}, let go at {x}"
            );
        }
    }
}

/// A finger that leaves the chip and comes back before it lifts taps only
/// where the policy asks no more than where it lifts.
#[test]
fn a_finger_that_left_and_came_back_taps_only_by_where_it_lifts() {
    for (policy, name, taps) in [
        (0, "DragThreshold", 0.0),
        (1, "WithinBounds", 0.0),
        (2, "ReleaseWithinBounds", 1.0),
        (3, "DragWithinBounds", 0.0),
    ] {
        let app = load(WATCH);
        app.engine
            .write_by_name(app.find("tap"), "gesturePolicy", Value::Int(policy))
            .expect("gesturePolicy");
        app.touch(Phase::Down, 76, 56);
        app.touch(Phase::Move, 83, 58);
        app.touch(Phase::Move, 76, 56);
        app.touch(Phase::Up, 76, 56);
        assert_eq!(app.num("root", "presses"), taps, "{name}");
    }
}

/// A chip that moves from under a finger that lies still is not tapped
/// when the finger lifts, whatever the policy.
#[test]
fn a_finger_lifted_where_the_item_no_longer_is_is_no_tap() {
    for (policy, name) in [
        (0, "DragThreshold"),
        (1, "WithinBounds"),
        (2, "ReleaseWithinBounds"),
        (3, "DragWithinBounds"),
    ] {
        let app = load(WATCH);
        app.engine
            .write_by_name(app.find("tap"), "gesturePolicy", Value::Int(policy))
            .expect("gesturePolicy");
        app.touch(Phase::Down, 30, 30);
        app.engine
            .write_by_name(app.find("chip"), "x", Value::Real(100.0))
            .expect("x");
        app.touch(Phase::Up, 30, 30);
        assert_eq!(app.num("root", "presses"), 0.0, "{name}");
        assert_eq!(app.read("chip", "down"), Value::Bool(false), "{name}");
    }
}

/// Two chips that overlap, each with a `containmentMask` that gives the
/// other its half; a dot with a wide target of its own, in a box that clips
/// or not.
const MASKED: &str = r#"
import Ljos.Core
import Ljos.Ui

Item {
    id: root
    objectName: "root"
    width: 200
    height: 200
    property string log: ""

    Item {
        id: left
        objectName: "left"
        x: 20
        y: 20
        width: 24
        height: 24
        containmentMask: Item { width: 18; height: 24 }
        Tap { objectName: "leftTap"; onTapped: root.log += "left " }
    }

    Item {
        id: right
        objectName: "right"
        x: 32
        y: 20
        width: 24
        height: 24
        containmentMask: Object {
            function contains(p: point): bool { return p.x >= 6 && p.x < 24 }
        }
        Tap { onTapped: root.log += "right " }
    }

    Item {
        objectName: "box"
        x: 100
        y: 100
        width: 20
        height: 20

        Item {
            id: dot
            objectName: "dot"
            width: 20
            height: 20
            containmentMask: Item { x: -20; y: -20; width: 60; height: 60 }
            Tap {
                objectName: "dotTap"
                gesturePolicy: Tap.ReleaseWithinBounds
                onTapped: root.log += "dot "
            }
        }
    }
}
"#;

#[test]
fn a_finger_finds_an_item_where_its_containment_mask_says() {
    for (x, y, heard) in [
        (22, 30, "left "),
        (37, 30, "left "),
        (38, 30, "right "),
        (54, 30, "right "),
        (110, 110, "dot "),
        (85, 110, "dot "),
        (135, 135, "dot "),
        (75, 110, ""),
        (145, 110, ""),
    ] {
        let app = load(MASKED);
        app.tap(x, y);
        let log = app.read("root", "log").to_js_string();
        assert_eq!(log.as_str(), heard, "at {x}, {y}");
    }
}

/// Off its item is off its mask for a tap that is let go, whatever the
/// policy. A margin is around the rectangle and takes in the whole of it,
/// and a mask that reaches further still counts.
#[test]
fn a_tap_let_go_off_the_containment_mask_is_no_tap() {
    for policy in 0..4 {
        for (tap, margin, from, to, heard) in [
            ("leftTap", 0.0, 34, 37, "left "),
            ("leftTap", 0.0, 34, 38, ""),
            ("leftTap", 0.0, 34, 40, ""),
            ("leftTap", 1.0, 34, 40, "left "),
            ("leftTap", -4.0, 34, 37, "left "),
            ("leftTap", -4.0, 34, 40, ""),
            ("dotTap", 0.0, 84, 82, "dot "),
            ("dotTap", 5.0, 84, 82, "dot "),
            ("dotTap", 5.0, 84, 78, ""),
        ] {
            let app = load(MASKED);
            let y = if tap == "dotTap" { 110 } else { 30 };
            let handler = app.find(tap);
            app.engine
                .write_by_name(handler, "gesturePolicy", Value::Int(policy))
                .expect("gesturePolicy");
            app.engine
                .write_by_name(handler, "margin", Value::Real(margin))
                .expect("margin");
            app.touch(Phase::Down, from, y);
            app.touch(Phase::Move, to, y);
            app.touch(Phase::Up, to, y);
            let log = app.read("root", "log").to_js_string();
            assert_eq!(
                log.as_str(),
                heard,
                "{tap}, policy {policy}, margin {margin}, let go at {to}"
            );
        }
    }
}

/// What an item is in clips by its rectangle, whatever the item's mask, and
/// a mask that is gone leaves the rectangle.
#[test]
fn a_containment_mask_reaches_no_further_than_a_clip() {
    let app = load(MASKED);
    let log = || app.read("root", "log").to_js_string().as_str().to_owned();
    app.engine
        .write_by_name(app.find("box"), "clip", Value::Bool(true))
        .expect("clip");
    app.tap(85, 110);
    assert_eq!(log(), "");
    app.tap(110, 110);
    assert_eq!(log(), "dot ");
    app.engine
        .write_by_name(app.find("left"), "containmentMask", Value::Null)
        .expect("containmentMask");
    app.engine
        .write_by_name(app.find("right"), "visible", Value::Bool(false))
        .expect("visible");
    app.tap(42, 30);
    assert_eq!(log(), "dot left ");
}

/// An item that clips is cut to its rectangle itself, too.
#[test]
fn a_containment_mask_reaches_no_further_than_the_items_own_clip() {
    let app = load(MASKED);
    let log = || app.read("root", "log").to_js_string().as_str().to_owned();
    app.engine
        .write_by_name(app.find("dot"), "clip", Value::Bool(true))
        .expect("clip");
    app.tap(85, 110);
    app.tap(135, 135);
    assert_eq!(log(), "");
    app.tap(110, 110);
    assert_eq!(log(), "dot ");
}

/// A `Tap` waiting for a mouse, for a pointer that is no finger, or for
/// Control held takes no finger: the panel is a touch screen and no key is
/// held on it.
#[test]
fn a_tap_for_another_device_or_held_keys_takes_no_finger() {
    for (prop, v) in [
        // PointerDevice.Mouse, PointerDevice.Generic, Qt.ControlModifier.
        ("devices", 0x1),
        ("pointerTypes", 0x1),
        ("modifiers", 0x0400_0000),
    ] {
        let app = load(WATCH);
        app.engine
            .write_by_name(app.find("tap"), prop, Value::Int(v))
            .unwrap_or_else(|e| panic!("{prop}: {e:?}"));
        assert!(!app.touch(Phase::Down, 30, 30), "{prop}: nothing took it");
        assert_eq!(app.read("chip", "down"), Value::Bool(false), "{prop}");
        app.touch(Phase::Up, 30, 30);
        assert_eq!(app.num("root", "presses"), 0.0, "{prop}");
    }
    // No modifiers asked for is what a finger holds.
    let app = load(WATCH);
    app.engine
        .write_by_name(app.find("tap"), "modifiers", Value::Int(0))
        .expect("modifiers");
    app.tap(30, 30);
    assert_eq!(app.num("root", "presses"), 1.0);
}

/// A tap is bounded by the item it is in, as on the desktop, not by the
/// item it moves: with its target set to the cover beside the chip, a
/// finger that stays on the chip keeps the press and taps.
#[test]
fn a_tap_keeps_to_the_item_it_is_in_whatever_its_target() {
    for (policy, name) in [
        (0, "DragThreshold"),
        (1, "WithinBounds"),
        (2, "ReleaseWithinBounds"),
        (3, "DragWithinBounds"),
    ] {
        let app = load(WATCH);
        let tap = app.find("tap");
        app.engine
            .write_by_name(tap, "gesturePolicy", Value::Int(policy))
            .expect("gesturePolicy");
        app.engine
            .write_by_name(tap, "target", Value::Object(app.find("cover")))
            .expect("target");
        app.touch(Phase::Down, 30, 30);
        app.touch(Phase::Move, 34, 33);
        assert_eq!(app.read("chip", "down"), Value::Bool(true), "{name}");
        app.touch(Phase::Up, 34, 33);
        assert_eq!(app.num("root", "presses"), 1.0, "{name}");
    }
}

/// A tap with no target is bounded by the item it is in, as one with its
/// default target is: a finger lifted on the chip taps, and one lifted off
/// it does not.
#[test]
fn a_tap_with_no_target_keeps_to_the_item_it_is_in() {
    for (policy, name) in [
        (0, "DragThreshold"),
        (1, "WithinBounds"),
        (2, "ReleaseWithinBounds"),
        (3, "DragWithinBounds"),
    ] {
        for (at, taps, place) in [((74, 30), 1.0, "on the chip"), ((84, 30), 0.0, "off it")] {
            let app = load(WATCH);
            let tap = app.find("tap");
            app.engine
                .write_by_name(tap, "gesturePolicy", Value::Int(policy))
                .expect("gesturePolicy");
            app.engine
                .write_by_name(tap, "target", Value::Null)
                .expect("target");
            // 6 px on at most, within the drag distance; the chip's right
            // edge is at 80.
            app.touch(Phase::Down, 78, 30);
            app.touch(Phase::Move, at.0, at.1);
            app.touch(Phase::Up, at.0, at.1);
            assert_eq!(app.num("root", "presses"), taps, "{name}, lifted {place}");
        }
    }
}

/// Past the drag distance only the default policy gives the tap up, as on
/// the desktop: a bounded tap still taps where the finger lifts inside,
/// and its long press is gone.
#[test]
fn a_bounded_tap_dragged_far_within_its_item_still_taps_but_never_long() {
    for (policy, name, taps) in [
        (0, "DragThreshold", 0.0),
        (1, "WithinBounds", 1.0),
        (2, "ReleaseWithinBounds", 1.0),
        (3, "DragWithinBounds", 1.0),
    ] {
        let app = load(WATCH);
        app.engine
            .write_by_name(app.find("tap"), "gesturePolicy", Value::Int(policy))
            .expect("gesturePolicy");
        app.touch(Phase::Down, 22, 22);
        // 40 px along, still on the chip.
        app.touch(Phase::Move, 62, 22);
        app.wait_ms(900);
        assert_eq!(app.num("root", "longs"), 0.0, "{name}");
        app.touch(Phase::Up, 62, 22);
        assert_eq!(app.num("root", "presses"), taps, "{name}");
    }
}

const FOCUS: &str = r#"
import Ljos.Ui

Item {
    id: root
    objectName: "root"
    width: 100
    height: 100
    property int a: 0
    property int b: 0
    property int c: 0

    Item {
        id: a
        objectName: "a"
        focus: true
        Keys.forwardTo: [b, c, b]
        Keys.onPressed: (event: KeyEvent) => {
            root.a += 1
            event.accepted = false
        }
    }
    Item {
        id: b
        objectName: "b"
        Keys.forwardTo: [c, a]
        Keys.onPressed: (event: KeyEvent) => {
            root.b += 1
            event.accepted = false
        }
    }
    Item {
        id: c
        objectName: "c"
        Keys.forwardTo: [b, a]
        Keys.onPressed: (event: KeyEvent) => {
            root.c += 1
            event.accepted = false
        }
    }
}
"#;

/// Writing `focus` once the items are made moves the focus, as on the
/// desktop: the item asking takes it and the one that had it gives it up.
#[test]
fn an_item_that_asks_for_the_focus_takes_it() {
    let app = load(FOCUS);
    let (a, b) = (app.find("a"), app.find("b"));
    assert_eq!(active_focus_item(&app.engine, app.root), Some(a));
    app.engine
        .write_by_name(b, "focus", Value::Bool(true))
        .expect("focus");
    assert_eq!(active_focus_item(&app.engine, app.root), Some(b));
    assert_eq!(app.read("b", "activeFocus"), Value::Bool(true));
    assert_eq!(app.read("a", "activeFocus"), Value::Bool(false));
    assert_eq!(app.read("a", "focus"), Value::Bool(false));

    // Given up, it is no longer the active focus.
    app.engine
        .write_by_name(b, "focus", Value::Bool(false))
        .expect("focus");
    assert_eq!(app.read("b", "activeFocus"), Value::Bool(false));
}

/// Lists that name each other, and an item named twice, give each item
/// the key once in a turn: without that the depth alone would let them
/// call thousands of handlers for one key.
#[test]
fn forward_lists_that_name_each_other_give_each_item_the_key_once() {
    let app = load(FOCUS);
    assert!(!ljos_bare_ui::input::deliver_key(
        &app.engine,
        app.root,
        0x20,
        true
    ));
    for name in ["a", "b", "c"] {
        assert_eq!(app.num("root", name), 1.0, "{name}");
    }
}

/// Two `Wheel`s on one item and one on the item beneath, as on the
/// desktop: every handler of the item that takes the turn hears it, the
/// last declared first, and a blocking one keeps it from the item beneath,
/// never from its siblings. A disabled one, one across the crown that is
/// not active, and one that takes no mouse hear nothing.
const WHEELS: &str = r#"
import Ljos.Ui

Item {
    id: root
    objectName: "root"
    width: 200
    height: 200
    property string heard: ""

    Wheel {
        objectName: "below"
        onWheel: root.heard += "below "
    }

    Item {
        objectName: "face"
        anchors.fill: parent

        Wheel {
            objectName: "first"
            onWheel: root.heard += "first "
        }
        Wheel {
            objectName: "second"
            onWheel: root.heard += "second "
        }
        Wheel {
            objectName: "across"
            onWheel: root.heard += "across "
        }
        Wheel {
            objectName: "off"
            onWheel: root.heard += "off "
        }
        Wheel {
            objectName: "touchOnly"
            onWheel: root.heard += "touchOnly "
        }
    }
}
"#;

#[test]
fn every_wheel_of_an_item_hears_the_crown_and_blocking_stops_only_the_items_beneath() {
    let app = load(WHEELS);
    let set = |name: &str, prop: &str, v: Value| {
        app.engine
            .write_by_name(app.find(name), prop, v)
            .unwrap_or_else(|e| panic!("{name}.{prop}: {e:?}"));
    };
    // Qt.Horizontal; the crown turns only along.
    set("across", "orientation", Value::Int(1));
    set("off", "enabled", Value::Bool(false));
    // PointerDevice.TouchScreen.
    set("touchOnly", "devices", Value::Int(2));
    assert!(app.button(ButtonEvent::Turn(1)));
    assert_eq!(
        app.read("root", "heard").to_js_string().as_str(),
        "second first ",
    );
    for name in ["first", "second"] {
        assert_eq!(app.read(name, "active"), Value::Bool(true), "{name}");
    }
    for name in ["across", "off", "touchOnly"] {
        assert_eq!(app.read(name, "active"), Value::Bool(false), "{name}");
        assert_eq!(app.num(name, "rotation"), 0.0, "{name}");
    }

    // Neither blocks: the item beneath hears it too, and something took it.
    set("first", "blocking", Value::Bool(false));
    set("second", "blocking", Value::Bool(false));
    set("root", "heard", Value::from(""));
    assert!(app.button(ButtonEvent::Turn(1)));
    assert_eq!(
        app.read("root", "heard").to_js_string().as_str(),
        "second first below ",
    );

    // Each keeps its own timeout: none is cut short by another's turn.
    for name in ["first", "second", "below"] {
        assert_eq!(app.read(name, "active"), Value::Bool(true), "{name}");
    }
    app.wait_ms(150);
    for name in ["first", "second", "below"] {
        assert_eq!(app.read(name, "active"), Value::Bool(false), "{name}");
    }
}

/// Nothing at the centre takes a turn across the crown: nothing took it.
#[test]
fn a_turn_no_wheel_takes_is_not_taken() {
    let app = load(
        r#"
import Ljos.Ui

Item {
    width: 200
    height: 200
    Wheel { objectName: "across" }
}
"#,
    );
    app.engine
        .write_by_name(app.find("across"), "orientation", Value::Int(1))
        .expect("orientation");
    assert!(!app.button(ButtonEvent::Turn(1)));
    assert_eq!(app.read("across", "active"), Value::Bool(false));
}

/// A script's number is any double: a wait too long to arm is no panic
/// on a device, but a wait that never ends.
#[test]
fn a_long_press_or_crown_timeout_too_long_to_arm_never_ends() {
    for seconds in [f64::INFINITY, 1e30] {
        let app = load(WATCH);
        app.engine
            .write_by_name(app.find("tap"), "longPressThreshold", Value::Real(seconds))
            .expect("longPressThreshold");
        app.engine
            .write_by_name(app.find("wheel"), "activeTimeout", Value::Real(seconds))
            .expect("activeTimeout");
        app.touch(Phase::Down, 30, 30);
        app.wait_ms(60_000);
        assert_eq!(app.num("root", "longs"), 0.0, "{seconds}");
        app.touch(Phase::Up, 30, 30);
        assert_eq!(app.num("root", "presses"), 1.0, "{seconds}: a tap");
        app.button(ButtonEvent::Turn(1));
        app.wait_ms(60_000);
        assert_eq!(
            app.read("root", "wheelActive"),
            Value::Bool(true),
            "{seconds}"
        );
        // The next turn moves the one timeout on, as before.
        app.button(ButtonEvent::Turn(1));
        assert_eq!(app.num("root", "notches"), 2.0, "{seconds}");
    }
}

/// An item that asks for the focus before anything looked for it still
/// takes it from the one the file gave it to, which gives up its `focus`:
/// once the asking item lets it go, the focus does not go back.
#[test]
fn an_item_that_asks_for_the_focus_first_takes_it_from_the_files_choice() {
    let app = load(FOCUS);
    let (a, b) = (app.find("a"), app.find("b"));
    app.engine
        .write_by_name(b, "focus", Value::Bool(true))
        .expect("focus");
    assert_eq!(app.read("a", "focus"), Value::Bool(false));
    assert_eq!(active_focus_item(&app.engine, app.root), Some(b));
    app.engine
        .write_by_name(b, "focus", Value::Bool(false))
        .expect("focus");
    assert_ne!(active_focus_item(&app.engine, app.root), Some(a));
    assert_eq!(app.read("a", "activeFocus"), Value::Bool(false));
}

/// An item reached first at the end of a long route, too deep to pass
/// the key on, passes it on when a shorter route reaches it, and hears it
/// only once.
const ROUTES: &str = r#"
import Ljos.Ui

Item {
    id: root
    objectName: "root"
    width: 100
    height: 100
    property int c: 0
    property int d: 0

    Item {
        focus: true
        Keys.forwardTo: [b, c]
    }
    Item { id: b; Keys.forwardTo: [x2] }
    Item { id: x2; Keys.forwardTo: [x3] }
    Item { id: x3; Keys.forwardTo: [x4] }
    Item { id: x4; Keys.forwardTo: [x5] }
    Item { id: x5; Keys.forwardTo: [x6] }
    Item { id: x6; Keys.forwardTo: [x7] }
    Item { id: x7; Keys.forwardTo: [c] }
    Item {
        id: c
        Keys.forwardTo: [d]
        Keys.onPressed: (event: KeyEvent) => {
            root.c += 1
            event.accepted = false
        }
    }
    Item {
        id: d
        Keys.onPressed: (event: KeyEvent) => {
            root.d += 1
            event.accepted = true
        }
    }
}
"#;

#[test]
fn a_shorter_route_passes_the_key_on_from_an_item_a_longer_one_reached() {
    let app = load(ROUTES);
    assert!(ljos_bare_ui::input::deliver_key(
        &app.engine,
        app.root,
        0x20,
        true
    ));
    assert_eq!(app.num("root", "d"), 1.0, "d took it");
    assert_eq!(
        app.num("root", "c"),
        1.0,
        "c heard it once, at the long route's end"
    );
}

/// A `Wheel` its sibling turns off while the turn is under way does not
/// hear it, as on the desktop.
#[test]
fn a_wheel_turned_off_by_another_during_a_turn_does_not_hear_it() {
    let app = load(
        r#"
import Ljos.Ui

Item {
    id: root
    objectName: "root"
    width: 200
    height: 200
    property string heard: ""
    Wheel {
        id: first
        objectName: "first"
        onWheel: root.heard += "first "
    }
    Wheel {
        objectName: "second"
        onWheel: {
            root.heard += "second "
            first.enabled = false
        }
    }
}
"#,
    );
    assert!(app.button(ButtonEvent::Turn(1)));
    assert_eq!(app.read("root", "heard").to_js_string().as_str(), "second ");
    assert_eq!(app.read("first", "active"), Value::Bool(false));
    assert_eq!(app.num("first", "rotation"), 0.0);
}

/// A `Wheel` destroyed while active leaves no timer behind: nothing is
/// left to wake the device for.
#[test]
fn a_wheel_destroyed_while_active_leaves_no_timer() {
    let app = load(
        r#"
import Ljos.Ui

Item {
    width: 200
    height: 200
    Wheel { objectName: "wheel" }
}
"#,
    );
    let wheel = app.find("wheel");
    assert!(app.button(ButtonEvent::Turn(1)));
    assert!(app.engine.next_timer_deadline().is_some(), "its timeout");
    assert!(app.engine.destroy_now(wheel));
    assert_eq!(app.engine.next_timer_deadline(), None);
}

/// A knob on a track: dragged along x only, between 0 and 100.
const KNOB: &str = r#"
import Ljos.Ui

Item {
    id: root
    width: 200
    height: 200
    Item {
        id: knob
        objectName: "knob"
        width: 20
        height: 20
        Drag {
            id: drag
            objectName: "drag"
            xAxis.minimum: 0
            xAxis.maximum: 100
            yAxis.enabled: false
        }
    }
}
"#;

#[test]
fn a_drag_keeps_to_its_enabled_axis_and_within_its_limits() {
    let app = load(KNOB);
    app.touch(Phase::Down, 10, 10);
    app.touch(Phase::Move, 10, 60);
    assert_eq!(
        app.read("drag", "active"),
        Value::Bool(false),
        "a move along the disabled axis alone takes nothing"
    );
    app.touch(Phase::Move, 40, 60);
    assert_eq!(app.read("drag", "active"), Value::Bool(true));
    assert_eq!(app.num("knob", "x"), 30.0);
    assert_eq!(app.num("knob", "y"), 0.0, "y is not dragged along");
    app.touch(Phase::Move, 300, 60);
    assert_eq!(app.num("knob", "x"), 100.0, "held at xAxis.maximum");
    app.touch(Phase::Up, 300, 60);
    let drag = app.find("drag");
    assert_eq!(
        app.engine.read_by_name(drag, "persistentTranslation"),
        Value::Vector2d(ljos_engine::Vector2d { x: 100.0, y: 0.0 }),
        "as far as the knob went"
    );
}

/// A pad whose drag can have its x axis turned off and limited to 10,
/// with `extra` in the handler.
fn lockable(extra: &str) -> String {
    format!(
        r#"
import Ljos.Ui

Item {{
    id: root
    width: 300
    height: 300
    property bool free: true
    property real cap: 1000
    Item {{
        objectName: "pad"
        width: 100
        height: 100
        Drag {{
            objectName: "drag"
            xAxis.enabled: root.free
            xAxis.maximum: root.cap
            {extra}
        }}
    }}
}}
"#
    )
}

#[test]
fn an_axis_turned_off_keeps_what_its_drags_added_up_to_whatever_its_limits() {
    // The second drag presses 5 left of the pad's centre, which SnapAlways
    // takes up; the others keep the pad where it is under the finger.
    for (case, extra, pad) in [
        ("its parent", "", (30.0, 30.0)),
        ("snapping", "snapMode: Drag.SnapAlways", (30.0, 30.0)),
        ("no target", "", (0.0, 0.0)),
    ] {
        let app = load(&lockable(extra));
        if case == "no target" {
            // The dialect has no `null` to write this with.
            app.engine
                .write_by_name(app.find("drag"), "target", Value::Null)
                .unwrap();
        }
        app.touch(Phase::Down, 50, 50);
        app.touch(Phase::Move, 80, 50);
        app.touch(Phase::Up, 80, 50);
        let drag = app.find("drag");
        let persistent = || app.engine.read_by_name(drag, "persistentTranslation");
        let at = |x, y| Value::Vector2d(ljos_engine::Vector2d { x, y });
        assert_eq!(persistent(), at(30.0, 0.0), "{case}: the first drag");
        // A maximum of 10 is short of the 30 x has: it is not where x
        // goes once its axis is off.
        app.engine
            .write_by_name(app.root, "free", Value::Bool(false))
            .unwrap();
        app.engine
            .write_by_name(app.root, "cap", Value::Real(10.0))
            .unwrap();
        app.touch(Phase::Down, 75, 50);
        app.touch(Phase::Move, 75, 80);
        assert_eq!(
            persistent(),
            at(30.0, 30.0),
            "{case}: x keeps its 30 while y moves"
        );
        app.touch(Phase::Up, 75, 80);
        assert_eq!(persistent(), at(30.0, 30.0), "{case}: released");
        assert_eq!((app.num("pad", "x"), app.num("pad", "y")), pad, "{case}");
    }
}

/// A knob dragged by a handler on the track, pressed beside it.
fn snapping(mode: &str) -> String {
    format!(
        r#"
import Ljos.Ui

Item {{
    width: 200
    height: 200
    Item {{
        id: knob
        objectName: "knob"
        x: 50
        y: 50
        width: 20
        height: 20
    }}
    Drag {{
        target: knob
        snapMode: Drag.{mode}
    }}
}}
"#
    )
}

#[test]
fn a_drag_pressed_beside_its_target_brings_the_target_under_the_finger_by_its_snap_mode() {
    for (mode, x, y) in [
        ("SnapAuto", 110.0, 90.0),
        ("SnapAlways", 110.0, 90.0),
        ("SnapIfPressedOutsideTarget", 110.0, 90.0),
        ("NoSnap", 70.0, 50.0),
    ] {
        let app = load(&snapping(mode));
        app.touch(Phase::Down, 100, 100);
        app.touch(Phase::Move, 120, 100);
        assert_eq!(
            (app.num("knob", "x"), app.num("knob", "y")),
            (x, y),
            "{mode}"
        );
    }
    // Pressed on the target, only SnapAlways moves it.
    for (mode, x) in [("SnapAlways", 65.0), ("SnapIfPressedOutsideTarget", 70.0)] {
        let app = load(&snapping(mode));
        app.touch(Phase::Down, 55, 60);
        app.touch(Phase::Move, 75, 60);
        assert_eq!(app.num("knob", "x"), x, "{mode}");
    }
}
