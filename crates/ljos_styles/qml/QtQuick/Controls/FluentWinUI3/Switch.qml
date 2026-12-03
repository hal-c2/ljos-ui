// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's Switch
// page, and Microsoft's public WinUI 3 design documentation of toggle
// switches (learn.microsoft.com/windows/apps/design/controls/toggles): a
// 40 x 20 px pill whose knob grows under the pointer and stretches while
// held down, 12 px from its text.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.Switch {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 6
    spacing: 12

    indicator: Component {
        SwitchIndicator {
            x: host.text ? (host.mirrored ? host.width - width - host.rightPadding : host.leftPadding)
                         : host.leftPadding + (host.availableWidth - width) / 2
            y: host.topPadding + (host.availableHeight - height) / 2
            control: host

            FocusFrame {
                control: host
                theme: parent.theme
                radius: parent.radius
            }
        }
    }

    contentItem: Component {
        Item {
            property alias text: label.text
            property alias font: label.font
            property alias color: label.color

            implicitWidth: label.implicitWidth + label.gap
            implicitHeight: label.implicitHeight

            Text {
                id: label
                readonly property var theme: Tokens.of(host.palette)
                readonly property real gap: host.indicator ? host.indicator.width + host.spacing : 0
                x: host.mirrored ? 0 : gap
                width: parent.width - gap
                height: parent.height
                text: host.text
                font: host.font
                color: host.enabled ? theme.textPrimary : theme.textDisabled
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
                visible: host.text.length > 0
            }
        }
    }
}
