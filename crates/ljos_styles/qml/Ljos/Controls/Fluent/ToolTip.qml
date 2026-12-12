// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' tool tip, with the same members, drawn as a WinUI 3 tool
// tip. Sources: Microsoft's public tooltip page (learn.microsoft.com/
// windows/apps/design/controls/tooltips: 4 px corners, 12 px caption
// text, padding 8, 6, 8, 8), the colour page (the flyout fill and its
// surface stroke) and this repository's Ljos.Controls ToolTip.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.ToolTip {
    id: host

    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 3

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 6
    leftPadding: 8
    rightPadding: 8
    topPadding: 6
    bottomPadding: 8
    font: host.FluentLook.scheme.captionFont

    contentItem: Component {
        Text {
            text: host.text
            font: host.font
            wrapMode: Text.Wrap
            color: host.FluentLook.scheme.textPrimary
        }
    }

    background: Component {
        PopupBackground {
            acrylic: true
            theme: host.FluentLook.scheme.tokens
            radius: host.FluentLook.scheme.controlCornerRadius
            color: host.FluentLook.scheme.flyoutFill
            depth: 8
        }
    }
}
