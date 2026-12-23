//! With no host a `Window` declared in an item is drawn in the tree it is
//! in. Its popups lie over it there too, so a press on one is the popup's
//! and not that of the content behind it (#1714).

use crate::common::create_main;
use ljos::input::PointerEvent;
use ljos::testing::TestWindow;

const MAIN: &str = r#"
import QtQuick
import QtQuick.Controls

Item {
    width: 400; height: 300
    property int behind: 0
    property int inPopup: 0
    property alias shown: popup.visible

    // A window's own `x` and `y` are its place on a screen: with none it
    // is where the item it is in is.
    Item {
        x: 100; y: 50
        Window {
            width: 200; height: 160
            visible: true
            MouseArea { anchors.fill: parent; onPressed: behind++ }
            Popup {
                id: popup
                x: 20; y: 30; width: 100; height: 60; padding: 0
                closePolicy: Popup.NoAutoClose
                contentItem: MouseArea { onPressed: inPopup++ }
            }
        }
    }
}
"#;

#[test]
fn a_press_on_a_popup_of_a_nested_window_is_the_popups() {
    let engine = ljos::engine();
    let root = create_main(&engine, MAIN);
    let mut window = TestWindow::new(&engine, 400.0, 300.0);
    window.show(root).unwrap();
    window.settle().unwrap();

    let press = |window: &mut TestWindow| {
        let now = window.now();
        window.pointer(&PointerEvent::press(150.0, 100.0, now));
        window.pointer(&PointerEvent::release(150.0, 100.0, now));
        window.settle().unwrap();
        ["behind", "inPopup"].map(|p| engine.read_by_name(root, p).to_number())
    };
    // The point is one of the window's content until the popup is there.
    assert_eq!(press(&mut window), [1.0, 0.0], "with the popup closed");

    engine.write_by_name(root, "shown", true.into()).unwrap();
    window.settle().unwrap();
    assert_eq!(press(&mut window), [1.0, 1.0], "with the popup open");
}
