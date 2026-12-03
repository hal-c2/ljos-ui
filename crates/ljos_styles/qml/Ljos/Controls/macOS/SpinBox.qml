// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS spin box, the API
// of Ljos.Controls' SpinBox. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Steppers", "Text fields", "Focus and selection").
//
// DECISION: a text field and, two points beyond it, the HIG's stepper
// (`StepperArrows`, 13×22): one plate with the two arrows. The plate is
// drawn behind; `up` and `down` indicators are the transparent halves that
// take the pointer, so the template's pressed, hovered and repeat work.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.SpinBox {
    id: control

    readonly property real stepperWidth: MacOSTheme.metrics.stepperWidth
    readonly property real stepperHeight: MacOSTheme.metrics.stepperHeight

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentItem.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             up.implicitIndicatorHeight, down.implicitIndicatorHeight)

    padding: 0
    // Beyond the stepper and its gap lies the field, with the text's inset.
    leftPadding: control.mirrored ? stepperWidth + 2 + 6 : 6
    rightPadding: control.mirrored ? 6 : stepperWidth + 2 + 6
    hoverEnabled: true
    font.pixelSize: MacOSTheme.fontSize

    // Above the buttons, so that a press on the number is the number's.
    contentItem: Component {
        TextInput {
            z: 2
            text: control.displayText
            font: control.font
            color: control.enabled ? MacOSTheme.text : MacOSTheme.disabledControlText
            selectionColor: MacOSTheme.selectedTextBackground
            selectedTextColor: MacOSTheme.text
            horizontalAlignment: control.mirrored ? Qt.AlignRight : Qt.AlignLeft
            verticalAlignment: Qt.AlignVCenter
            readOnly: !control.editable
            validator: control.validator
            inputMethodHints: control.inputMethodHints
        }
    }

    up.indicator: Component {
        Item {
            x: control.mirrored ? 0 : control.width - width
            y: (control.height - control.stepperHeight) / 2
            implicitWidth: control.stepperWidth
            implicitHeight: control.stepperHeight / 2
            width: control.stepperWidth
            height: implicitHeight
        }
    }

    down.indicator: Component {
        Item {
            x: control.mirrored ? 0 : control.width - width
            y: (control.height - control.stepperHeight) / 2 + control.stepperHeight / 2
            implicitWidth: control.stepperWidth
            implicitHeight: control.stepperHeight / 2
            width: control.stepperWidth
            height: implicitHeight
        }
    }

    background: Component {
        Item {
            implicitWidth: 120
            implicitHeight: MacOSTheme.metrics.fieldHeight
            opacity: control.enabled ? 1 : 0.5

            FieldBezel {
                x: control.mirrored ? control.stepperWidth + 2 : 0
                width: parent.width - control.stepperWidth - 2
                height: parent.height
                look: MacOSTheme
                radius: MacOSTheme.metrics.fieldRadius
                focusShown: control.activeFocus
            }
            StepperArrows {
                x: control.mirrored ? 0 : parent.width - width
                y: (parent.height - height) / 2
                implicitWidth: control.stepperWidth
                implicitHeight: control.stepperHeight
                look: MacOSTheme
                upPressed: control.up.pressed
                downPressed: control.down.pressed
                upEnabled: control.up.indicator ? control.up.indicator.enabled : true
                downEnabled: control.down.indicator ? control.down.indicator.enabled : true
                radius: MacOSTheme.metrics.buttonRadius - 1
            }
        }
    }
}
