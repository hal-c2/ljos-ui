// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' menu bar item, the title of a menu of a bar, drawn as a
// WinUI 3 menu bar's item. Sources: Microsoft's public WinUI 3 menu bar
// page (learn.microsoft.com/windows/apps/design/controls/menus#menu-bar)
// and colour documentation: a subtle 32 px plate, none until the pointer is
// over it, the keyboard is on it or its menu is open (`highlighted`), then
// SubtleFillColorSecondary, with 12 px of padding; with the keys, the focus
// frame too.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent

T.MenuBarItem {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: FluentTheme.spacingSmall
    leftPadding: FluentTheme.spacingLarge
    rightPadding: FluentTheme.spacingLarge
    spacing: FluentTheme.spacing
    font: FluentTheme.bodyFont

    icon.width: FluentTheme.iconSize
    icon.height: FluentTheme.iconSize
    icon.color: host.enabled ? FluentTheme.textPrimary : FluentTheme.textDisabled

    contentItem: Component {
        IconLabel {
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            alignment: Qt.AlignLeft | Qt.AlignVCenter
            icon: host.icon
            text: host.text
            font: host.font
            color: host.enabled ? FluentTheme.textPrimary : FluentTheme.textDisabled
        }
    }

    background: Component {
        SubtleBackground {
            implicitWidth: FluentTheme.controlHeight
            implicitHeight: FluentTheme.controlHeight
            control: host
            theme: FluentTheme.tokens
            highlighted: host.highlighted
            showPill: false

            // Where the keys are: the bar has the keyboard and this is its
            // item, its menu shut.
            readonly property bool keyed: host.highlighted && host.menuBar !== null
                                          && host.menuBar.activeFocus
                                          && (host.menu === null || !host.menu.visible)

            FocusFrame {
                objectName: "focusRing"
                control: host
                theme: FluentTheme.tokens
                visible: parent.keyed
            }
        }
    }
}
