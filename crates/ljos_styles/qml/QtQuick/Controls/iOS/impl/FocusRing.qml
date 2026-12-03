// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Focus and selection":
// a control that has the keyboard on an iPad shows a ring in the tint
// around it). Put it in a control's background, as large as it.
import QtQuick
import QtQuick.Controls.iOS.impl

Rectangle {
    property real gap: 3
    property real cornerRadius: 0
    property bool shown: false
    property color tint: IOSStyle.tint

    x: -gap
    y: -gap
    width: parent ? parent.width + gap * 2 : 0
    height: parent ? parent.height + gap * 2 : 0
    radius: cornerRadius + gap
    color: "transparent"
    border.width: 3
    border.color: IOSStyle.alpha(tint, 0.6)
    visible: shown
}
