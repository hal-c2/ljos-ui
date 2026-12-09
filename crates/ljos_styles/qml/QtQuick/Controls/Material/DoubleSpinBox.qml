// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-doublespinbox.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// text field specs (https://m3.material.io/components/text-fields/specs).
//
// A text field's container (impl/TextContainer.qml, 56 high, filled or
// outlined as `Material.containerStyle` says) with the value in the middle
// and the two steps as 40 icon buttons, minus at the start and plus at the
// end, each lit by a state layer and a ripple while held.
// DECISION: a step that can go no further is drawn at 38 %, as a disabled
// control is; the box itself is a field, not a button, so it has no ripple.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.DoubleSpinBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentItem.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             up.implicitIndicatorHeight, down.implicitIndicatorHeight)

    readonly property bool __dark: control.Material.theme === Material.Dark
    readonly property bool __filled: control.Material.containerStyle === Material.Filled

    padding: 0
    // The number keeps clear of the buttons at either side.
    leftPadding: 8 + (control.mirrored
                      ? (up.indicator ? up.indicator.width : 0)
                      : (down.indicator ? down.indicator.width : 0))
    rightPadding: 8 + (control.mirrored
                       ? (down.indicator ? down.indicator.width : 0)
                       : (up.indicator ? up.indicator.width : 0))

    // Above the buttons, so that a press on the number is the number's.
    contentItem: Component {
        TextInput {
            z: 2
            text: control.displayText
            padding: 6

            font: control.font
            color: control.enabled ? control.Material.foreground : control.Material.hintTextColor
            selectionColor: Qt.rgba(control.Material.accent.r, control.Material.accent.g, control.Material.accent.b, 0.4)
            selectedTextColor: color
            horizontalAlignment: Qt.AlignHCenter
            verticalAlignment: Qt.AlignVCenter

            readOnly: !control.editable
            validator: control.validator
            inputMethodHints: control.inputMethodHints
        }
    }

    up.indicator: Component {
        Item {
            x: control.mirrored ? 8 : control.width - width - 8
            y: (control.height - height) / 2
            implicitWidth: 40
            implicitHeight: 40
            opacity: control.enabled && (control.value < control.to || control.wrap) ? 1 : M3.disabledContentOpacity

            StateLayer {
                width: parent.width
                height: parent.height
                radius: width / 2
                ink: M3.onSurfaceVariant(control.__dark)
                hovered: control.up.hovered
                pressed: control.up.pressed
            }
            Ripple {
                width: parent.width
                height: parent.height
                clipRadius: width / 2
                ink: M3.onSurfaceVariant(control.__dark)
                pressed: control.up.pressed
            }
            // A plus: two bars of our own, 14 long and 2 thick.
            Rectangle {
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 14
                height: 2
                color: M3.onSurfaceVariant(control.__dark)
            }
            Rectangle {
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 2
                height: 14
                color: M3.onSurfaceVariant(control.__dark)
            }
        }
    }

    down.indicator: Component {
        Item {
            x: control.mirrored ? control.width - width - 8 : 8
            y: (control.height - height) / 2
            implicitWidth: 40
            implicitHeight: 40
            opacity: control.enabled && (control.value > control.from || control.wrap) ? 1 : M3.disabledContentOpacity

            StateLayer {
                width: parent.width
                height: parent.height
                radius: width / 2
                ink: M3.onSurfaceVariant(control.__dark)
                hovered: control.down.hovered
                pressed: control.down.pressed
            }
            Ripple {
                width: parent.width
                height: parent.height
                clipRadius: width / 2
                ink: M3.onSurfaceVariant(control.__dark)
                pressed: control.down.pressed
            }
            // A minus.
            Rectangle {
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 14
                height: 2
                color: M3.onSurfaceVariant(control.__dark)
            }
        }
    }

    background: Component {
        TextContainer {
            implicitWidth: 140
            implicitHeight: control.Material.textFieldHeight
            filled: control.__filled
            focused: control.activeFocus
            hovered: control.hovered
            enabled: control.enabled
            radius: M3.radiusOr(control.Material.roundedScale, M3.shapeExtraSmall, height)
            fillColor: M3.surfaceContainerHighest(control.__dark)
            lineColor: M3.onSurfaceVariant(control.__dark)
            hoverLineColor: M3.onSurface(control.__dark)
            focusColor: control.Material.accent
            ink: M3.onSurface(control.__dark)
            gapColor: control.Material.background
        }
    }
}
