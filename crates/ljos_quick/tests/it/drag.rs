//! What a DragHandler's persistent translation keeps. The pointer paths are
//! in `features/input/drag-handler*.feature`; this pins what the feature's
//! defaults cannot reach.

use crate::common;

use common::*;
use ljos_engine::Value;
use ljos_quick::{MouseButtons, PointerEvent, QuickScene};
use ljos_runtime::Time;

fn ms(n: u64) -> Time {
    Time::from_millis(n)
}

#[test]
fn an_axis_turned_off_keeps_what_its_drags_added_up_to_whatever_its_limits() {
    // The second drag presses 5 left of the pad's centre, which SnapAlways
    // takes up; the others keep the pad where it is under the pointer.
    for (extra, pad) in [
        ("", (30.0, 30.0)),
        ("snapMode: DragHandler.SnapAlways", (30.0, 30.0)),
        ("target: null", (0.0, 0.0)),
    ] {
        let e = engine();
        let root = load(
            &e,
            &format!(
                "import QtQuick\nItem {{\n width: 300; height: 300\n \
                 property bool free: true\n property real cap: 1000\n \
                 Item {{\n  objectName: \"pad\"\n  width: 100; height: 100\n  \
                 DragHandler {{\n   objectName: \"drag\"\n   \
                 xAxis.enabled: free\n   xAxis.maximum: cap\n   {extra}\n  }}\n \
                 }}\n}}\n"
            ),
        );
        let pad_item = find(&e, root, "pad");
        let drag = find(&e, root, "drag");
        let mut s = scene(&e, root, 300.0, 300.0);
        frame(&mut s, &e);
        let at = |x, y| Value::Vector2d(ljos_engine::Vector2d { x, y });
        // The move that takes the pointer changes no translation, so each
        // drag has one after it.
        let press = |s: &mut QuickScene, x, y, t| {
            s.pointer_event(&e, &PointerEvent::press(x, y, ms(t)));
        };
        let moved = |s: &mut QuickScene, x, y, t| {
            s.pointer_event(&e, &PointerEvent::moved(x, y, MouseButtons::LEFT, ms(t)));
        };
        press(&mut s, 50.0, 50.0, 0);
        moved(&mut s, 70.0, 50.0, 10);
        moved(&mut s, 80.0, 50.0, 20);
        s.pointer_event(&e, &PointerEvent::release(80.0, 50.0, ms(30)));
        frame(&mut s, &e);
        assert_eq!(
            get(&e, drag, "persistentTranslation"),
            at(30.0, 0.0),
            "{extra}: the first drag"
        );
        // A maximum of 10 is short of the 30 x has: it is not where x
        // goes once its axis is off.
        set(&e, root, "free", Value::Bool(false));
        set(&e, root, "cap", Value::Real(10.0));
        frame(&mut s, &e);
        press(&mut s, 75.0, 50.0, 1000);
        moved(&mut s, 75.0, 70.0, 1010);
        moved(&mut s, 75.0, 80.0, 1020);
        assert_eq!(
            get(&e, drag, "persistentTranslation"),
            at(30.0, 30.0),
            "{extra}: x keeps its 30 while y moves"
        );
        s.pointer_event(&e, &PointerEvent::release(75.0, 80.0, ms(1030)));
        assert_eq!(
            get(&e, drag, "persistentTranslation"),
            at(30.0, 30.0),
            "{extra}: released"
        );
        assert_eq!(
            (num(&e, pad_item, "x"), num(&e, pad_item, "y")),
            pad,
            "{extra}"
        );
    }
}
