// The macOS style of Ljós (CLEAN_ROOM.md): a switch's track and knob, after
// Apple's Human Interface Guidelines ("Toggles": switches). Qt's macOS
// style has no Switch (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// says it falls back to Fusion); its SwitchDelegate and Ljos.Controls.macOS's
// Switch draw this.
//
// A capsule, the accent when on and a well when off, with a round white
// knob that slides to the side that is on. With reduced motion the knob
// moves at once.
import QtQuick
import QtQuick.Controls.macOS.impl

Item {
    id: track

    property var look
    property bool checked: false
    property bool down: false
    property bool focusShown: false
    property bool dimmed: false
    property bool mirrored: false
    // 0 to 1, how far the knob is toward the on side; a drag moves it.
    property real position: checked ? 1 : 0

    implicitWidth: 38
    implicitHeight: 22
    opacity: dimmed ? 0.5 : 1

    Rectangle {
        id: capsule
        width: parent.width
        height: parent.height
        radius: height / 2
        color: !track.look ? "transparent"
             : track.checked ? (track.down ? track.look.accentPressed : track.look.accent)
             : track.look.well
        border.width: track.checked ? 0 : 0.5
        border.color: track.look ? track.look.fieldStroke : "transparent"
        Behavior on color {
            enabled: !Aqua.reducedMotion
            ColorAnimation { duration: Aqua.moveDuration }
        }
    }

    Rectangle {
        id: knob
        readonly property real inset: 1.5
        readonly property real travel: track.width - width - 2 * inset
        width: track.height - 2 * inset + (track.down ? 4 : 0)
        height: track.height - 2 * inset
        radius: height / 2
        y: inset
        x: inset + (track.mirrored ? 1 - track.position : track.position) * travel
        color: track.look ? track.look.knob : "white"
        border.width: 0.5
        border.color: track.look ? track.look.fieldStroke : "transparent"
        Behavior on x {
            enabled: !Aqua.reducedMotion
            NumberAnimation { duration: Aqua.moveDuration; easing.type: Easing.OutCubic }
        }
        Behavior on width {
            enabled: !Aqua.reducedMotion
            NumberAnimation { duration: Aqua.pressDuration }
        }
    }

    FocusRing {
        shapeRadius: track.height / 2
        ringColor: track.look ? track.look.keyboardFocusIndicator : "transparent"
        shown: track.focusShown
    }
}
