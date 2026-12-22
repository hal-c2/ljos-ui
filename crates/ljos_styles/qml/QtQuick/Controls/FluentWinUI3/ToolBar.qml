// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's ToolBar
// page, and Microsoft's public WinUI 3 design documentation of command
// bars and layers (learn.microsoft.com/windows/apps/design/controls/
// command-bar, .../style/layering-and-elevation): a 48 px bar on the layer
// fill, with a 1 px divider along the edge that faces the page: the bottom
// one of a header, the top one of a footer.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.ToolBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Qt 6.11: a bar has a padding for each side of its own, so `padding` and
    // its two halves do nothing; `leftPadding` and the others do.
    leftPadding: 8
    rightPadding: 8
    topPadding: 0
    bottomPadding: 0
    spacing: 4

    background: Component {
        Rectangle {
            readonly property var theme: Tokens.of(host.palette)
            implicitHeight: 48
            color: theme.layerFill

            Rectangle {
                width: parent.width
                height: 1
                y: host.position === T.ToolBar.Footer ? 0 : parent.height - 1
                color: parent.theme.dividerStroke
            }
        }
    }
}
