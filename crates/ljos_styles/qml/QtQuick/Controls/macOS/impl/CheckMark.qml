// The macOS style of Ljós (CLEAN_ROOM.md): a check box's box, after Apple's
// Human Interface Guidelines ("Toggles": check boxes) and the screenshots
// of https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// A small rounded square. Off, it is the control background with a
// hairline edge; on or mixed, it is filled with the accent and holds a
// white check mark or dash.
import QtQuick
import QtQuick.Controls.macOS.impl

Item {
    id: box

    property var look
    // Qt.Unchecked, Qt.PartiallyChecked or Qt.Checked.
    property int checkState: Qt.Unchecked
    property bool down: false
    property bool focusShown: false
    property bool dimmed: false
    property real radius: 3.5

    readonly property bool on: checkState !== Qt.Unchecked

    implicitWidth: 14
    implicitHeight: 14
    opacity: dimmed ? 0.5 : 1

    Rectangle {
        y: 0.5
        width: parent.width
        height: parent.height
        radius: box.radius
        color: box.look ? box.look.bezelShadow : "transparent"
        visible: !box.on
    }

    Rectangle {
        width: parent.width
        height: parent.height
        radius: box.radius
        color: !box.look ? "transparent"
             : box.on ? (box.down ? box.look.accentPressed : box.look.accent)
             : box.down ? box.look.controlPressed : box.look.controlBackground
        border.width: box.on ? 0 : 0.5
        border.color: box.look ? box.look.fieldStroke : "transparent"

        Glyph {
            anchors.centerIn: parent
            size: parent.width
            name: box.checkState === Qt.Checked ? "check"
                : box.checkState === Qt.PartiallyChecked ? "dash" : ""
            color: box.look ? box.look.accentText : "white"
            visible: box.on
        }
    }

    FocusRing {
        shapeRadius: box.radius
        ringColor: box.look ? box.look.keyboardFocusIndicator : "transparent"
        shown: box.focusShown
    }
}
