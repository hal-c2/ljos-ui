// Ljós's own style (docs/DIALECT.md §4.16): the title of a menu of a bar,
// flat until the pointer is over it, the keyboard is on it or its menu is
// open (`highlighted`), then on the accent's surface; with the keys, a
// ring of the focus colour too.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

T.MenuBarItem {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: Theme.spacingSmall
    leftPadding: Theme.spacing
    rightPadding: Theme.spacing
    spacing: Theme.spacing
    font.pixelSize: Theme.fontSize
    font.weight: Font.Medium
    opacity: enabled ? 1 : 0.64

    icon.width: Theme.iconSize
    icon.height: Theme.iconSize
    icon.color: Theme.text

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: Qt.AlignLeft | Qt.AlignVCenter
            icon: control.icon
            text: control.text
            font: control.font
            color: Theme.text
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: Theme.controlHeight
            implicitHeight: Theme.controlHeight
            radius: Theme.radius
            color: control.highlighted || control.hovered ? Theme.accentSurface : "transparent"
            // Where the keys are: the bar has the keyboard and this is its
            // item, its menu shut.
            readonly property bool keyed: control.highlighted && control.menuBar !== null
                                          && control.menuBar.activeFocus
                                          && (control.menu === null || !control.menu.visible)
            border.width: keyed ? 2 : 0
            border.color: Theme.focus
        }
    }
}
