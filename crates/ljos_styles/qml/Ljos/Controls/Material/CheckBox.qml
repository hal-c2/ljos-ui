// The Material 3 look of Ljós's CheckBox (CLEAN_ROOM.md), written from
// https://m3.material.io/components/checkbox/specs and the API of
// crates/ljos_controls/qml/Ljos/Controls/CheckBox.qml, which it keeps.
//
// An 18 px box with a 2 px outline (onSurfaceVariant), radius 2; checked or
// partly checked it is filled with primary and marked in onPrimary. A 40 px
// state layer circle lights it (primary ink when marked, onSurface
// otherwise) and a ripple spreads in it. Disabled: the whole control at .38.
// DECISION: the Ljós CheckBox has no error flag, so there is no error variant.
// DECISION: the focus ring is drawn around the box, not the 40 px circle.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import Ljos.Design

T.CheckBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    // The 40 px layer and 4 px round it make M3's 48 px target.
    padding: MaterialTheme.spacingSmall
    spacing: MaterialTheme.spacingSmall
    hoverEnabled: true
    opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity
    font.pixelSize: MaterialTheme.bodyLarge

    indicator: Component {
        Item {
            id: ind

            readonly property bool marked: control.checkState !== Qt.Unchecked
            readonly property color ink: marked ? MaterialTheme.primary : MaterialTheme.onSurface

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
                id: box
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 18
                height: 18
                radius: 2
                color: ind.marked ? MaterialTheme.primary : "transparent"
                border.width: ind.marked ? 0 : 2
                border.color: control.hovered ? MaterialTheme.onSurface : MaterialTheme.onSurfaceVariant
                Behavior on color { ColorAnimation { duration: M3.short2 } }

                Icon {
                    x: (parent.width - width) / 2
                    y: (parent.height - height) / 2
                    name: control.checkState === Qt.PartiallyChecked ? "minus" : "check"
                    size: 14
                    color: MaterialTheme.onPrimary
                    opacity: ind.marked ? 1 : 0
                    // The mark grows in; under reduced motion it only fades.
                    scale: ind.marked || Motion.reduced ? 1 : 0.4
                    Behavior on opacity { NumberAnimation { duration: M3.short2 } }
                    Behavior on scale {
                        enabled: !Motion.reduced
                        NumberAnimation { duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                    }
                }
            }

            FocusRing {
                target: box
                targetRadius: box.radius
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
