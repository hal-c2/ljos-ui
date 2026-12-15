// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS slider, the API of
// Ljos.Controls' Slider. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Sliders", "Focus and selection"). A 4-point
// groove (`SliderTrack`) filled with the accent up to the value and a
// 20-point round knob (`SliderKnob`). With `snapMode` and a `stepSize`
// the groove shows tick marks, loses its fill and the knob becomes an
// upright capsule pointing at them (at most 101 ticks are drawn).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl

T.Slider {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitHandleHeight + topPadding + bottomPadding)

    readonly property int tickCount: {
        if (control.snapMode === T.Slider.NoSnap || control.stepSize <= 0)
            return 0
        const n = Math.round(Math.abs(control.to - control.from) / control.stepSize) + 1
        return n >= 2 && n <= 101 ? n : 0
    }

    // Room for the focus ring around the knob. With Liquid Glass on, none:
    // Apple's Slider draws its groove from end to end of the control and
    // its knob's top at the control's top (PR #942's pictures, macOS 27),
    // and the ring draws outside, as every glass control's does.
    padding: control.MacOSLook.scheme.glass ? 0 : 4
    hoverEnabled: true
    // The keys of WAI-ARIA's slider pattern, as the range slider has them.
    fullKeyboard: true

    handle: Component {
        SliderKnob {
            x: control.leftPadding + (control.horizontal
                                      ? control.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.visualPosition * (control.availableHeight - height))
            look: control.MacOSLook.scheme
            down: control.pressed
            focusShown: control.visualFocus
            ticked: control.tickCount >= 2
            horizontal: control.horizontal
            size: control.MacOSLook.scheme.metrics.sliderKnob
            cross: control.MacOSLook.scheme.metrics.sliderKnobCross
            dimmed: !control.enabled
        }
    }

    background: Component {
        SliderTrack {
            x: control.leftPadding + (control.horizontal ? 0 : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal ? (control.availableHeight - height) / 2 : 0)
            // Across, as thick as the knob is across it, so the control is
            // no thicker than what it draws; a ticked knob is `sliderKnob`
            // across.
            readonly property real across: control.tickCount >= 2 ? control.MacOSLook.scheme.metrics.sliderKnob
                                                                  : control.MacOSLook.scheme.metrics.sliderKnobCross
            implicitWidth: control.horizontal ? 160 : across
            implicitHeight: control.horizontal ? across : 160
            width: control.horizontal ? control.availableWidth : implicitWidth
            height: control.horizontal ? implicitHeight : control.availableHeight
            look: control.MacOSLook.scheme
            horizontal: control.horizontal
            mirrored: control.mirrored
            thickness: control.MacOSLook.scheme.metrics.sliderTrack
            fillFrom: 0
            fillTo: control.position
            tickCount: control.tickCount
            tickLength: control.MacOSLook.scheme.metrics.tickLength
            knobSize: control.MacOSLook.scheme.metrics.sliderKnob
            dimmed: !control.enabled
        }
    }
}
