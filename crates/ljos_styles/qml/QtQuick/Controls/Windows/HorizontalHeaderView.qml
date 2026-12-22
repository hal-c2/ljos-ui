// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the HorizontalHeaderView page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout (CLEAN_ROOM.md).
// No look of its own in the Windows style: Basic's structure.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

// As long as the view it heads, as deep as its sections.
T.HorizontalHeaderView {
    id: control

    implicitWidth: syncView ? syncView.width : 0
    // A view of no size makes no section, and so would never have one.
    implicitHeight: Math.max(1, contentHeight)

    delegate: HorizontalHeaderViewDelegate {}
}
