// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' MenuBarItem after Apple's Human Interface Guidelines, "Buttons". DECISION: a plain text button in the tint, a tinted wash where highlighted, hovered or its menu is open, and a focus ring from the keys.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.MenuBarItem {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: IOSTheme.spacingSmall
    leftPadding: IOSTheme.spacing
    rightPadding: IOSTheme.spacing
    spacing: IOSTheme.spacing
    font.pixelSize: IOSTheme.fontSize
    opacity: enabled ? 1 : IOSTheme.disabledOpacity

    icon.width: IOSTheme.iconSize
    icon.height: IOSTheme.iconSize
    icon.color: IOSTheme.tint

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: Qt.AlignLeft | Qt.AlignVCenter
            icon: control.icon
            text: control.text
            font: control.font
            color: IOSTheme.tint
        }
    }

    background: Component {
        Item {
            implicitWidth: IOSTheme.controlHeight
            implicitHeight: IOSTheme.controlHeight

            Rectangle {
                width: parent.width
                height: parent.height
                radius: IOSTheme.radius
                color: control.highlighted || control.hovered || control.down
                       ? IOSTheme.tintedFill : "transparent"
            }
            FocusRing {
                cornerRadius: IOSTheme.radius
                tint: IOSTheme.tint
                shown: control.highlighted && control.menuBar !== null
                       && control.menuBar.activeFocus
                       && (control.menu === null || !control.menu.visible)
            }
        }
    }
}
