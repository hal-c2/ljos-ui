// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the ScrollView page on doc.qt.io and Microsoft's scroll bar guidelines
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-scroll-bars).
// A view with this style's classic scroll bars, 17 pixels thick, along its
// right and bottom edges.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.ScrollView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // DECISION: the bars lie over the view's edge, as Basic's do, and
    // do not make room for themselves; a vertical bar stops short of
    // the horizontal one so they do not cross at the corner.
    ScrollBar.vertical: ScrollBar {
        id: down
        parent: control
        x: control.mirrored ? 0 : control.width - width
        y: control.topPadding
        height: control.availableHeight - (across.visible ? across.height : 0)
        active: across.active
    }

    ScrollBar.horizontal: ScrollBar {
        id: across
        parent: control
        x: control.leftPadding
        y: control.height - height
        width: control.availableWidth - (down.visible ? down.width : 0)
        active: down.active
    }
}
