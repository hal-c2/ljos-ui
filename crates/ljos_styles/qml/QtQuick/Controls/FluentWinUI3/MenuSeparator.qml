// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md). Sources: the style's
// page (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// MenuSeparator page, and Microsoft's public WinUI 3 design documentation
// of menu flyouts (learn.microsoft.com/windows/apps/design/controls/
// menus): a 1 px divider across the whole menu, 4 px above and below.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.MenuSeparator {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: 0
    verticalPadding: 4

    contentItem: Component {
        Rectangle {
            readonly property var theme: Tokens.of(host.palette)
            // No width of its own: the menu is as wide as its items say.
            implicitWidth: 0
            implicitHeight: 1
            color: theme.dividerStroke
        }
    }
}
