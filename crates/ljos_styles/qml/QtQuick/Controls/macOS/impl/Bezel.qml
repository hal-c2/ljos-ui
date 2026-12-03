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
import QtQuick
import QtQuick.Controls.macOS.impl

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

    readonly property bool plate: !borderless || down || filled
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
        visible: bezel.plate && !bezel.borderless
    }

    Rectangle {
        id: plate
        width: parent.width
        height: parent.height
        radius: bezel.radius
        color: bezel.face
        visible: bezel.plate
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

    FocusRing {
        shapeRadius: bezel.radius
        ringColor: bezel.look ? bezel.look.keyboardFocusIndicator : "transparent"
        shown: bezel.focusShown
    }
}
