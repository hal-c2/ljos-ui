// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Lists and tables"), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// As tall as the view it heads, as wide as its sections.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS

T.VerticalHeaderView {
    id: host

    // A view of no size makes no section, and so would never have one.
    implicitWidth: Math.max(1, contentWidth)
    implicitHeight: syncView ? syncView.height : 0

    delegate: VerticalHeaderViewDelegate {}
}
