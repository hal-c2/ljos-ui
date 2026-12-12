// The macOS style of Ljós (CLEAN_ROOM.md): a switch's track and knob, after
// Apple's Human Interface Guidelines ("Toggles": switches). Qt's macOS
// style has no Switch (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// says it falls back to Fusion); Ljós's macOS Switch and SwitchDelegate
// draw this, in both modules.
//
// A capsule, the accent when on and a well when off, with a round white
// knob that slides to the side that is on. With reduced motion the knob
// moves at once.
//
// With Liquid Glass on (macOS 26; docs/research/liquid-glass.md §4, §5)
// the knob held down or dragged turns to glass over the track, and is
// white again when let go.
//
// macOS 26 also reshapes the switch while Liquid Glass is on: a larger
// capsule (54 by 24 at the regular size, Aqua.glassMetrics) whose knob is
// a capsule too, 32 by 20, 2 points in from the edge, measured on macOS 27
// (PR #942's pictures). DECISION: the knob is 1.6 times as wide as it is
// high at every size, the regular one's proportion. It is white, a little
// see-through in dark (Aqua.glassKnob).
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
    readonly property color knobFill: !look ? "white" : glass ? Aqua.glassKnob(look.dark === true) : look.knob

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
        objectName: "switchKnob"
        readonly property real inset: track.glass ? 2 : 1.5
        readonly property real travel: track.width - width - 2 * inset
        readonly property real rest: track.glass ? Math.round(height * 1.6) : height
        // Only the press's stretch and the knob's way along the track
        // animate, not width and x themselves: those also follow the
        // track's size, and a switch laid out for the first time would
        // otherwise grow its knob from nothing and slide it into place.
        property real stretch: track.down ? 4 : 0
        property real along: track.mirrored ? 1 - track.position : track.position
        width: rest + stretch
        height: track.height - 2 * inset
        radius: height / 2
        y: inset
        x: inset + along * travel
        color: track.glassy ? "transparent" : track.knobFill
        border.width: track.glassy ? 0 : 0.5
        border.color: track.look ? track.look.fieldStroke : "transparent"
        Behavior on along {
            enabled: !Aqua.reducedMotion
            NumberAnimation { duration: Aqua.moveDuration; easing.type: Easing.OutCubic }
        }
        Behavior on stretch {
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
            // Apple's macOS glass keeps the window's appearance.
            adaptsToContent: false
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
