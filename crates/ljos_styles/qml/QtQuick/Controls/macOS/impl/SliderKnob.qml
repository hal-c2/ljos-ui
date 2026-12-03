// The macOS style of Ljós (CLEAN_ROOM.md): a slider's knob, after Apple's
// Human Interface Guidelines ("Sliders") and the screenshots of
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// A round white knob with a hairline edge and a soft shadow; a slider
// with tick marks has a narrower, upright capsule that points at them.
// Held down it darkens a little.
//
// With Liquid Glass on (macOS 26; docs/research/liquid-glass.md §4, §5) a
// knob held down turns to glass, materializing in and out, and is white
// again when let go.
import QtQuick
import QtQuick.Controls.macOS.impl
import Ljos.Controls.LiquidGlass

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
    property bool glass: look ? look.glass === true : false
    // Where a press is, for the glass's light.
    property real pressX: width / 2
    property real pressY: height / 2
    readonly property bool glassy: glass && down

    implicitWidth: ticked && horizontal ? Math.round(size * 0.6) : size
    implicitHeight: ticked && !horizontal ? Math.round(size * 0.6) : size
    opacity: dimmed ? 0.5 : 1

    Rectangle {
        y: 0.5
        width: parent.width
        height: parent.height
        radius: Math.min(width, height) / 2
        color: knob.look ? knob.look.bezelShadow : "transparent"
        visible: !knob.glassy
    }

    Rectangle {
        id: face
        width: parent.width
        height: parent.height
        radius: Math.min(width, height) / 2
        color: knob.glassy ? "transparent"
             : !knob.look ? "white" : knob.down ? Aqua.pressed(knob.look.knob, false) : knob.look.knob
        border.width: knob.glassy ? 0 : 0.5
        border.color: knob.look ? knob.look.fieldStroke : "transparent"
    }

    Glass {
        id: thumbGlass
        anchors.fill: parent
        // Kept while it materializes out after a release.
        visible: knob.glass && (knob.down || thumbGlass.presence > 0)
        shown: knob.down
        size: LiquidGlass.small
        schemeDark: knob.look ? knob.look.dark === true : false
        highContrast: knob.look ? knob.look.glassContrast === true : false
        borders: knob.look ? knob.look.glassBorders === true : false
        reducedMotion: Aqua.reducedMotion
        glassLook: knob.look && knob.look.glassLook !== undefined ? knob.look.glassLook
                                                                   : LiquidGlass.clearLook
        interactive: true
        pressed: knob.down
        pressX: knob.pressX
        pressY: knob.pressY
        radius: face.radius
    }

    FocusRing {
        shapeRadius: face.radius
        ringColor: knob.look ? knob.look.keyboardFocusIndicator : "transparent"
        shown: knob.focusShown
    }
}
