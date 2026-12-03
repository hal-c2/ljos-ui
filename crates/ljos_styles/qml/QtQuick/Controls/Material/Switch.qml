// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-switch.html and Material 3's
// https://m3.material.io/components/switch/specs. A track 52 by 32 with a
// round handle, 16 across off, 24 on, 28 while pressed, that glides in
// 200 ms (at once under reduced motion). The measures and colours are the
// ones material-switch.feature reads off a running Qt; the track and handle
// are QtQuick.Controls.Material.impl's SwitchIndicator.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

T.Switch {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    // The indicator has no implicit size: the text and the padding make
    // the height, and a switch is never shorter than its track.
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding, 32)

    padding: 8
    spacing: 8

    hoverEnabled: true

    indicator: Component {
        SwitchIndicator {
            x: control.text ? (control.mirrored ? control.width - width - control.rightPadding : control.leftPadding)
                            : control.leftPadding + (control.availableWidth - width) / 2
            y: control.topPadding + (control.availableHeight - height) / 2
            checked: control.checked
            down: control.down
            // At rest the handle is where `checked` puts it, which is settled when
            // the part is made; `visualPosition` is followed only under a drag.
            position: control.down ? control.visualPosition
                    : control.checked !== control.mirrored ? 1 : 0
            dark: control.Material.theme === Material.Dark
            accent: control.Material.accent
            surface: control.Material.background
            active: control.enabled
            hovered: control.hovered
            focused: control.visualFocus
        }
    }

    contentItem: Component {
        Item {
            property alias text: label.text
            property alias font: label.font
            property alias color: label.color

            implicitWidth: label.implicitWidth + (control.indicator ? control.indicator.width + control.spacing : 0)
            implicitHeight: label.implicitHeight

            Text {
                id: label
                x: control.indicator && !control.mirrored ? control.indicator.width + control.spacing : 0
                width: parent.width - (control.indicator ? control.indicator.width + control.spacing : 0)
                height: parent.height
                text: control.text
                font: control.font
                color: control.Material.foreground
                verticalAlignment: Text.AlignVCenter
                visible: control.text.length > 0
            }
        }
    }
}
