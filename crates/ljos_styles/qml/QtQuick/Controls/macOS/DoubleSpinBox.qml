// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of DoubleSpinBox on doc.qt.io, and Apple's
// Human Interface Guidelines ("Steppers", "Text fields", "Focus and selection").
//
// A number field followed, 2 points on, by a stepper: a narrow plate 13
// wide split across its middle, the top half stepping up and the bottom
// half down. DECISION: one StepperArrows is drawn in the background, and
// the up and the down indicator are two empty items over its halves, so
// the template's presses and holds land on the half they point at.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.DoubleSpinBox {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property var metrics: Aqua.metrics(Aqua.regular)
    // Where the stepper stands: centred in the control, at its trailing end.
    readonly property real arrowsY: (control.height - metrics.stepperHeight) / 2

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentItem.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             up.implicitIndicatorHeight, down.implicitIndicatorHeight)

    spacing: Aqua.spacingSmall / 2
    verticalPadding: 2
    // The number keeps clear of the stepper at either side.
    leftPadding: 6 + (control.mirrored ? metrics.stepperWidth + spacing : 0)
    rightPadding: 6 + (control.mirrored ? 0 : metrics.stepperWidth + spacing)

    // Above the stepper, so that a press on the number is the number's.
    contentItem: Component {
        TextInput {
            z: 2
            text: control.displayText

            font: control.font
            color: control.enabled ? control.look.text : control.look.disabledControlText
            selectionColor: control.look.selectedTextBackground
            selectedTextColor: control.look.text
            horizontalAlignment: Qt.AlignLeft
            verticalAlignment: Qt.AlignVCenter

            readOnly: !control.editable
            validator: control.validator
            inputMethodHints: control.inputMethodHints
        }
    }

    up.indicator: Component {
        Item {
            x: control.mirrored ? 0 : control.width - width
            y: control.arrowsY
            implicitWidth: control.metrics.stepperWidth
            implicitHeight: control.metrics.stepperHeight / 2
        }
    }

    down.indicator: Component {
        Item {
            x: control.mirrored ? 0 : control.width - width
            y: control.arrowsY + height
            implicitWidth: control.metrics.stepperWidth
            implicitHeight: control.metrics.stepperHeight / 2
        }
    }

    background: Component {
        Item {
            implicitWidth: 80
            implicitHeight: control.metrics.fieldHeight

            FieldBezel {
                x: control.mirrored ? control.metrics.stepperWidth + control.spacing : 0
                width: parent.width - control.metrics.stepperWidth - control.spacing
                height: parent.height
                look: control.look
                radius: control.metrics.fieldRadius
                focusShown: control.activeFocus
                dimmed: !control.enabled
            }

            StepperArrows {
                x: control.mirrored ? 0 : parent.width - width
                y: control.arrowsY
                width: control.metrics.stepperWidth
                height: control.metrics.stepperHeight
                look: control.look
                upPressed: control.up.pressed
                downPressed: control.down.pressed
                upEnabled: control.value < control.to
                downEnabled: control.value > control.from
                dimmed: !control.enabled
            }
        }
    }
}
