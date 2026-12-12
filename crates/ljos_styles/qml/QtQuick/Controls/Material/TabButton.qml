// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-tabbutton.html and Material
// 3's primary tabs specs (https://m3.material.io/components/tabs/specs).
//
// The label is in the accent when it is the current tab, else in the
// secondary text colour. DECISION: the 3 px indicator, with a full radius,
// is drawn by the button itself along the bottom, as wide as its content.
// A state layer and a ripple light the whole tab.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.TabButton {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 12
    horizontalPadding: 16
    spacing: 8

    icon.width: 24
    icon.height: 24

    readonly property color __ink: !enabled ? control.Material.hintTextColor
        : checked ? control.Material.accent
        : control.Material.secondaryTextColor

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
            implicitWidth: 90
            implicitHeight: 48

            StateLayer {
                width: parent.width
                height: parent.height
                ink: control.checked ? control.Material.accent : control.Material.foreground
                hovered: control.enabled && control.hovered
                focused: control.enabled && control.visualFocus
            }
            Ripple {
                width: parent.width
                height: parent.height
                ink: control.checked ? control.Material.accent : control.Material.foreground
                pressed: control.enabled && control.down
                pressX: control.pressX
                pressY: control.pressY
            }

            // The indicator, under the content of the current tab.
            Rectangle {
                visible: control.checked
                x: control.leftPadding + (control.availableWidth - width) / 2
                y: parent.height - height
                width: Math.min(control.availableWidth, control.implicitContentWidth)
                height: 3
                radius: height / 2
                color: control.Material.accent
            }
        }
    }
}
