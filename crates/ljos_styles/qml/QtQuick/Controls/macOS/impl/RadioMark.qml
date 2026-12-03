// The macOS style of Ljós (CLEAN_ROOM.md): a radio button's circle, after
// Apple's Human Interface Guidelines ("Toggles": radio buttons) and the
// screenshots of https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// Off, a circle of the control background with a hairline edge; on, a
// circle of the accent with a white dot in its middle.
import QtQuick
import QtQuick.Controls.macOS.impl

Item {
    id: radio

    property var look
    property bool checked: false
    property bool down: false
    property bool focusShown: false
    property bool dimmed: false

    implicitWidth: 14
    implicitHeight: 14
    opacity: dimmed ? 0.5 : 1

    Rectangle {
        y: 0.5
        width: parent.width
        height: parent.height
        radius: width / 2
        color: radio.look ? radio.look.bezelShadow : "transparent"
        visible: !radio.checked
    }

    Rectangle {
        width: parent.width
        height: parent.height
        radius: width / 2
        color: !radio.look ? "transparent"
             : radio.checked ? (radio.down ? radio.look.accentPressed : radio.look.accent)
             : radio.down ? radio.look.controlPressed : radio.look.controlBackground
        border.width: radio.checked ? 0 : 0.5
        border.color: radio.look ? radio.look.fieldStroke : "transparent"

        Rectangle {
            anchors.centerIn: parent
            width: Math.round(parent.width * 0.42)
            height: width
            radius: width / 2
            color: radio.look ? radio.look.accentText : "white"
            visible: radio.checked
        }
    }

    FocusRing {
        shapeRadius: radio.width / 2
        ringColor: radio.look ? radio.look.keyboardFocusIndicator : "transparent"
        shown: radio.focusShown
    }
}
