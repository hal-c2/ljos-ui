// The Material 3 look of Ljós's RadioButton (CLEAN_ROOM.md), written from
// https://m3.material.io/components/radio-button/specs and the API of
// crates/ljos_controls/qml/Ljos/Controls/RadioButton.qml, which it keeps.
//
// A 20 px circle with a 2 px ring (onSurfaceVariant off, primary on) and a
// 10 px primary dot that grows from nothing (at once under reduced motion);
// a 40 px state layer circle and a ripple. Disabled: the whole control at .38.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import Ljos.Design

T.RadioButton {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: MaterialTheme.spacingSmall
    spacing: MaterialTheme.spacingSmall
    hoverEnabled: true
    opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity
    font.pixelSize: MaterialTheme.bodyLarge

    indicator: Component {
        Item {
            id: ind

            readonly property color ink: control.checked ? MaterialTheme.primary : MaterialTheme.onSurface

            implicitWidth: MaterialTheme.iconButtonSize
            implicitHeight: MaterialTheme.iconButtonSize
            x: control.text.length > 0
               ? (control.mirrored ? control.width - width - control.rightPadding : control.leftPadding)
               : control.leftPadding + (control.availableWidth - width) / 2
            y: control.topPadding + (control.availableHeight - height) / 2

            StateLayer {
                width: parent.width
                height: parent.height
                radius: width / 2
                ink: ind.ink
                hovered: control.hovered
                focused: control.visualFocus
                pressed: control.down
            }
            Ripple {
                width: parent.width
                height: parent.height
                clipRadius: width / 2
                ink: ind.ink
                pressed: control.down
                pressX: control.pressX - ind.x
                pressY: control.pressY - ind.y
            }

            Rectangle {
                id: ring
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 20
                height: 20
                radius: 10
                color: "transparent"
                border.width: 2
                border.color: control.checked ? MaterialTheme.primary
                            : control.hovered ? MaterialTheme.onSurface : MaterialTheme.onSurfaceVariant
                Behavior on border.color { ColorAnimation { duration: M3.short2 } }

                Rectangle {
                    objectName: "dot"
                    x: (parent.width - width) / 2
                    y: (parent.height - height) / 2
                    width: 10
                    height: 10
                    radius: 5
                    color: MaterialTheme.primary
                    visible: scale > 0
                    // Grows from nothing; at once under reduced motion.
                    scale: control.checked ? 1 : 0
                    Behavior on scale {
                        enabled: !Motion.reduced
                        NumberAnimation { duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                    }
                }
            }

            FocusRing {
                target: ring
                targetRadius: ring.radius
                shown: control.visualFocus
            }
        }
    }

    contentItem: Component {
        Item {
            property alias text: label.text
            property alias font: label.font
            property alias color: label.color

            implicitWidth: label.implicitWidth + label.gap
            implicitHeight: label.implicitHeight

            Text {
                id: label
                objectName: "label"
                readonly property real gap: control.indicator
                                            ? control.indicator.width + control.spacing : 0
                x: control.mirrored ? 0 : gap
                width: parent.width - gap
                height: parent.height
                text: control.text
                font: control.font
                color: MaterialTheme.onSurface
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }
}
