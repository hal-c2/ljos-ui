// The macOS style of Ljós (CLEAN_ROOM.md): a switch's track and knob, after
// Apple's Human Interface Guidelines ("Toggles": switches). Qt's macOS
// style has no Switch (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// says it falls back to Fusion); its SwitchDelegate and Ljos.Controls.macOS's
// Switch draw this.
//
// A capsule, the accent when on and a well when off, with a round white
// knob that slides to the side that is on. With reduced motion the knob
// moves at once.
//
// With Liquid Glass on (macOS 26; docs/research/liquid-glass.md §4, §5)
// the knob held down or dragged turns to glass over the track, and is
// white again when let go.
import QtQuick
import QtQuick.Controls.macOS.impl
import Ljos.Controls.LiquidGlass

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
    property bool glass: look ? look.glass === true : false
    readonly property bool glassy: glass && down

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
        color: track.glassy ? "transparent" : track.look ? track.look.knob : "white"
        border.width: track.glassy ? 0 : 0.5
        border.color: track.look ? track.look.fieldStroke : "transparent"
        Behavior on x {
            enabled: !Aqua.reducedMotion
            NumberAnimation { duration: Aqua.moveDuration; easing.type: Easing.OutCubic }
        }
        Behavior on width {
            enabled: !Aqua.reducedMotion
            NumberAnimation { duration: Aqua.pressDuration }
        }

        Glass {
            id: knobGlass
            anchors.fill: parent
            // Kept while it materializes out after a release.
            visible: track.glass && (track.down || knobGlass.presence > 0)
            shown: track.down
            size: LiquidGlass.small
            schemeDark: track.look ? track.look.dark === true : false
            highContrast: track.look ? track.look.glassContrast === true : false
            borders: track.look ? track.look.glassBorders === true : false
            reducedMotion: Aqua.reducedMotion
            glassLook: track.look && track.look.glassLook !== undefined ? track.look.glassLook
                                                                         : LiquidGlass.clearLook
            interactive: true
            pressed: track.down
            radius: knob.radius
        }
    }

    FocusRing {
        shapeRadius: track.height / 2
        ringColor: track.look ? track.look.keyboardFocusIndicator : "transparent"
        shown: track.focusShown
    }
}
