// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md). Sources: the style's
// page (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// MenuBar page, and Microsoft's public WinUI 3 design documentation of
// menu bars (learn.microsoft.com/windows/apps/design/controls/menus): a
// 40 px bar with no fill of its own, holding 32 px items with 4 px around
// them.
import QtQuick
import QtQuick.Templates as T

T.MenuBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: 4
    spacing: 0

    delegate: MenuBarItem {}

    contentItem: Component {
        Row {
            spacing: host.spacing
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: 40
            color: "transparent"
        }
    }
}
