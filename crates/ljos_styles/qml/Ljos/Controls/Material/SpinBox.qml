// The Material 3 look of Ljós's SpinBox (CLEAN_ROOM.md), written from
// https://m3.material.io/components/text-fields/specs and
// https://m3.material.io/components/icon-buttons/specs, and the API of
// crates/ljos_controls/qml/Ljos/Controls/SpinBox.qml, which it keeps.
//
// A filled field (impl/TextContainer.qml) 56 px high with the value in
// bodyLarge, centred, and a − and a + at its ends: 40 px icon buttons whose
// state layers are circles. Disabled: the whole control at .38.
// DECISION: filled, as the other fields; M3 has no spin box, so the buttons
// are its standard icon buttons (onSurfaceVariant icons).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl

T.SpinBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentItem.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             up.implicitIndicatorHeight, down.implicitIndicatorHeight)

    padding: 0
    leftPadding: control.mirrored ? (up.indicator ? up.indicator.width : 0)
                                  : (down.indicator ? down.indicator.width : 0)
    rightPadding: control.mirrored ? (down.indicator ? down.indicator.width : 0)
                                   : (up.indicator ? up.indicator.width : 0)
    hoverEnabled: true
    opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity
    font.pixelSize: MaterialTheme.bodyLarge

    // Above the buttons, so that a press on the number is the number's.
    contentItem: Component {
        TextInput {
            z: 2
            text: control.displayText
            font: control.font
            color: MaterialTheme.onSurface
            selectionColor: MaterialTheme.alpha(MaterialTheme.primary, 0.3)
            selectedTextColor: MaterialTheme.onSurface
            horizontalAlignment: Qt.AlignHCenter
            verticalAlignment: Qt.AlignVCenter
            readOnly: !control.editable
            validator: control.validator
            inputMethodHints: control.inputMethodHints

            cursorDelegate: Component {
                Rectangle {
                    width: 2
                    color: MaterialTheme.primary
                    visible: control.activeFocus && control.editable
                }
            }
        }
    }

    up.indicator: Component {
        Item {
            id: ind
            x: control.mirrored ? 0 : control.width - width
            y: 0
            implicitWidth: MaterialTheme.touchTarget
            implicitHeight: MaterialTheme.fieldHeight
            height: control.height

            StateLayer {
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: MaterialTheme.iconButtonSize
                height: width
                radius: width / 2
                ink: MaterialTheme.onSurface
                hovered: control.up.hovered
                pressed: control.up.pressed
            }
            Ripple {
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: MaterialTheme.iconButtonSize
                height: width
                clipRadius: width / 2
                ink: MaterialTheme.onSurface
                pressed: control.up.pressed
            }
            Icon {
                objectName: "increase"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                name: "plus"
                size: MaterialTheme.iconSizeSmall + 2
                // The box says whether this button can step (a reversed
                // range, a wrapping one); the icon shows that.
                color: parent.enabled ? MaterialTheme.onSurfaceVariant
                       : MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContentOpacity)
            }
        }
    }

    down.indicator: Component {
        Item {
            id: ind
            x: control.mirrored ? control.width - width : 0
            y: 0
            implicitWidth: MaterialTheme.touchTarget
            implicitHeight: MaterialTheme.fieldHeight
            height: control.height

            StateLayer {
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: MaterialTheme.iconButtonSize
                height: width
                radius: width / 2
                ink: MaterialTheme.onSurface
                hovered: control.down.hovered
                pressed: control.down.pressed
            }
            Ripple {
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: MaterialTheme.iconButtonSize
                height: width
                clipRadius: width / 2
                ink: MaterialTheme.onSurface
                pressed: control.down.pressed
            }
            Icon {
                objectName: "decrease"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                name: "minus"
                size: MaterialTheme.iconSizeSmall + 2
                color: parent.enabled ? MaterialTheme.onSurfaceVariant
                       : MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContentOpacity)
            }
        }
    }

    background: Component {
        TextContainer {
            implicitWidth: 140
            implicitHeight: MaterialTheme.fieldHeight
            filled: true
            focused: control.activeFocus
            hovered: control.hovered
            radius: MaterialTheme.shapeExtraSmall
            fillColor: MaterialTheme.surfaceContainerHighest
            lineColor: MaterialTheme.onSurfaceVariant
            hoverLineColor: MaterialTheme.onSurface
            focusColor: MaterialTheme.primary
            ink: MaterialTheme.onSurface
        }
    }
}
