// The macOS style of Ljós (CLEAN_ROOM.md): the keyboard focus ring,
// after Apple's Human Interface Guidelines ("Focus and selection") and the
// screenshots of https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// A ring in the accent, half see-through, drawn round the outside of the
// shape it follows: put it in a part, sized as the part, with the part's
// radius. As it comes it settles in from a little wider, as AppKit's
// does; with reduced motion it is there at once.
import QtQuick
import QtQuick.Controls.macOS.impl

Rectangle {
    id: ring

    // The radius of the shape it goes round.
    property real shapeRadius: 0
    property color ringColor: "transparent"
    property real ringWidth: Aqua.focusRingWidth
    // Whether it is shown; it is drawn only while shown.
    property bool shown: false
    // How far beyond its place it starts, settling in.
    property real spread: 0

    x: -ringWidth - spread
    y: -ringWidth - spread
    width: parent ? parent.width + 2 * (ringWidth + spread) : 0
    height: parent ? parent.height + 2 * (ringWidth + spread) : 0
    radius: shapeRadius > 0 ? shapeRadius + ringWidth + spread : 0
    color: "transparent"
    border.width: ringWidth
    border.color: ringColor
    visible: shown
    opacity: shown ? 1 : 0

    onShownChanged: {
        if (shown && !Aqua.reducedMotion) {
            spread = 6
            settle.restart()
        } else {
            settle.stop()
            spread = 0
        }
    }

    NumberAnimation {
        id: settle
        target: ring
        property: "spread"
        to: 0
        duration: Aqua.moveDuration
        easing.type: Easing.OutCubic
    }
}
