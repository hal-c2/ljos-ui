// Ljós's dialect in Material 3: the API of crates/ljos_controls/qml/Ljos/
// Controls/DelayButton.qml, drawn as a filled tonal button whose
// `progress` fills from its start edge in `primary`. Sources:
// m3.material.io/components/buttons/specs (tonal: secondaryContainer,
// height 40, full shape, label large), state layers.
//
// DECISION: the label is drawn twice, in onSecondaryContainer on the
// tonal part and in onPrimary over the filled part, the second clipped to
// the fill, so the text is read on both whatever the progress. Once it has
// acted (`checked`) the whole button is the fill. With reduced motion the
// fill still follows the template's `progress`: it says how long is left.
import QtQuick
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Controls.Material.impl

T.DelayButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    // How much of the button is filled, 0 to 1.
    readonly property real reached: checked ? 1 : progress
    readonly property color ink: enabled ? MaterialTheme.onSecondaryContainer
                                 : MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContentOpacity)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    leftPadding: 24
    rightPadding: 24
    hoverEnabled: true
    font.pixelSize: MaterialTheme.labelLarge
    font.weight: MaterialTheme.weightMedium

    contentItem: Component {
        Item {
            id: content
            implicitWidth: base.implicitWidth
            implicitHeight: base.implicitHeight

            Text {
                id: base
                objectName: "label"
                anchors.fill: parent
                text: control.text
                font: control.font
                color: control.ink
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
            }

            // The part of the label over the fill, in the fill's ink. The
            // fill is measured from the button's start edge, this item
            // from the label's, hence the padding taken off.
            Item {
                id: lit
                visible: control.enabled && control.reached > 0
                clip: true
                height: parent.height
                width: Math.max(0, Math.min(parent.width,
                                            control.reached * control.width
                                            - (control.mirrored ? control.rightPadding : control.leftPadding)))
                x: control.mirrored ? parent.width - width : 0
                Text {
                    x: -lit.x
                    width: content.width
                    height: content.height
                    text: control.text
                    font: control.font
                    color: MaterialTheme.onPrimary
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    elide: Text.ElideRight
                }
            }
        }
    }

    background: Component {
        Item {
            id: bg
            implicitWidth: 80
            implicitHeight: MaterialTheme.buttonHeight

            Rectangle {
                id: surface
                width: bg.width
                height: bg.height
                radius: MaterialTheme.full(height)
                color: control.enabled ? MaterialTheme.secondaryContainer
                       : MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContainerOpacity)
            }
            // The fill, from the start edge. A rounded part of the
            // button's height, so it follows the corners as it grows.
            Rectangle {
                objectName: "held"
                visible: control.enabled && control.reached > 0
                width: Math.max(Math.min(parent.width, control.reached * parent.width), Math.min(parent.width, parent.height))
                height: parent.height
                x: control.mirrored ? parent.width - width : 0
                radius: surface.radius
                color: MaterialTheme.primary
            }
            StateLayer {
                width: bg.width
                height: bg.height
                radius: surface.radius
                ink: control.checked ? MaterialTheme.onPrimary : MaterialTheme.onSecondaryContainer
                hovered: control.hovered && control.enabled
                focused: control.visualFocus
                pressed: control.down
            }
            Ripple {
                width: bg.width
                height: bg.height
                clipRadius: surface.radius
                ink: MaterialTheme.onSecondaryContainer
                pressed: control.down
                pressX: control.pressX
                pressY: control.pressY
            }
            FocusRing {
                target: surface
                targetRadius: surface.radius
                shown: control.visualFocus
            }
        }
    }
}
