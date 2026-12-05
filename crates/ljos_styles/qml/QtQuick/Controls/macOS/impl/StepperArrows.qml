// The macOS style of Ljós (CLEAN_ROOM.md): a stepper, the pair of arrows a
// spin box has beside its field, after Apple's Human Interface Guidelines
// ("Steppers") and the screenshots of
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// A narrow upright plate, a push button's bezel, split across its middle:
// the top half steps up, the bottom half down, each with a small chevron
// that darkens while its half is held down.
import QtQuick
import QtQuick.Controls.macOS.impl

Item {
    id: stepper

    property var look
    property bool upPressed: false
    property bool downPressed: false
    property bool upEnabled: true
    property bool downEnabled: true
    property bool dimmed: false
    property real radius: 5

    implicitWidth: 13
    implicitHeight: 22
    opacity: dimmed ? 0.5 : 1

    Bezel {
        anchors.fill: parent
        look: stepper.look
        radius: stepper.radius
        glass: false
    }

    // The half held down, darker.
    Rectangle {
        visible: stepper.upPressed || stepper.downPressed
        y: stepper.upPressed ? 0 : parent.height / 2
        width: parent.width
        height: parent.height / 2
        radius: stepper.radius
        color: stepper.look ? stepper.look.quaternaryLabel : "transparent"
    }

    Glyph {
        name: "chevron-up"
        size: Math.min(parent.width, parent.height / 2) + 2
        x: (parent.width - width) / 2
        y: parent.height / 2 - height + 2
        color: !stepper.look ? "black" : stepper.upEnabled ? stepper.look.controlText : stepper.look.disabledControlText
    }

    Glyph {
        name: "chevron-down"
        size: Math.min(parent.width, parent.height / 2) + 2
        x: (parent.width - width) / 2
        y: parent.height / 2 - 2
        color: !stepper.look ? "black" : stepper.downEnabled ? stepper.look.controlText : stepper.look.disabledControlText
    }
}
