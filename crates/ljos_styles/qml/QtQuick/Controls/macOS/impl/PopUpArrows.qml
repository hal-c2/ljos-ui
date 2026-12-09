// The macOS style of Ljós (CLEAN_ROOM.md): the end of a pop-up button (a
// combo box), after Apple's Human Interface Guidelines ("Pop-up buttons",
// "Pull-down buttons", "Combo boxes") and the screenshots of
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// A small rounded square in the accent at the trailing end of the
// button, holding a pair of chevrons (a pop-up button, which picks one
// of a list) or a single one pointing down (a pull-down button, or an
// editable combo box).
//
// With `glass` (macOS 26's pop-up button on its plate) the pair is the
// one macOS 27 draws (PR #942, round 5, at 2x): 7 by 10.5 with a 1.5
// stroke at 16, in the colour of the button's text, as dark as it.
import QtQuick
import QtQuick.Controls.macOS.impl

Item {
    id: arrows

    property var look
    // A single chevron down instead of the pair.
    property bool pullDown: false
    property bool down: false
    // Drawn on the accent; borderless, just the chevrons in the label colour.
    property bool filled: true
    // macOS 26's glass pop-up button: its own chevrons, in the text's colour.
    property bool glass: false
    property real radius: 4

    implicitWidth: 16
    implicitHeight: 16

    Rectangle {
        anchors.fill: parent
        radius: arrows.radius
        visible: arrows.filled
        color: !arrows.look ? "transparent"
             : arrows.down ? arrows.look.accentPressed : arrows.look.accent
    }

    Glyph {
        objectName: "popUpChevrons"
        anchors.centerIn: parent
        size: parent.width
        name: arrows.pullDown ? "chevron-down"
            : arrows.glass ? "chevrons-up-down-glass" : "chevrons-up-down"
        color: !arrows.look ? "black"
             : arrows.filled ? arrows.look.accentText
             : arrows.glass ? arrows.look.controlText : arrows.look.secondaryLabel
    }
}
