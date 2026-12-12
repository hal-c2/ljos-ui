// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-toolbutton.html and Material
// 3's icon button specs (https://m3.material.io/components/icon-buttons/specs).
//
// No container: the icon or label in the foreground colour, a state layer
// the shape of the button (a circle for an icon) and the press ripple.
// A checked or highlighted one is in the accent.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.ToolButton {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    topInset: 6
    bottomInset: 6
    padding: 12
    horizontalPadding: text === "" ? 8 : 16
    spacing: 8

    icon.width: 24
    icon.height: 24

    readonly property bool __selected: checked || highlighted
    readonly property color __ink: !enabled ? control.Material.hintTextColor
        : __selected ? control.Material.accent
        : control.Material.foreground

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            text: control.text
            font: control.font
            color: control.__ink
        }
    }

    background: Component {
        Item {
            implicitWidth: 40
            implicitHeight: 40

            StateLayer {
                width: parent.width
                height: parent.height
                radius: M3.radiusOr(control.Material.roundedScale, 255, height)
                ink: control.__selected ? control.Material.accent : control.Material.foreground
                hovered: control.enabled && control.hovered
                focused: control.enabled && control.visualFocus
            }
            Ripple {
                width: parent.width
                height: parent.height
                clipRadius: M3.radiusOr(control.Material.roundedScale, 255, height)
                ink: control.__selected ? control.Material.accent : control.Material.foreground
                pressed: control.enabled && control.down
                pressX: control.pressX
                pressY: control.pressY
                peakOpacity: M3.pressOpacity
            }
        }
    }
}
