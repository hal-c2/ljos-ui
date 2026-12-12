// The ring and dot of a Material radio button and radio delegate, a drawing
// of our own (CLEAN_ROOM.md) from
// https://doc.qt.io/qt-6/qml-qtquick-controls-radiobutton.html and
// https://m3.material.io/components/radio-button/specs: a ring 20 across,
// stroke 2, a dot 10 across while checked, a state layer circle of 40.
// The dot is the first child, as the parity feature reads it
// (material-radio-button.feature); the layer and the ripple come after it.
// Plain values only (impl/README.md).
import QtQuick
import Ljos.Design
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl

Rectangle {
    id: part

    property bool checked: false
    property color accent: "#e91e63"
    // The ring while unchecked (Material.secondaryTextColor), and while
    // disabled (Material.hintTextColor).
    property color offColor: "#89000000"
    property color disabledColor: "#60000000"
    // The state layer's ink while unchecked (onSurface).
    property color ink: "#000000"
    // Whether the control is enabled, given by the control: the part sits
    // in a Component the control creates, so its own `enabled` does not
    // follow the control's.
    property bool active: true
    property bool hovered: false
    property bool focused: false
    property bool pressed: false
    property real pressX: width / 2
    property real pressY: height / 2

    readonly property color line: !active ? disabledColor : checked ? accent : offColor

    implicitWidth: 20
    implicitHeight: 20
    radius: width / 2
    color: "transparent"
    border.width: 2
    border.color: line

    Behavior on border.color {
        ColorAnimation { duration: M3.short2 }
    }

    // The dot grows from nothing; at once under reduced motion.
    Rectangle {
        x: (parent.width - width) / 2
        y: (parent.height - height) / 2
        width: 10
        height: 10
        radius: width / 2
        color: part.line
        scale: part.checked ? 1 : 0
        Behavior on scale {
            enabled: !Motion.reduced
            NumberAnimation {
                duration: M3.short3
                easing.type: Easing.BezierSpline
                easing.bezierCurve: M3.standard
            }
        }
    }

    StateLayer {
        z: -1
        x: (part.width - width) / 2
        y: (part.height - height) / 2
        width: 40
        height: 40
        radius: 20
        visible: part.active
        ink: part.checked ? part.accent : part.ink
        hovered: part.hovered
        focused: part.focused
        pressed: part.pressed
    }

    Ripple {
        z: -1
        x: (part.width - width) / 2
        y: (part.height - height) / 2
        width: 40
        height: 40
        clipRadius: 20
        visible: part.active
        ink: part.checked ? part.accent : part.ink
        pressed: part.pressed
        pressX: part.pressX - x
        pressY: part.pressY - y
    }
}
