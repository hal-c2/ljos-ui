// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-menubaritem.html and Material
// 3's menu specs (https://m3.material.io/components/menus/specs).
//
// A text button on the bar: the label in the foreground colour, a state
// layer over it; highlighted (the pointer is over it, or its menu is
// open) takes the layer at the hover level.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.MenuBarItem {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 12
    verticalPadding: 8
    spacing: 8

    icon.width: 24
    icon.height: 24

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: Qt.AlignLeft
            text: control.text
            font: control.font
            color: control.enabled ? control.Material.foreground : control.Material.hintTextColor
        }
    }

    background: Component {
        Item {
            implicitWidth: 40
            implicitHeight: control.Material.delegateHeight

            StateLayer {
                width: parent.width
                height: parent.height
                ink: control.Material.foreground
                hovered: control.enabled && (control.hovered || control.highlighted)
                focused: control.enabled && control.visualFocus
            }
            Ripple {
                width: parent.width
                height: parent.height
                ink: control.Material.foreground
                pressed: control.enabled && control.down
                pressX: control.pressX
                pressY: control.pressY
            }
        }
    }
}
