// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Sheets" (developer.apple.com/design/human-interface-guidelines/sheets), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// The grabber at the top of a card sheet: 36 by 5 points in tertiaryLabel.
import QtQuick
import QtQuick.Controls.iOS.impl

Rectangle {
    implicitWidth: 36
    implicitHeight: 5
    radius: height / 2
    color: IOSStyle.tertiaryLabel
}
