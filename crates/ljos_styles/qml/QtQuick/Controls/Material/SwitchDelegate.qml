// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-switchdelegate.html and Material 3's
// https://m3.material.io/components/switch/specs. An ItemDelegate's row (48 tall, padding 16, spacing 16, same tints)
// with the SwitchIndicator of QtQuick.Controls.Material.impl at the far end:
// the right, or the left when mirrored.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.SwitchDelegate {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 16
    verticalPadding: 8
    spacing: 16

    hoverEnabled: true

    icon.width: 24
    icon.height: 24

    // At the far end of the row. The part is laid out as the control's
    // own indicator is; its press point is in its own coordinates.
    indicator: Component {
        SwitchIndicator {
            x: control.mirrored ? control.leftPadding : control.width - width - control.rightPadding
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
            pressed: control.pressed
            pressX: control.pressX - x
            pressY: control.pressY - y
        }
    }

    // The text keeps clear of the indicator at the far end.
    contentItem: Component {
        IconLabel {
            readonly property real gap: control.indicator ? control.indicator.width + control.spacing : 0
            leftPadding: control.mirrored ? gap : 0
            rightPadding: control.mirrored ? 0 : gap
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: control.display === IconLabel.IconOnly
                       || control.display === IconLabel.TextUnderIcon ? Qt.AlignCenter
                                                                      : Qt.AlignLeft
            text: control.text
            font: control.font
            color: control.enabled ? control.Material.foreground : control.Material.hintTextColor
        }
    }

    // A tint of the theme's text colour, as measured: faint when the row is
    // current, fainter while it is pressed, none otherwise. A hovered or
    // keyboard-focused row adds M3's state layer, and a press spreads a
    // ripple from where it landed.
    background: Component {
        Rectangle {
            readonly property bool dark: control.Material.theme === Material.Dark
            implicitHeight: control.Material.delegateHeight
            color: control.highlighted ? (dark ? "#1effffff" : "#1e000000")
                 : control.down ? (dark ? "#1fffffff" : "#10000000")
                 : "transparent"

            StateLayer {
                anchors.fill: parent
                ink: M3.onSurface(parent.dark)
                hovered: control.hovered
                focused: control.visualFocus
            }

            // The tint above is the press layer; the ripple adds only its
            // spreading, so it is fainter than M3's 0.10.
            Ripple {
                anchors.fill: parent
                ink: M3.onSurface(parent.dark)
                peakOpacity: 0.06
                pressed: control.pressed
                pressX: control.pressX
                pressY: control.pressY
            }
        }
    }
}
