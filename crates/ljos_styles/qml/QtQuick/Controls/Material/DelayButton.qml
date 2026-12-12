// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-delaybutton.html and Material
// 3's filled button (https://m3.material.io/components/buttons/specs).
//
// A filled button whose progress fills the container from its start edge
// in the accent. The label turns to the on-accent colour once the fill
// has passed the middle. The fill is the control's function (how long is
// left to hold), so reduced motion leaves it: it still runs for `delay`.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.DelayButton {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    topInset: 6
    bottomInset: 6
    topPadding: 14
    bottomPadding: 14
    leftPadding: 24
    rightPadding: 24
    spacing: 8

    icon.width: 18
    icon.height: 18

    // Filling while held takes the rest of `delay`; letting go drains it
    // faster, as the documentation's own example does.
    transition: Transition {
        NumberAnimation {
            duration: control.delay * (control.down ? 1.0 - control.progress : 0.3 * control.progress)
            from: control.progress
            to: control.down ? 1.0 : 0.0
        }
    }

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            text: control.text
            font: control.font
            color: !control.enabled ? control.Material.hintTextColor
                   : control.progress > 0.5 ? M3.on(control.Material.accent)
                   : control.Material.foreground
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 64
            implicitHeight: control.Material.buttonHeight
            radius: M3.radiusOr(control.Material.roundedScale, 255, height)
            color: control.Material.buttonColor(
                control.Material.theme,
                control.Material.background,
                control.Material.accent,
                control.enabled,
                false,
                false,
                false
            )

            ElevationShadow {
                z: -1
                width: parent.width
                height: parent.height
                radius: parent.radius
                dark: control.Material.theme === Material.Dark
                elevation: control.enabled ? 1 : 0
            }

            // The fill, from the start edge.
            Rectangle {
                x: control.mirrored ? parent.width - width : 0
                width: control.progress * parent.width
                height: parent.height
                radius: parent.radius
                color: control.enabled ? control.Material.accent : M3.disabledContainer(control.Material.theme === Material.Dark)
            }

            StateLayer {
                width: parent.width
                height: parent.height
                radius: parent.radius
                ink: control.Material.foreground
                hovered: control.enabled && control.hovered
                focused: control.enabled && control.visualFocus
            }
            Ripple {
                width: parent.width
                height: parent.height
                clipRadius: parent.radius
                ink: control.Material.foreground
                pressed: control.enabled && control.down
                pressX: control.pressX
                pressY: control.pressY
            }
        }
    }
}
