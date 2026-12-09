// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-swipedelegate.html and Material
// 3's https://m3.material.io/components/lists/specs (swipeable items). An
// ItemDelegate's row (48 tall, padding 16, spacing 16, the same tints), but
// always drawn: its fill, the page colour, covers what the swipe uncovers
// beneath it, and the template moves it with the content while swiping.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import Ljos.Design
import QtQuick.Templates as T

T.SwipeDelegate {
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

    swipe.transition: Transition {
        // Under reduced motion it is over at once.
        SmoothedAnimation { velocity: Motion.reduced ? 100000 : 3; easing.type: Easing.InOutCubic }
    }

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

    // The page colour with the item delegate's tints flattened onto it
    // (a row that hides what is under it cannot be translucent).
    background: Component {
        Rectangle {
            readonly property bool dark: control.Material.theme === Material.Dark
            implicitHeight: control.Material.delegateHeight
            color: control.highlighted ? M3.blend(control.Material.background, M3.onSurface(dark), 0.12)
                 : control.down ? M3.blend(control.Material.background, M3.onSurface(dark), 0.06)
                 : control.Material.background

            StateLayer {
                anchors.fill: parent
                ink: M3.onSurface(parent.dark)
                hovered: control.hovered
                focused: control.visualFocus
            }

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
