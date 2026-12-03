// Material's press ripple (impl/README.md, "States";
// m3.material.io/foundations/interaction/states/applying-states): ink
// spreading from where the press was over the shape, fading after the
// release. A drawing of our own (CLEAN_ROOM.md).
//
// It needs no clip: a circle grown inside a rounded shape is drawn as the
// rounded rectangle where the two meet, its bounds the circle's clamped to
// the shape and its radius the smaller of the circle's and the shape's.
// That is the true meeting while the circle is small and once it covers
// the shape, and close between.
//
// Under reduced motion (Ljos.Design's Motion.reduced) it does not spread:
// the whole shape fades in and out.
import QtQuick
import Ljos.Design
import QtQuick.Controls.Material.impl

Item {
    id: ripple

    property bool pressed: false
    // Where the press was, in this item's coordinates; the middle for a key.
    property real pressX: width / 2
    property real pressY: height / 2
    property color ink: "#000000"
    // The radius of the shape it spreads over.
    property real clipRadius: 0
    property real peakOpacity: M3.pressOpacity

    // How far the circle has spread, 0 to 1, and how visible it is.
    property real spread: 0
    property real fade: 0

    readonly property real cx: Math.max(0, Math.min(width, pressX))
    readonly property real cy: Math.max(0, Math.min(height, pressY))
    // Far enough to cover the farthest corner from the press.
    readonly property real reach: Math.sqrt(Math.pow(Math.max(cx, width - cx), 2)
                                            + Math.pow(Math.max(cy, height - cy), 2))
    readonly property real r: Motion.reduced ? reach : Math.max(1, reach * spread)

    onPressedChanged: {
        if (pressed) {
            grow.stop()
            out.stop()
            spread = Motion.reduced ? 1 : 0
            fade = 1
            if (!Motion.reduced)
                grow.start()
        } else {
            out.start()
        }
    }

    NumberAnimation {
        id: grow
        target: ripple
        property: "spread"
        to: 1
        duration: M3.medium2
        easing.type: Easing.BezierSpline
        easing.bezierCurve: M3.standardDecelerate
    }
    NumberAnimation {
        id: out
        target: ripple
        property: "fade"
        to: 0
        duration: M3.medium1
        easing.type: Easing.BezierSpline
        easing.bezierCurve: M3.standard
    }

    Rectangle {
        visible: ripple.fade > 0
        x: Math.max(0, ripple.cx - ripple.r)
        y: Math.max(0, ripple.cy - ripple.r)
        width: Math.min(ripple.width, ripple.cx + ripple.r) - x
        height: Math.min(ripple.height, ripple.cy + ripple.r) - y
        // A circle while it is small, the shape's corners once it covers it.
        radius: Math.min(Math.min(width, height) / 2,
                         Math.min(width, height) / 2 * (1 - ripple.spread) + ripple.clipRadius * ripple.spread)
        color: ripple.ink
        opacity: ripple.peakOpacity * ripple.fade
    }
}
