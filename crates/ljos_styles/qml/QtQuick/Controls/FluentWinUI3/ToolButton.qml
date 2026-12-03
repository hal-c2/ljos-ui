// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// ToolButton page, and Microsoft's public WinUI 3 design documentation of
// command bars and buttons (learn.microsoft.com/windows/apps/design/
// controls/command-bar): a subtle button, no plate until the pointer is
// over it; checked or highlighted, the accent plate.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.ToolButton {
    id: host

    readonly property bool accented: host.highlighted || host.checked

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    leftPadding: 8
    rightPadding: 8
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
            color: host.accented ? (host.enabled ? theme.textOnAccentPrimary : theme.textOnAccentDisabled)
                 : !host.enabled ? theme.textDisabled
                 : host.down ? theme.textSecondary : theme.textPrimary
        }
    }

    background: Component {
        ControlBackground {
            implicitWidth: 32
            implicitHeight: 32
            control: host
            accent: host.accented
            subtle: !host.accented

            FocusFrame {
                control: host
                theme: parent.theme
            }
        }
    }
}
