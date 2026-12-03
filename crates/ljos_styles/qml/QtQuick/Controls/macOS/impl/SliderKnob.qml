// The macOS style of Ljós (CLEAN_ROOM.md): a slider's knob, after Apple's
// Human Interface Guidelines ("Sliders") and the screenshots of
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// A round white knob with a hairline edge and a soft shadow; a slider
// with tick marks has a narrower, upright capsule that points at them.
// Held down it darkens a little.
import QtQuick
import QtQuick.Controls.macOS.impl

Item {
    id: knob

    property var look
    property bool down: false
    property bool focusShown: false
    // Upright capsule instead of a circle, for a slider with tick marks.
    property bool ticked: false
    property bool horizontal: true
    property real size: 20
    property bool dimmed: false

    implicitWidth: ticked && horizontal ? Math.round(size * 0.6) : size
    implicitHeight: ticked && !horizontal ? Math.round(size * 0.6) : size
    opacity: dimmed ? 0.5 : 1

    Rectangle {
        y: 0.5
        width: parent.width
        height: parent.height
        radius: Math.min(width, height) / 2
        color: knob.look ? knob.look.bezelShadow : "transparent"
    }

    Rectangle {
        id: face
        width: parent.width
        height: parent.height
        radius: Math.min(width, height) / 2
        color: !knob.look ? "white" : knob.down ? Aqua.pressed(knob.look.knob, false) : knob.look.knob
        border.width: 0.5
        border.color: knob.look ? knob.look.fieldStroke : "transparent"
    }

    FocusRing {
        shapeRadius: face.radius
        ringColor: knob.look ? knob.look.keyboardFocusIndicator : "transparent"
        shown: knob.focusShown
    }
}
