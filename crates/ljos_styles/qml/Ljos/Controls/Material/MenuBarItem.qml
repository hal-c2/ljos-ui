// Ljós's dialect in Material 3: the API of crates/ljos_controls/qml/Ljos/
// Controls/MenuBarItem.qml, drawn as a text-like item with state layers.
// Sources: m3.material.io/foundations/interaction/states/state-layers
// (hover .08, focus .10, pressed .10), components/menus/specs (label
// large, onSurface).
//
// DECISION: `highlighted` (the pointer or keys are on it, or its menu is
// open) is drawn at the press level (.10), hover at .08, as the spec says
// for the open item; the focus ring shows only where the keys are (the
// bar has the keyboard and this item's menu is shut).
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Controls.Material.impl

T.MenuBarItem {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    leftPadding: MaterialTheme.spacing + MaterialTheme.spacingSmall
    rightPadding: leftPadding
    spacing: MaterialTheme.spacing
    opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity
    font.pixelSize: MaterialTheme.labelLarge
    font.weight: MaterialTheme.weightMedium

    icon.width: MaterialTheme.iconSizeSmall
    icon.height: MaterialTheme.iconSizeSmall
    icon.color: MaterialTheme.onSurface

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: Qt.AlignLeft | Qt.AlignVCenter
            icon: control.icon
            text: control.text
            font: control.font
            color: MaterialTheme.onSurface
        }
    }

    background: Component {
        Item {
            id: bg
            implicitWidth: MaterialTheme.buttonHeight
            implicitHeight: MaterialTheme.buttonHeight
            // Where the keys are: the bar has the keyboard and this is its
            // item, its menu shut.
            readonly property bool keyed: control.highlighted && control.menuBar !== null
                                          && control.menuBar.activeFocus
                                          && (control.menu === null || !control.menu.visible)

            Rectangle {
                id: shape
                width: bg.width
                height: bg.height
                radius: MaterialTheme.full(height)
                color: "transparent"
            }
            StateLayer {
                width: bg.width
                height: bg.height
                radius: shape.radius
                ink: MaterialTheme.onSurface
                hovered: control.hovered
                focused: bg.keyed
                pressed: control.highlighted || control.down
            }
            FocusRing {
                target: shape
                targetRadius: shape.radius
                shown: bg.keyed
            }
        }
    }
}
