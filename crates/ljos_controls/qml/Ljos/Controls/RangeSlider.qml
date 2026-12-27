// Ljós's own style (docs/DIALECT.md §4.16): the slider's groove, filled
// with the accent between two 16-pixel handles, each a slider of its own
// to the keyboard and to a screen reader (WAI-ARIA's multi-thumb slider).
import QtQuick
import QtQuick.Templates as T

T.RangeSlider {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            first.implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             first.implicitHandleHeight + topPadding + bottomPadding)

    // Room for the ring around a handle, and a 24-pixel target.
    padding: 4
    hoverEnabled: true
    opacity: enabled ? 1 : 0.64
    fullKeyboard: true
    Accessible.focusable: true

    // What a reader says of each handle's value: the number, to as many
    // places as the step has. An app that means more by it ("$20") says so.
    property string firstValueText: control.valueText(first.value)
    property string secondValueText: control.valueText(second.value)

    function valueText(v: real): string {
        const s = String(control.stepSize)
        const places = control.stepSize > 0 ? (s.split(".")[1] || "").length : 2
        return String(Number(v.toFixed(places)))
    }

    // Each handle may go from the track's end to the other handle, as the
    // pattern has a reader told.
    first.handle: Component {
        Rectangle {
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
            implicitWidth: 16
            implicitHeight: 16
            radius: width / 2
            color: control.first.pressed ? Theme.surfaceOverlay : Theme.canvas
            border.width: activeFocus && control.visualFocus ? 2 : 1
            border.color: activeFocus && control.visualFocus ? Theme.focus : Theme.input
        }
    }

    second.handle: Component {
        Rectangle {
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
            implicitWidth: 16
            implicitHeight: 16
            radius: width / 2
            color: control.second.pressed ? Theme.surfaceOverlay : Theme.canvas
            border.width: activeFocus && control.visualFocus ? 2 : 1
            border.color: activeFocus && control.visualFocus ? Theme.focus : Theme.input
        }
    }

    background: Component {
        Rectangle {
            x: control.leftPadding + (control.horizontal ? 0 : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal ? (control.availableHeight - height) / 2 : 0)
            implicitWidth: control.horizontal ? 160 : 4
            implicitHeight: control.horizontal ? 4 : 160
            width: control.horizontal ? control.availableWidth : implicitWidth
            height: control.horizontal ? implicitHeight : control.availableHeight
            radius: 2
            color: Theme.input
            scale: control.horizontal && control.mirrored ? -1 : 1

            Rectangle {
                objectName: "fill"
                x: control.horizontal ? control.first.position * parent.width : 0
                y: control.horizontal ? 0 : control.second.visualPosition * parent.height
                width: control.horizontal
                       ? (control.second.position - control.first.position) * parent.width
                       : 4
                height: control.horizontal
                        ? 4
                        : (control.second.position - control.first.position) * parent.height
                radius: 2
                color: Theme.accent
            }
        }
    }
}
