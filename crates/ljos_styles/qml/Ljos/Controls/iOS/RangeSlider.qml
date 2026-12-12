// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// RangeSlider drawn after Apple's Human Interface Guidelines, "Sliders"
// (developer.apple.com/design/human-interface-guidelines/sliders): the
// slider's track filled in the tint between two white 28-point thumbs, each
// a slider of its own to the keyboard and to a screen reader.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.iOS.impl

T.RangeSlider {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            first.implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             first.implicitHandleHeight + topPadding + bottomPadding)

    // Room for the thumbs' shadows and rings.
    padding: 4
    hoverEnabled: true
    opacity: enabled ? 1 : control.IOSLook.scheme.disabledOpacity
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
        SliderHandle {
            glass: control.IOSLook.scheme.glass
            glassLook: control.IOSLook.scheme.glassLook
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
            pressed: control.first.pressed
            visualFocus: activeFocus && control.visualFocus
        }
    }

    second.handle: Component {
        SliderHandle {
            glass: control.IOSLook.scheme.glass
            glassLook: control.IOSLook.scheme.glassLook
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
            pressed: control.second.pressed
            visualFocus: activeFocus && control.visualFocus
        }
    }

    background: Component {
        SliderTrack {
            objectName: "fill"
            x: control.leftPadding + (control.horizontal ? 0 : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal ? (control.availableHeight - height) / 2 : 0)
            width: control.horizontal ? control.availableWidth : implicitWidth
            height: control.horizontal ? implicitHeight : control.availableHeight
            vertical: !control.horizontal
            mirrored: control.horizontal && control.mirrored
            from: control.first.position
            to: control.second.position
            tint: control.IOSLook.scheme.tint
        }
    }
}
