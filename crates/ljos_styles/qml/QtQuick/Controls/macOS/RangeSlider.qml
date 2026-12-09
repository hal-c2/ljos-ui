// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of RangeSlider) and Apple's Human Interface Guidelines
// ("Sliders", "Focus and selection").
//
// Qt's macOS style has no RangeSlider and borrows Fusion's; Ljós draws it
// as `Ljos.Controls.macOS`' does: the slider's groove (`SliderTrack`)
// filled with the accent between two knobs (`SliderKnob`), with Liquid
// Glass on the glass slider's capsule knobs on its thicker track.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.RangeSlider {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    // macOS 26's measures while Liquid Glass is on (Aqua.glassMetrics).
    readonly property var metrics: look.glass ? Aqua.glassMetrics(Aqua.regular) : Aqua.metrics(Aqua.regular)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            first.implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             first.implicitHandleHeight + topPadding + bottomPadding)

    // Room for the focus ring around a knob.
    padding: 4

    first.handle: Component {
        SliderKnob {
            x: control.leftPadding + (control.horizontal
                                      ? control.first.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.first.visualPosition * (control.availableHeight - height))
            look: control.look
            down: control.first.pressed
            focusShown: activeFocus && control.visualFocus
            horizontal: control.horizontal
            size: control.metrics.sliderKnob
            cross: control.metrics.sliderKnobCross
            dimmed: !control.enabled
        }
    }

    second.handle: Component {
        SliderKnob {
            x: control.leftPadding + (control.horizontal
                                      ? control.second.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.second.visualPosition * (control.availableHeight - height))
            look: control.look
            down: control.second.pressed
            focusShown: activeFocus && control.visualFocus
            horizontal: control.horizontal
            size: control.metrics.sliderKnob
            cross: control.metrics.sliderKnobCross
            dimmed: !control.enabled
        }
    }

    background: Component {
        SliderTrack {
            x: control.leftPadding + (control.horizontal ? 0 : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal ? (control.availableHeight - height) / 2 : 0)
            implicitWidth: control.horizontal ? 160 : control.metrics.sliderKnob
            implicitHeight: control.horizontal ? control.metrics.sliderKnob : 160
            width: control.horizontal ? control.availableWidth : implicitWidth
            height: control.horizontal ? implicitHeight : control.availableHeight
            look: control.look
            horizontal: control.horizontal
            mirrored: control.mirrored
            thickness: control.metrics.sliderTrack
            fillFrom: control.first.position
            fillTo: control.second.position
            knobSize: control.metrics.sliderKnob
            dimmed: !control.enabled
        }
    }
}
