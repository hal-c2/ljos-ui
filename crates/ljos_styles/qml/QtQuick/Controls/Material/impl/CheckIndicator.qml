// The box of a Material check box and check delegate, a drawing of our own
// (CLEAN_ROOM.md) from https://doc.qt.io/qt-6/qml-qtquick-controls-checkbox.html
// and https://m3.material.io/components/checkbox/specs: an 18 pixel square,
// stroke 2, radius 2; filled with the accent and a mark when checked; a
// state layer circle of 40 round it. Plain values only (impl/README.md).
import QtQuick
import QtQuick.Shapes
import Ljos.Design
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl

Rectangle {
    id: part

    // Qt.Unchecked, Qt.PartiallyChecked or Qt.Checked.
    property int checkState: Qt.Unchecked
    property color accent: "#e91e63"
    // The outline while unchecked, and while disabled.
    property color offColor: "#89000000"
    property color disabledColor: "#60000000"
    // The mark on the accent, and on the disabled fill.
    property color markColor: "#ffffff"
    property color disabledMarkColor: "#fffbfe"
    // The state layer's ink while unchecked (onSurface).
    property color ink: "#000000"
    // Whether the control is enabled, given by the control: the part sits
    // in a Component the control creates, so its own `enabled` does not
    // follow the control's.
    property bool active: true
    property bool hovered: false
    property bool focused: false
    property bool pressed: false
    // Where the press was, in this item's coordinates.
    property real pressX: width / 2
    property real pressY: height / 2

    readonly property bool on: checkState !== Qt.Unchecked
    readonly property color fill: !active ? disabledColor : accent

    implicitWidth: 18
    implicitHeight: 18
    radius: 2
    color: on ? fill : "transparent"
    border.width: 2
    border.color: !active ? disabledColor : on ? accent : offColor

    Behavior on color {
        ColorAnimation { duration: M3.short2 }
    }

    StateLayer {
        x: (part.width - width) / 2
        y: (part.height - height) / 2
        width: 40
        height: 40
        radius: 20
        visible: part.active
        ink: part.on ? part.accent : part.ink
        hovered: part.hovered
        focused: part.focused
        pressed: part.pressed
    }

    Ripple {
        id: ripple
        x: (part.width - width) / 2
        y: (part.height - height) / 2
        width: 40
        height: 40
        clipRadius: 20
        visible: part.active
        ink: part.on ? part.accent : part.ink
        pressed: part.pressed
        pressX: part.pressX - x
        pressY: part.pressY - y
    }

    // A tick: a short stroke down and a long one up.
    Shape {
        width: 18
        height: 18
        visible: part.checkState === Qt.Checked
        ShapePath {
            strokeColor: part.active ? part.markColor : part.disabledMarkColor
            strokeWidth: 2
            fillColor: "transparent"
            capStyle: ShapePath.FlatCap
            joinStyle: ShapePath.MiterJoin
            PathSvg { path: "M 4 9.2 L 7.4 12.6 L 14 5.4" }
        }
    }

    // Partly checked: a dash.
    Rectangle {
        x: (parent.width - width) / 2
        y: (parent.height - height) / 2
        width: 10
        height: 2
        color: part.active ? part.markColor : part.disabledMarkColor
        visible: part.checkState === Qt.PartiallyChecked
    }
}
