// The macOS style of Ljós (CLEAN_ROOM.md): a push button's bezel, after
// Apple's Human Interface Guidelines ("Buttons": push buttons, the default
// button, bevel and toolbar buttons) and the screenshots of
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// A rounded plate. Unfilled, it is the control colour with a hairline
// edge and a soft shadow under it in light appearance, a lighter plate
// with a faint top highlight in dark. Filled (the default button, a
// checked toggle), it is the accent. A borderless (flat) one shows
// nothing until held down or filled. Its focus ring is a FocusRing round
// it.
//
// With Liquid Glass on (macOS 26; docs/research/liquid-glass.md §5, §6)
// the plate is a small piece of glass instead, the default button's
// tinted with the accent, a capsule at the large size; a borderless one
// stays bare, as glass is never put on content.
import QtQuick
import QtQuick.Controls.macOS.impl
import Ljos.Controls.LiquidGlass

Item {
    id: bezel

    // The roles it draws with (Aqua.roles or MacOSTheme).
    property var look
    property real radius: 6
    property bool down: false
    // Filled with `fillColor` (the accent unless told otherwise).
    property bool filled: false
    property color fillColor: look ? look.accent : "transparent"
    // Borderless: no plate until down or filled.
    property bool borderless: false
    property bool hovered: false
    property bool focusShown: false
    // Liquid Glass: on while the look has it. DECISION: a dial and a
    // stepper set it false: they are not buttons, and the HIG's glass
    // controls list has neither.
    property bool glass: look ? look.glass === true : false
    // A capsule rather than the rounded rectangle, as macOS 26 draws a
    // large button.
    property bool capsule: false
    // Where a press is, for the glass's light.
    property real pressX: width / 2
    property real pressY: height / 2
    // The glass's own group, not its toolbar's (a text or prominent item).
    property bool ownGlass: false
    // How far past the bezel's box the glass draws its edge (Aqua's
    // `buttonOutset`, half a point for a glass button). Only the glass
    // reaches out; the flat plate keeps to the box.
    property real outset: 0
    readonly property real drawnOutset: glassy ? outset : 0

    readonly property bool plate: !borderless || down || filled
    readonly property bool glassy: glass && (!borderless || filled)
    readonly property real shapeRadius: glassy && capsule ? height / 2 : radius
    readonly property color face: !look ? "transparent"
        : filled ? (down ? Aqua.pressed(fillColor, look.dark) : fillColor)
        : borderless ? (down ? look.quaternaryLabel : "transparent")
        : down ? look.controlPressed : look.control

    // The shadow below the plate, a point down (light appearance).
    Rectangle {
        y: 0.5
        width: parent.width
        height: parent.height
        radius: bezel.radius
        color: bezel.look ? bezel.look.bezelShadow : "transparent"
        visible: bezel.plate && !bezel.borderless && !bezel.glassy
    }

    Rectangle {
        id: plate
        width: parent.width
        height: parent.height
        radius: bezel.radius
        color: bezel.face
        visible: bezel.plate && !bezel.glassy
        border.width: bezel.filled || bezel.borderless ? 0 : 0.5
        border.color: bezel.look ? bezel.look.bezelStroke : "transparent"

        // A faint light along the top inside edge: the dark plate's lift.
        Rectangle {
            x: plate.radius / 2
            y: 0.5
            width: parent.width - plate.radius
            height: 1
            color: bezel.look ? bezel.look.bezelHighlight : "transparent"
            visible: !bezel.filled && !bezel.borderless
        }
    }

    Glass {
        objectName: "bezelGlass"
        anchors.fill: parent
        anchors.margins: -bezel.drawnOutset
        visible: bezel.glassy
        size: LiquidGlass.small
        // Apple's macOS glass keeps the window's appearance.
        adaptsToContent: false
        schemeDark: bezel.look ? bezel.look.dark === true : false
        highContrast: bezel.look ? bezel.look.glassContrast === true : false
        borders: bezel.look ? bezel.look.glassBorders === true : false
        reducedMotion: Aqua.reducedMotion
        glassLook: bezel.look && bezel.look.glassLook !== undefined ? bezel.look.glassLook
                                                                     : LiquidGlass.clearLook
        prominent: bezel.filled
        // Only a filled plate is its colour; Glass lays any other tint
        // over the material.
        tint: bezel.filled ? bezel.fillColor : "transparent"
        interactive: true
        pressed: bezel.down
        pressX: bezel.pressX + bezel.drawnOutset
        pressY: bezel.pressY + bezel.drawnOutset
        // The outline of the box's shape, `drawnOutset` out: its corners
        // round by that much more.
        radius: bezel.shapeRadius + bezel.drawnOutset
        own: bezel.ownGlass
    }

    FocusRing {
        shapeRadius: bezel.shapeRadius
        ringColor: bezel.look ? bezel.look.keyboardFocusIndicator : "transparent"
        shown: bezel.focusShown
    }
}
