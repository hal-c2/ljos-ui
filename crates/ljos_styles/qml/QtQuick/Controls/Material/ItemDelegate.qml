// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-itemdelegate.html and Material
// 3's https://m3.material.io/components/lists/specs. A row 48 tall, its text
// 16 from the edge; the measures and tints are the ones
// material-item-delegate.feature reads off a running Qt.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.ItemDelegate {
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

    contentItem: Component {
        IconLabel {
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
