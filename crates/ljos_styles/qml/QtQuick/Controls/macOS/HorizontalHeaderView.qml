// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Lists and tables").
//
// The horizontal header of a table: its cells in a row of the style's header
// delegate.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.HorizontalHeaderView {
    id: control

    implicitWidth: syncView ? syncView.width : 0
    // A view of no size makes no section, and so would never have one.
    implicitHeight: Math.max(1, contentHeight)

    delegate: HorizontalHeaderViewDelegate {}
}
