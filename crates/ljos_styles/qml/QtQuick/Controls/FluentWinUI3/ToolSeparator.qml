// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md). Sources: the style's
// page (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// ToolSeparator page, and Microsoft's public WinUI 3 design documentation
// of command bars (learn.microsoft.com/windows/apps/design/controls/
// command-bar): a 1 px divider, 16 px long, with 4 px of room on each side
// of it.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.ToolSeparator {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: vertical ? 4 : 0
    verticalPadding: vertical ? 0 : 4

    contentItem: Component {
        Rectangle {
            readonly property var theme: Tokens.of(host.palette)
            implicitWidth: host.vertical ? 1 : 16
            implicitHeight: host.vertical ? 16 : 1
            color: theme.dividerStroke
        }
    }
}
