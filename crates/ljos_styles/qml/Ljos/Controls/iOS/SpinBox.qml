// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// SpinBox drawn after Apple's Human Interface Guidelines, "Steppers"
// (developer.apple.com/design/human-interface-guidelines/steppers): the
// value as text, then a stepper 94 by 32 points of two halves on
// tertiarySystemFill, a hairline between, a minus and a plus in the label
// colour; a pressed half is systemGray4.
import QtQuick
import QtQuick.Templates as T

T.SpinBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentItem.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             up.implicitIndicatorHeight, down.implicitIndicatorHeight)

    padding: 0
    // The stepper sits at the end of the control, the number before it.
    leftPadding: control.mirrored ? IOSTheme.stepperWidth + IOSTheme.spacing : 0
    rightPadding: control.mirrored ? 0 : IOSTheme.stepperWidth + IOSTheme.spacing
    hoverEnabled: true
    opacity: enabled ? 1 : IOSTheme.disabledOpacity

    // Above the stepper, so that a press on the number is the number's.
    contentItem: Component {
        TextInput {
            z: 2
            text: control.displayText
            font.pixelSize: IOSTheme.fontSize
            color: IOSTheme.label
            selectionColor: IOSTheme.alpha(IOSTheme.tint, 0.3)
            selectedTextColor: IOSTheme.label
            cursorDelegate: Rectangle {
                width: 2
                color: IOSTheme.tint
                visible: parent.cursorVisible
            }
            horizontalAlignment: control.mirrored ? Qt.AlignRight : Qt.AlignLeft
            verticalAlignment: Qt.AlignVCenter
            readOnly: !control.editable
            validator: control.validator
            inputMethodHints: control.inputMethodHints
        }
    }

    // DECISION: the minus half comes first in reading order and the plus
    // half after it; mirrored, the stepper moves to the start and the
    // halves swap, as UIStepper does.
    up.indicator: Component {
        Rectangle {
            id: upHalf
            x: control.mirrored ? 0 : control.width - width
            y: (control.height - height) / 2
            implicitWidth: IOSTheme.stepperWidth / 2
            implicitHeight: IOSTheme.stepperHeight
            radius: IOSTheme.radius
            color: control.up.pressed ? IOSTheme.systemGray4 : IOSTheme.tertiarySystemFill
            opacity: enabled ? 1 : IOSTheme.disabledOpacity
            Behavior on color {
                ColorAnimation { duration: IOSTheme.quick; easing.type: Easing.OutCubic }
            }

            // Square the inner corners, so the two halves are one pill.
            Rectangle {
                x: control.mirrored ? parent.width - width : 0
                width: parent.radius
                height: parent.height
                color: upHalf.color
            }
            Item {
                objectName: "increase"
                anchors.centerIn: parent
                width: 14
                height: 14
                Rectangle {
                    anchors.centerIn: parent
                    width: 14
                    height: 2
                    radius: 1
                    color: IOSTheme.label
                }
                Rectangle {
                    anchors.centerIn: parent
                    width: 2
                    height: 14
                    radius: 1
                    color: IOSTheme.label
                }
            }
        }
    }

    down.indicator: Component {
        Rectangle {
            id: downHalf
            x: control.mirrored ? width : control.width - IOSTheme.stepperWidth
            y: (control.height - height) / 2
            implicitWidth: IOSTheme.stepperWidth / 2
            implicitHeight: IOSTheme.stepperHeight
            radius: IOSTheme.radius
            color: control.down.pressed ? IOSTheme.systemGray4 : IOSTheme.tertiarySystemFill
            opacity: enabled ? 1 : IOSTheme.disabledOpacity
            Behavior on color {
                ColorAnimation { duration: IOSTheme.quick; easing.type: Easing.OutCubic }
            }

            Rectangle {
                x: control.mirrored ? 0 : parent.width - width
                width: parent.radius
                height: parent.height
                color: downHalf.color
            }
            // The 1-point separator between the halves.
            Rectangle {
                x: control.mirrored ? 0 : parent.width - 1
                y: 6
                width: 1
                height: parent.height - 12
                color: IOSTheme.separator
            }
            Rectangle {
                objectName: "decrease"
                anchors.centerIn: parent
                width: 14
                height: 2
                radius: 1
                color: IOSTheme.label
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: 120
            implicitHeight: IOSTheme.stepperHeight
        }
    }
}
