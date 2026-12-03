// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Text fields" (developer.apple.com/design/human-interface-guidelines/text-fields), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
// The plate of a text field or text area: tertiarySystemFill, rounded 10,
// 36 points tall. A keyboard focus shows the tint ring.
import QtQuick
import QtQuick.Controls.iOS.impl

Rectangle {
    id: plate

    property bool visualFocus: false

    implicitWidth: 200
    implicitHeight: IOSStyle.fieldHeight
    radius: IOSStyle.fieldRadius
    color: IOSStyle.tertiarySystemFill
    opacity: enabled ? 1 : IOSStyle.disabledOpacity

    FocusRing {
        cornerRadius: plate.radius
        shown: plate.visualFocus
    }
}
