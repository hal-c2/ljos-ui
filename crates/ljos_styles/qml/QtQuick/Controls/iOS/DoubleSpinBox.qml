// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Steppers" (developer.apple.com/design/human-interface-guidelines/steppers), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.DoubleSpinBox {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentItem.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             up.implicitIndicatorHeight, down.implicitIndicatorHeight,
                             IOSStyle.minimumTarget)

    padding: 0
    spacing: IOSStyle.spacing

    // The stepper sits at the end; the value fills the rest.
    leftPadding: padding + (host.mirrored ? IOSStyle.stepperWidth + spacing : 0)
    rightPadding: padding + (host.mirrored ? 0 : IOSStyle.stepperWidth + spacing)

    contentItem: Component {
        TextInput {
            z: 2
            text: host.displayText
            padding: 6
            font: host.font
            color: host.palette.text
            selectionColor: IOSStyle.alpha(host.palette.accent, 0.3)
            selectedTextColor: host.palette.text
            horizontalAlignment: Qt.AlignLeft
            verticalAlignment: Qt.AlignVCenter
            opacity: host.enabled ? 1 : IOSStyle.disabledOpacity

            readOnly: !host.editable
            validator: host.validator
            inputMethodHints: host.inputMethodHints
        }
    }

    // Reading order is "−" then "+"; a mirrored control swaps the halves.
    down.indicator: Component {
        Stepper {
            x: host.mirrored ? IOSStyle.stepperWidth / 2 : host.width - IOSStyle.stepperWidth
            y: (host.height - height) / 2
            plus: false
            leftSide: !host.mirrored
            pressed: host.down.pressed
            stepEnabled: host.value > Math.min(host.from, host.to)
            visualFocus: host.visualFocus
        }
    }

    up.indicator: Component {
        Stepper {
            x: host.mirrored ? 0 : host.width - IOSStyle.stepperWidth / 2
            y: (host.height - height) / 2
            plus: true
            leftSide: host.mirrored
            pressed: host.up.pressed
            stepEnabled: host.value < Math.max(host.from, host.to)
        }
    }
}
