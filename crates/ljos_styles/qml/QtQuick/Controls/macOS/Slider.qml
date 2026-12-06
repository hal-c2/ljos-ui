// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of Slider on doc.qt.io, and Apple's
// Human Interface Guidelines ("Sliders", "Focus and selection").
//
// A thin groove filled with the accent from its start to the knob, and a
// 20-point white round knob. With tick marks (a step size and a snap
// mode) the fill is left out, the ticks stand below the groove and the
// knob becomes the upright capsule that points at them.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Slider {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    // macOS 26's measures while Liquid Glass is on (Aqua.glassMetrics).
    readonly property var metrics: look.glass ? Aqua.glassMetrics(Aqua.regular) : Aqua.metrics(Aqua.regular)
    // DECISION: ticks at every step when the slider snaps, at most 11 (a
    // finer slider would draw a comb); none otherwise.
    readonly property int tickCount: control.stepSize > 0 && control.snapMode !== T.Slider.NoSnap
        ? Math.min(11, Math.round((control.to - control.from) / control.stepSize) + 1) : 0
    readonly property bool ticked: tickCount >= 2
    // The knob's length along the track, narrower when ticked.
    readonly property real knobAlong: ticked ? Math.round(metrics.sliderKnob * 0.6) : metrics.sliderKnob

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitHandleHeight + topPadding + bottomPadding)

    // The knob's middle travels the track, so its ring has room.
    padding: 0

    handle: Component {
        SliderKnob {
            x: control.leftPadding + (control.horizontal
                                      ? control.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.visualPosition * (control.availableHeight - height))
            look: control.look
            size: control.metrics.sliderKnob
            cross: control.metrics.sliderKnobCross
            horizontal: control.horizontal
            ticked: control.ticked
            down: control.pressed
            focusShown: control.visualFocus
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
            fillFrom: 0
            fillTo: control.position
            tickCount: control.tickCount
            tickLength: control.metrics.tickLength
            knobSize: control.knobAlong
            dimmed: !control.enabled
        }
    }
}
