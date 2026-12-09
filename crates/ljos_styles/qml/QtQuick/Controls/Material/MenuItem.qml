// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-menuitem.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// menu items (https://m3.material.io/components/menus/specs).
//
// A row `Material.delegateHeight` (48) high, 12 px of padding at the sides,
// a 24 px icon, a check mark in the indicator's room when it can be
// checked, an arrow when it opens a menu. The row under the pointer or the
// keys (`highlighted`) takes the hover state layer, a press the ripple.
// DECISION: MenuItem's rows are the Material.delegateHeight, the dense
// variant (32 in M3) comes with that attached value, not from here.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.MenuItem {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    horizontalPadding: 12
    verticalPadding: 0
    spacing: 12

    icon.width: 24
    icon.height: 24

    readonly property color __ink: control.enabled ? control.Material.foreground
                                                   : control.Material.hintTextColor

    // Only a checked item shows a mark; one that can be checked keeps the
    // room for it. The mark is an L turned 45 degrees.
    indicator: Component {
        Item {
            implicitWidth: 24
            implicitHeight: 24
            x: control.mirrored ? control.width - width - control.rightPadding : control.leftPadding
            y: control.topPadding + (control.availableHeight - height) / 2
            visible: control.checked

            Item {
                x: 12 - 3.5
                y: 11 - 6.5
                width: 7
                height: 13
                rotation: 45

                Rectangle {
                    x: 5
                    width: 2
                    height: 13
                    color: control.__ink
                }
                Rectangle {
                    y: 11
                    width: 7
                    height: 2
                    color: control.__ink
                }
            }
        }
    }

    // Only an item that opens a menu points at it: two strokes that meet.
    arrow: Component {
        Item {
            implicitWidth: 24
            implicitHeight: 24
            x: control.mirrored ? control.horizontalPadding : control.width - width - control.horizontalPadding
            y: control.topPadding + (control.availableHeight - height) / 2
            visible: control.subMenu !== null

            Rectangle {
                x: 8
                y: 8
                width: 9
                height: 2
                rotation: control.mirrored ? -45 : 45
                color: control.__ink
            }
            Rectangle {
                x: 8
                y: 14
                width: 9
                height: 2
                rotation: control.mirrored ? 45 : -45
                color: control.__ink
            }
        }
    }

    // The icon and the text, with room for the indicator on one side and
    // for the arrow on the other.
    contentItem: Component {
        IconLabel {
            readonly property real before: control.checkable && control.indicator
                                           ? control.indicator.width + control.spacing : 0
            readonly property real after: control.subMenu !== null && control.arrow
                                          ? control.arrow.width + control.spacing : 0
            leftPadding: control.mirrored ? after : before
            rightPadding: control.mirrored ? before : after
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: Qt.AlignLeft
            text: control.text
            font: control.font
            color: control.__ink
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 112
            implicitHeight: control.Material.delegateHeight
            color: "transparent"

            StateLayer {
                width: parent.width
                height: parent.height
                ink: M3.onSurface(control.Material.theme === Material.Dark)
                hovered: control.enabled && control.highlighted
                focused: control.enabled && control.visualFocus
            }

            Ripple {
                width: parent.width
                height: parent.height
                pressed: control.enabled && control.down
                pressX: control.pressX
                pressY: control.pressY
                ink: M3.onSurface(control.Material.theme === Material.Dark)
            }
        }
    }
}
