// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' tool bar, with the same members, drawn as a WinUI 3 command
// bar. Sources: Microsoft's public command-bar page (learn.microsoft.com/
// windows/apps/design/controls/command-bar: 48 px tall), the colour page
// (the layer fill, the divider stroke) and this repository's Ljos.Controls
// ToolBar. The edge is on the side that meets the page: under a header,
// over a footer.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.ToolBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: host.FluentLook.scheme.spacingSmall
    leftPadding: host.FluentLook.scheme.spacing
    rightPadding: host.FluentLook.scheme.spacing
    spacing: host.FluentLook.scheme.spacingSmall

    background: Component {
        Rectangle {
            implicitHeight: 48
            color: host.FluentLook.scheme.layerFill

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 1
                y: host.position === T.ToolBar.Footer ? 0 : parent.height - 1
                color: host.FluentLook.scheme.dividerStroke
            }
        }
    }
}
