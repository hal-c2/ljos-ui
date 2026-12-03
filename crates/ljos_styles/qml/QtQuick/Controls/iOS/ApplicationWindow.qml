// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Layout" and "Lists and tables" (developer.apple.com/design/human-interface-guidelines/layout), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// DECISION: the window is systemGroupedBackground and its text 17 points.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.ApplicationWindow {
    id: window

    color: IOSStyle.systemGroupedBackground
    font.pixelSize: IOSStyle.bodySize
}
