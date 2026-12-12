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
import Ljos.Controls.Fluent.impl

T.MenuBarItem {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: host.FluentLook.scheme.spacingSmall
    leftPadding: host.FluentLook.scheme.spacingLarge
    rightPadding: host.FluentLook.scheme.spacingLarge
    spacing: host.FluentLook.scheme.spacing
    font: host.FluentLook.scheme.bodyFont

    icon.width: host.FluentLook.scheme.iconSize
    icon.height: host.FluentLook.scheme.iconSize
    icon.color: host.enabled ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textDisabled

    contentItem: Component {
        IconLabel {
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            alignment: Qt.AlignLeft | Qt.AlignVCenter
            icon: host.icon
            text: host.text
            font: host.font
            color: host.enabled ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textDisabled
        }
    }

    background: Component {
        SubtleBackground {
            implicitWidth: host.FluentLook.scheme.controlHeight
            implicitHeight: host.FluentLook.scheme.controlHeight
            control: host
            theme: host.FluentLook.scheme.tokens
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
                theme: host.FluentLook.scheme.tokens
                visible: parent.keyed
            }
        }
    }
}
