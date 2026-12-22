// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Lists and tables"), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// As long as the view it heads, as deep as its sections.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS

T.HorizontalHeaderView {
    id: host

    implicitWidth: syncView ? syncView.width : 0
    // A view of no size makes no section, and so would never have one.
    implicitHeight: Math.max(1, contentHeight)

    delegate: HorizontalHeaderViewDelegate {}
}
