// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-rangeslider.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// slider specs (https://m3.material.io/components/sliders/specs).
//
// The look of Material's Slider (Slider.qml, the numbers of
// features/controls/material-metrics.feature) with two handles, the filled
// part of the track between them. The handles share impl/SliderHandle.qml.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.RangeSlider {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            first.implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             first.implicitHandleHeight + topPadding + bottomPadding)

    padding: 6

    readonly property bool __dark: control.Material.theme === Material.Dark

    // The handles take the keyboard in turn; to an assistive technology each
    // is a slider of its own (the template names it and steps it).
    Accessible.focusable: true

    first.handle: Component {
        SliderHandle {
            x: control.leftPadding + (control.horizontal ? control.first.visualPosition * (control.availableWidth - width) : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal ? (control.availableHeight - height) / 2 : control.first.visualPosition * (control.availableHeight - height))
            readonly property real value: control.first.value
            readonly property real minimumValue: Math.min(control.from, control.to)
            readonly property real maximumValue: Math.max(control.from, control.to)
            // No step size is the step increase() takes without one.
            readonly property real stepSize: control.stepSize > 0 ? control.stepSize : 0.1
            size: 13
            handleColor: control.enabled ? control.Material.accent
                                         : M3.blend(control.Material.background, M3.onSurface(control.__dark), M3.disabledContentOpacity)
            pressed: control.first.pressed
            hovered: control.first.hovered
            focused: activeFocus && control.visualFocus
            showValue: control.first.pressed
            valueText: String(Math.round(control.first.value * 100) / 100)
            bubbleColor: control.Material.accent
            bubbleTextColor: M3.on(control.Material.accent)
            valueFont.pixelSize: 12
        }
    }

    second.handle: Component {
        SliderHandle {
            x: control.leftPadding + (control.horizontal ? control.second.visualPosition * (control.availableWidth - width) : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal ? (control.availableHeight - height) / 2 : control.second.visualPosition * (control.availableHeight - height))
            readonly property real value: control.second.value
            readonly property real minimumValue: Math.min(control.from, control.to)
            readonly property real maximumValue: Math.max(control.from, control.to)
            readonly property real stepSize: control.stepSize > 0 ? control.stepSize : 0.1
            size: 13
            handleColor: control.enabled ? control.Material.accent
                                         : M3.blend(control.Material.background, M3.onSurface(control.__dark), M3.disabledContentOpacity)
            pressed: control.second.pressed
            hovered: control.second.hovered
            focused: activeFocus && control.visualFocus
            showValue: control.second.pressed
            valueText: String(Math.round(control.second.value * 100) / 100)
            bubbleColor: control.Material.accent
            bubbleTextColor: M3.on(control.Material.accent)
            valueFont.pixelSize: 12
        }
    }

    background: Component {
        Item {
            x: control.leftPadding + (control.horizontal ? 0 : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal ? (control.availableHeight - height) / 2 : 0)
            implicitWidth: control.horizontal ? 200 : 48
            implicitHeight: control.horizontal ? 48 : 200
            width: control.horizontal ? control.availableWidth : 4
            height: control.horizontal ? 4 : control.availableHeight
            scale: control.horizontal && control.mirrored ? -1 : 1

            Rectangle {
                readonly property real inset: control.horizontal ? control.first.handle.width / 2 : control.first.handle.height / 2
                x: control.horizontal ? inset : 0
                y: control.horizontal ? 0 : inset
                width: control.horizontal ? parent.width - inset * 2 : 4
                height: control.horizontal ? 4 : parent.height - inset * 2
                radius: 2
                color: control.enabled
                       ? Qt.rgba(control.Material.accent.r, control.Material.accent.g, control.Material.accent.b, 0x54 / 255)
                       : M3.disabledContainer(control.__dark)

                // Between the two handles.
                Rectangle {
                    x: control.horizontal ? control.first.position * parent.width : 0
                    y: control.horizontal ? 0 : control.second.visualPosition * parent.height
                    width: control.horizontal ? (control.second.position - control.first.position) * parent.width : 4
                    height: control.horizontal ? 4 : (control.second.position - control.first.position) * parent.height
                    radius: 2
                    color: control.enabled ? control.Material.accent : M3.disabledContent(control.__dark)
                }
            }
        }
    }
}
