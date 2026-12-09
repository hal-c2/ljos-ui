// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-slider.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// slider specs (https://m3.material.io/components/sliders/specs), with the
// numbers features/controls/material-metrics.feature measured on qml6: a 13
// handle, a 4 px track as wide as the handle travels (`background.children[0]`,
// the accent at 0x54) and the filled part of it (`track.children[0]`, the
// accent).
//
// DECISION: the compat slider keeps Qt's measured thin look, not M3 2024's
// tall one (the dialect has that). The held handle shows M3's 40 state layer
// around it and, while held, a bubble with the value (impl/SliderHandle.qml).
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.Slider {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitHandleHeight + topPadding + bottomPadding)

    padding: 6

    readonly property bool __dark: control.Material.theme === Material.Dark

    handle: Component {
        SliderHandle {
            x: control.leftPadding + (control.horizontal ? control.visualPosition * (control.availableWidth - width) : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal ? (control.availableHeight - height) / 2 : control.visualPosition * (control.availableHeight - height))
            size: 13
            handleColor: control.enabled ? control.Material.accent
                                         : M3.blend(control.Material.background, M3.onSurface(control.__dark), M3.disabledContentOpacity)
            pressed: control.pressed
            hovered: control.hovered
            focused: control.visualFocus
            showValue: control.pressed
            valueText: String(Math.round(control.value * 100) / 100)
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

            // As long as the middle of the handle goes, so the handle's ends
            // stay on it at both stops.
            Rectangle {
                readonly property real inset: control.horizontal ? control.handle.width / 2 : control.handle.height / 2
                x: control.horizontal ? inset : 0
                y: control.horizontal ? 0 : inset
                width: control.horizontal ? parent.width - inset * 2 : 4
                height: control.horizontal ? 4 : parent.height - inset * 2
                radius: 2
                color: control.enabled
                       ? Qt.rgba(control.Material.accent.r, control.Material.accent.g, control.Material.accent.b, 0x54 / 255)
                       : M3.disabledContainer(control.__dark)

                Rectangle {
                    y: control.horizontal ? 0 : control.visualPosition * parent.height
                    width: control.horizontal ? control.position * parent.width : 4
                    height: control.horizontal ? 4 : control.position * parent.height
                    radius: 2
                    color: control.enabled ? control.Material.accent : M3.disabledContent(control.__dark)
                }
            }
        }
    }
}
