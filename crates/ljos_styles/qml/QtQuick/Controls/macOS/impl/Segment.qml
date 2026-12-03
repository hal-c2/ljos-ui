// The macOS style of Ljós (CLEAN_ROOM.md): one segment of a segmented
// control, which is how macOS draws a tab bar's tabs, after Apple's Human
// Interface Guidelines ("Segmented controls", "Tab views") and the
// screenshots of https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// The strip is a well; the selected segment is a raised plate on it (the
// control colour with a shadow), and the others are bare, parted by thin
// separators that hide beside the selected one.
//
// With Liquid Glass on (macOS 26; docs/research/liquid-glass.md §5) the
// selected segment's plate is a small piece of glass instead.
import QtQuick
import QtQuick.Controls.macOS.impl
import Ljos.Controls.LiquidGlass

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
    property bool glass: look ? look.glass === true : false
    // Where a press is, for the glass's light.
    property real pressX: width / 2
    property real pressY: height / 2

    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: segment.radius - 1
        visible: (segment.selected && !segment.glass) || (segment.down && !segment.selected)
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

    Glass {
        anchors.fill: parent
        anchors.margins: 1
        visible: segment.glass && segment.selected
        size: LiquidGlass.small
        schemeDark: segment.look ? segment.look.dark === true : false
        highContrast: segment.look ? segment.look.glassContrast === true : false
        borders: segment.look ? segment.look.glassBorders === true : false
        reducedMotion: Aqua.reducedMotion
        glassLook: segment.look && segment.look.glassLook !== undefined ? segment.look.glassLook
                                                                         : LiquidGlass.clearLook
        interactive: true
        pressed: segment.down
        pressX: segment.pressX - 1
        pressY: segment.pressY - 1
        radius: segment.radius - 1
    }

    FocusRing {
        shapeRadius: segment.radius
        ringColor: segment.look ? segment.look.keyboardFocusIndicator : "transparent"
        shown: segment.focusShown
    }
}
