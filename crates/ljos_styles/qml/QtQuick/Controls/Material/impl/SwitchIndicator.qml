// The track and handle of a Material switch and switch delegate, a drawing
// of our own (CLEAN_ROOM.md) from
// https://doc.qt.io/qt-6/qml-qtquick-controls-switch.html and
// https://m3.material.io/components/switch/specs: a track 52 by 32, outline
// 2; the handle 16 across off, 24 on, 28 pressed, a state layer circle of 40
// round it. Colours and the pixels of material-switch.feature are Qt's
// measured ones. The handle follows `position` (a drag), glides in 200 ms
// when it is let go, and is at its end at once under reduced motion.
// Plain values only (impl/README.md).
import QtQuick
import Ljos.Design
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl

Rectangle {
    id: part

    property bool checked: false
    // The press is down: the handle is at its largest.
    property bool down: false
    // T.Switch's visualPosition: 0 at the start, 1 at the end.
    property real position: checked ? 1 : 0
    property bool dark: false
    property color accent: "#e91e63"
    // Material.background: the disabled handle.
    property color surface: "#fffbfe"
    // Whether the control is enabled, given by the control: the part sits
    // in a Component the control creates, so its own `enabled` does not
    // follow the control's.
    property bool active: true
    property bool hovered: false
    property bool focused: false
    property bool pressed: down
    property real pressX: width / 2
    property real pressY: height / 2

    // In the dark theme the accent is drawn lighter and the handle on it
    // darker, so the handle stands out from the track.
    readonly property color onTrack: dark ? Qt.tint(accent, "#66ffffff") : accent
    readonly property color offLine: dark ? "#bdbdbd" : "#757575"
    readonly property color layerInk: checked ? accent : (dark ? "#e6e0e9" : "#1d1b20")

    implicitWidth: 52
    implicitHeight: 32
    width: 52
    height: 32
    radius: 16
    color: !active ? (dark ? "#1ee6e1e5" : "#1e1c1b1f")
         : checked ? onTrack
         : dark ? "transparent" : "#e7e0ec"
    border.width: 2
    border.color: !active ? color : checked ? onTrack : offLine

    Behavior on color {
        ColorAnimation { duration: M3.short4 }
    }

    // Over the track, under the handle.
    StateLayer {
        x: handle.x + handle.width / 2 - width / 2
        y: handle.y + handle.height / 2 - height / 2
        width: 40
        height: 40
        radius: 20
        visible: part.active
        ink: part.layerInk
        hovered: part.hovered
        focused: part.focused
        pressed: part.pressed
    }

    Ripple {
        x: handle.x + handle.width / 2 - width / 2
        y: handle.y + handle.height / 2 - height / 2
        width: 40
        height: 40
        clipRadius: 20
        visible: part.active
        ink: part.layerInk
        pressed: part.pressed
    }

    // A 28 pixel disc, drawn smaller when off and larger when on.
    Rectangle {
        id: handle
        x: Math.max(2, Math.min(parent.width - width - 2, part.position * parent.width - (width / 2)))
        y: 2
        width: 28
        height: 28
        radius: 14
        scale: part.down ? 1 : part.checked ? 24 / 28 : 16 / 28
        color: !part.active ? part.surface
             : part.checked ? (part.dark ? Qt.darker(part.accent, 1.4) : "#ffffff")
             : part.offLine

        // A drag moves it at once; a let go glides.
        Behavior on x {
            enabled: !part.down && !Motion.reduced
            NumberAnimation {
                duration: M3.short4
                easing.type: Easing.BezierSpline
                easing.bezierCurve: M3.standard
            }
        }
        Behavior on scale {
            enabled: !Motion.reduced
            NumberAnimation {
                duration: M3.short2
                easing.type: Easing.BezierSpline
                easing.bezierCurve: M3.standard
            }
        }
        Behavior on color {
            ColorAnimation { duration: M3.short4 }
        }
    }
}
