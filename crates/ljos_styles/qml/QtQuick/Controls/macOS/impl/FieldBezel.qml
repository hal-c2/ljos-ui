// The macOS style of Ljós (CLEAN_ROOM.md): the bezel of a text field, a
// text area or the field of a spin box or editable combo box, after
// Apple's Human Interface Guidelines ("Text fields", "Focus and
// selection") and the screenshots of
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// The control background in a hairline edge, slightly darker along the
// top so it reads as set into the window; with the keyboard in it, the
// focus ring round it (a text field shows its ring whenever it has the
// focus, not only from the keyboard, as on macOS).
import QtQuick
import QtQuick.Controls.macOS.impl

Item {
    id: field

    property var look
    property real radius: 6
    property bool focusShown: false
    property bool dimmed: false

    implicitWidth: 120
    implicitHeight: 22

    Rectangle {
        anchors.fill: parent
        radius: field.radius
        color: field.look ? field.look.controlBackground : "transparent"
        border.width: 0.5
        border.color: field.look ? field.look.fieldStroke : "transparent"
        opacity: field.dimmed ? 0.5 : 1

        Rectangle {
            x: field.radius
            y: 0.5
            width: parent.width - 2 * field.radius
            height: 0.5
            color: field.look ? field.look.fieldStroke : "transparent"
        }
    }

    FocusRing {
        shapeRadius: field.radius
        ringColor: field.look ? field.look.keyboardFocusIndicator : "transparent"
        shown: field.focusShown
    }
}
