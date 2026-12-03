// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// TabButton page, and Microsoft's public WinUI 3 design documentation of
// the selector bar (learn.microsoft.com/windows/apps/design/controls/
// selector-bar): a 32 px subtle item, 12 px of padding on each side, body
// text in the secondary colour and the primary one when selected, with a
// 16 x 3 px accent pill under the selected one.
// DECISION (by the style's lead): the selector bar's form, not the
// classic tab strip with a folder's outline.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.TabButton {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    leftPadding: 12
    rightPadding: 12
    topPadding: 5
    bottomPadding: 6
    spacing: 8

    icon.width: 16
    icon.height: 16

    contentItem: Component {
        IconLabel {
            readonly property var theme: Tokens.of(host.palette)
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            icon: host.icon
            text: host.text
            font: host.font
            color: !host.enabled ? theme.textDisabled
                 : host.checked ? theme.textPrimary : theme.textSecondary
        }
    }

    background: Component {
        SubtleBackground {
            implicitWidth: 32
            implicitHeight: 32
            control: host

            Rectangle {
                x: (parent.width - width) / 2
                y: parent.height - height
                width: 16
                height: 3
                radius: 1.5
                color: host.enabled ? parent.theme.accentDefault : parent.theme.accentDisabled
                visible: host.checked
            }

            FocusFrame {
                control: host
                theme: parent.theme
            }
        }
    }
}
