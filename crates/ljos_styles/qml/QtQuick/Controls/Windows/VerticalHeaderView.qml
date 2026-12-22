// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the VerticalHeaderView page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout (CLEAN_ROOM.md).
// No look of its own in the Windows style: Basic's structure.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

// As tall as the view it heads, as wide as its sections.
T.VerticalHeaderView {
    id: control

    // A view of no size makes no section, and so would never have one.
    implicitWidth: Math.max(1, contentWidth)
    implicitHeight: syncView ? syncView.height : 0

    delegate: VerticalHeaderViewDelegate {}
}
