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
//
// macOS 26 also reshapes the knob while Liquid Glass is on: a capsule
// longer along the track than across it (20 by 16 at the regular size,
// Aqua.glassMetrics), white, a little see-through in dark
// (Aqua.glassKnob). `cross` is the measure across the track.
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
    property real cross: size
    property bool dimmed: false
    property bool glass: look ? look.glass === true : false
    // Where a press is, for the glass's light.
    property real pressX: width / 2
    property real pressY: height / 2
    readonly property bool glassy: glass && down
    // The knob's white, before a press darkens it.
    readonly property color fill: !look ? "white" : glass ? Aqua.glassKnob(look.dark === true) : look.knob

    // A ticked knob points at the ticks, `size` long across the track.
    implicitWidth: horizontal ? (ticked ? Math.round(size * 0.6) : size) : (ticked ? size : cross)
    implicitHeight: horizontal ? (ticked ? size : cross) : (ticked ? Math.round(size * 0.6) : size)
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
        color: knob.glassy ? "transparent" : knob.down ? Aqua.pressed(knob.fill, false) : knob.fill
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
        // Apple's macOS glass keeps the window's appearance.
        adaptsToContent: false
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
