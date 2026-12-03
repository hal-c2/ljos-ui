// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's GroupBox
// page, and Microsoft's public WinUI 3 design documentation of cards and
// typography (learn.microsoft.com/windows/apps/design/style/color,
// …/design/style/typography): a card like Frame's under a 14 px semibold
// title ("body strong").
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.GroupBox {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitLabelWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: 8
    padding: 12
    // The title sits above the card and pushes the content down.
    topPadding: padding + (implicitLabelWidth > 0 ? implicitLabelHeight + spacing : 0)

    label: Component {
        Text {
            readonly property var theme: Tokens.of(host.palette)

            x: host.leftPadding
            width: host.availableWidth
            text: host.title
            font.family: host.font.family
            font.pixelSize: theme.bodySize
            font.weight: Font.DemiBold
            color: host.enabled ? theme.textPrimary : theme.textDisabled
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
        }
    }

    background: Component {
        Rectangle {
            readonly property var theme: Tokens.of(host.palette)

            y: host.topPadding - host.bottomPadding
            height: host.height - host.topPadding + host.bottomPadding
            radius: theme.overlayCornerRadius
            color: theme.cardBackground
            border.width: 1
            border.color: theme.cardStroke
        }
    }
}
