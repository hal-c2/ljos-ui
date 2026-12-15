// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS range slider, the
// API of Ljos.Controls' RangeSlider (the keys, `valueText`, and the names
// each knob gives a screen reader). CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Sliders", "Focus and selection"). The slider's
// groove (`SliderTrack`) filled with the accent between two round knobs
// (`SliderKnob`), each a slider of its own to the keyboard and to a
// screen reader (WAI-ARIA's multi-thumb slider).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl

T.RangeSlider {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            first.implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             first.implicitHandleHeight + topPadding + bottomPadding)

    // Room for the focus ring around a knob.
    padding: 4
    hoverEnabled: true
    fullKeyboard: true
    Accessible.focusable: true

    // What a reader says of each handle's value: the number, to as many
    // places as the step has. An app that means more by it ("$20") says so.
    property string firstValueText: control.valueText(first.value)
    property string secondValueText: control.valueText(second.value)

    function valueText(v) {
        const s = String(control.stepSize)
        const places = control.stepSize > 0 ? (s.split(".")[1] || "").length : 2
        return String(Number(v.toFixed(places)))
    }

    // Each handle may go from the track's end to the other handle, as the
    // pattern has a reader told.
    first.handle: Component {
        SliderKnob {
            x: control.leftPadding + (control.horizontal
                                      ? control.first.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.first.visualPosition * (control.availableHeight - height))
            readonly property real value: control.first.value
            readonly property real minimumValue: Math.min(control.from, control.to)
            readonly property real maximumValue: control.second.value
            readonly property real stepSize: control.stepSize > 0 ? control.stepSize : 0.1
            readonly property string valueText: control.firstValueText
            Accessible.name: control.Accessible.name
                             ? qsTr("Minimum %1").arg(control.Accessible.name)
                             : qsTr("Minimum")
            look: control.MacOSLook.scheme
            down: control.first.pressed
            focusShown: activeFocus && control.visualFocus
            horizontal: control.horizontal
            size: control.MacOSLook.scheme.metrics.sliderKnob
            cross: control.MacOSLook.scheme.metrics.sliderKnobCross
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
            readonly property real value: control.second.value
            readonly property real minimumValue: control.first.value
            readonly property real maximumValue: Math.max(control.from, control.to)
            readonly property real stepSize: control.stepSize > 0 ? control.stepSize : 0.1
            readonly property string valueText: control.secondValueText
            Accessible.name: control.Accessible.name
                             ? qsTr("Maximum %1").arg(control.Accessible.name)
                             : qsTr("Maximum")
            look: control.MacOSLook.scheme
            down: control.second.pressed
            focusShown: activeFocus && control.visualFocus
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
            implicitWidth: control.horizontal ? 160 : control.MacOSLook.scheme.metrics.sliderKnob
            implicitHeight: control.horizontal ? control.MacOSLook.scheme.metrics.sliderKnob : 160
            width: control.horizontal ? control.availableWidth : implicitWidth
            height: control.horizontal ? implicitHeight : control.availableHeight
            look: control.MacOSLook.scheme
            horizontal: control.horizontal
            mirrored: control.mirrored
            thickness: control.MacOSLook.scheme.metrics.sliderTrack
            fillFrom: control.first.position
            fillTo: control.second.position
            knobSize: control.MacOSLook.scheme.metrics.sliderKnob
            dimmed: !control.enabled
        }
    }
}
