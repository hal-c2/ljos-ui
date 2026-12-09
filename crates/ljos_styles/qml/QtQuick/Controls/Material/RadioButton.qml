// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-radiobutton.html and Material
// 3's https://m3.material.io/components/radio-button/specs. A ring 20 across
// with a dot 10 across in it while checked, a state layer circle of 40 and a
// ripple; the measures are the ones material-radio-button.feature reads off
// a running Qt. The ring and its dot (the indicator's first child) are
// QtQuick.Controls.Material.impl's RadioIndicator.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.RadioButton {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 8
    verticalPadding: 14
    spacing: 8

    hoverEnabled: true

    indicator: Component {
        RadioIndicator {
            x: control.text ? (control.mirrored ? control.width - width - control.rightPadding : control.leftPadding)
                            : control.leftPadding + (control.availableWidth - width) / 2
            y: control.topPadding + (control.availableHeight - height) / 2
            checked: control.checked
            accent: control.Material.accent
            offColor: control.Material.secondaryTextColor
            disabledColor: control.Material.hintTextColor
            ink: M3.onSurface(control.Material.theme === Material.Dark)
            active: control.enabled
            hovered: control.hovered
            focused: control.visualFocus
            pressed: control.pressed
            pressX: control.pressX - x
            pressY: control.pressY - y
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
                color: control.enabled ? control.Material.foreground : control.Material.hintTextColor
                verticalAlignment: Text.AlignVCenter
                visible: control.text.length > 0
            }
        }
    }
}
