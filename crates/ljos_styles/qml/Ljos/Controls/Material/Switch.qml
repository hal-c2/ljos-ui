// The Material 3 look of Ljós's Switch (CLEAN_ROOM.md), written from
// https://m3.material.io/components/switch/specs and the API of
// crates/ljos_controls/qml/Ljos/Controls/Switch.qml, which it keeps.
//
// A 52 × 32 full-radius track: off, surfaceContainerHighest with a 2 px
// outline border and a 16 px outline-coloured handle; on, a primary track
// and a 24 px onPrimary handle; 28 px while pressed. The handle moves in
// 200 ms (standard easing), at once under reduced motion while the colours
// still fade. A 40 px state layer circle follows the handle.
// DECISION: the Ljós Switch has no icon, so the handle has none.
// DECISION: disabled is the whole control at .38 (M3 dims the container to
// .12 and the handle to .38; this keeps one rule for every toggle).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import Ljos.Design

T.Switch {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: MaterialTheme.spacingSmall
    spacing: MaterialTheme.spacing
    hoverEnabled: true
    opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity
    font.pixelSize: MaterialTheme.bodyLarge

    indicator: Component {
        Item {
            id: ind

            implicitWidth: 52
            implicitHeight: 32
            x: control.text.length > 0
               ? (control.mirrored ? control.width - width - control.rightPadding : control.leftPadding)
               : control.leftPadding + (control.availableWidth - width) / 2
            y: control.topPadding + (control.availableHeight - height) / 2

            Rectangle {
                id: track
                width: parent.width
                height: parent.height
                radius: height / 2
                color: control.checked ? MaterialTheme.primary : MaterialTheme.surfaceContainerHighest
                border.width: 2
                border.color: control.checked ? MaterialTheme.primary : MaterialTheme.outline
                // Fades, so that under reduced motion, where the handle is at
                // its end at once, the change still shows as it happens.
                Behavior on color { ColorAnimation { duration: M3.short4 } }
                Behavior on border.color { ColorAnimation { duration: M3.short4 } }
            }

            // The 40 px layer and the ripple sit on the handle's middle.
            Item {
                id: halo
                width: MaterialTheme.iconButtonSize
                height: MaterialTheme.iconButtonSize
                x: handle.x + handle.width / 2 - width / 2
                y: (ind.height - height) / 2

                StateLayer {
                    width: parent.width
                    height: parent.height
                    radius: width / 2
                    ink: control.checked ? MaterialTheme.primary : MaterialTheme.onSurface
                    hovered: control.hovered
                    focused: control.visualFocus
                    pressed: control.down
                }
                Ripple {
                    width: parent.width
                    height: parent.height
                    clipRadius: width / 2
                    ink: control.checked ? MaterialTheme.primary : MaterialTheme.onSurface
                    pressed: control.down
                    pressX: control.pressX - ind.x - halo.x
                    pressY: control.pressY - ind.y - halo.y
                }
            }

            Rectangle {
                id: handle
                objectName: "thumb"
                // The middle runs from 16 px in (off) to 16 px short of the
                // end (on); visualPosition follows a drag and mirroring.
                x: 16 + control.visualPosition * (ind.width - 32) - width / 2
                y: (ind.height - height) / 2
                width: control.down ? 28 : control.checked ? 24 : 16
                height: width
                radius: width / 2
                color: control.checked
                       ? (control.down ? MaterialTheme.primaryContainer : MaterialTheme.onPrimary)
                       : (control.down ? MaterialTheme.onSurfaceVariant : MaterialTheme.outline)

                Behavior on x {
                    enabled: !Motion.reduced && !control.down
                    NumberAnimation { duration: M3.short4; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                }
                Behavior on width {
                    enabled: !Motion.reduced
                    NumberAnimation { duration: M3.short2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                }
                Behavior on color { ColorAnimation { duration: M3.short4 } }
            }

            FocusRing {
                target: track
                targetRadius: track.radius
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
