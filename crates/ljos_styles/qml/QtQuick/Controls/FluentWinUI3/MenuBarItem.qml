// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// MenuBarItem page, and Microsoft's public WinUI 3 design documentation of
// menu bars (learn.microsoft.com/windows/apps/design/controls/menus): a
// subtle 32 px plate, 12 px of padding on each side, body text.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.MenuBarItem {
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
            alignment: Qt.AlignLeft
            icon: host.icon
            text: host.text
            font: host.font
            color: host.enabled ? theme.textPrimary : theme.textDisabled
        }
    }

    // Highlighted is the item under the pointer or the one whose menu is
    // open: the plate stays while the menu does.
    background: Component {
        SubtleBackground {
            implicitWidth: 40
            implicitHeight: 32
            control: host
            highlighted: host.highlighted

            FocusFrame {
                control: host
                theme: parent.theme
            }
        }
    }
}
