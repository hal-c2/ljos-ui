// The macOS style of Ljós (CLEAN_ROOM.md): one segment of a segmented
// control, which is how macOS draws a tab bar's tabs, after Apple's Human
// Interface Guidelines ("Segmented controls", "Tab views") and the
// screenshots of https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// The strip is a well; the selected segment is a raised plate on it (the
// control colour with a shadow), and the others are bare, parted by thin
// separators that hide beside the selected one.
import QtQuick
import QtQuick.Controls.macOS.impl

Item {
    id: segment

    property var look
    property bool selected: false
    property bool down: false
    property bool focusShown: false
    property real radius: 5
    // Whether to draw the separator at its trailing end.
    property bool separatorAfter: true
    property bool mirrored: false

    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: segment.radius - 1
        visible: segment.selected || segment.down
        color: !segment.look ? "transparent"
             : segment.selected ? (segment.down ? segment.look.controlPressed : segment.look.control)
             : segment.look.quaternaryLabel
        border.width: segment.selected ? 0.5 : 0
        border.color: segment.look ? segment.look.bezelStroke : "transparent"
    }

    Rectangle {
        visible: segment.separatorAfter && !segment.selected
        x: segment.mirrored ? 0 : parent.width - 0.5
        y: parent.height * 0.25
        width: 1
        height: parent.height * 0.5
        color: segment.look ? segment.look.separator : "transparent"
    }

    FocusRing {
        shapeRadius: segment.radius
        ringColor: segment.look ? segment.look.keyboardFocusIndicator : "transparent"
        shown: segment.focusShown
    }
}
