// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md). Sources: the style's
// page (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// ScrollView page and Microsoft's public WinUI 3 design documentation of
// scroll viewers (learn.microsoft.com/windows/apps/design/controls/
// scroll-controls): the view is Basic's, with this style's ScrollBars,
// which the module's own ScrollBar.qml gives.
import QtQuick
import QtQuick.Templates as T

T.ScrollView {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Each bar shows while the other does: the pointer on one says the
    // view is being scrolled.
    ScrollBar.vertical: ScrollBar {
        id: down
        parent: host
        x: host.mirrored ? 0 : host.width - width
        y: host.topPadding
        height: host.availableHeight
        active: across.active
    }

    ScrollBar.horizontal: ScrollBar {
        id: across
        parent: host
        x: host.leftPadding
        y: host.height - height
        width: host.availableWidth
        active: down.active
    }
}
