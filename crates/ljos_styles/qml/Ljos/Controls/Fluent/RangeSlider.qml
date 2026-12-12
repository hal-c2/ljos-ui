// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' range slider, with the same members, two WinUI 3 slider
// thumbs on one track, each a slider of its own to the keyboard and to a
// screen reader (WAI-ARIA's multi-thumb slider). Sources: Microsoft's
// public slider page (learn.microsoft.com/windows/apps/design/controls/
// slider), the colour page and this repository's Ljos.Controls
// RangeSlider. The track is QtQuick.Controls.FluentWinUI3.impl's
// SliderGroove, filled between the thumbs by its offset and progress.
//
// DECISION: the thumbs are drawn here rather than with SliderHandle,
// whose focus ring follows the whole slider: each thumb of a range slider
// rings only when it is the one the keys are on.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.RangeSlider {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            first.implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             first.implicitHandleHeight + topPadding + bottomPadding)

    // Room for the ring around a thumb.
    padding: 6
    hoverEnabled: true
    fullKeyboard: true
    Accessible.focusable: true

    // What a reader says of each handle's value: the number, to as many
    // places as the step has. An app that means more by it ("$20") says so.
    property string firstValueText: host.valueText(first.value)
    property string secondValueText: host.valueText(second.value)

    function valueText(v) {
        const s = String(host.stepSize)
        const places = host.stepSize > 0 ? (s.split(".")[1] || "").length : 2
        return String(Number(v.toFixed(places)))
    }

    // Each handle may go from the track's end to the other handle, as the
    // pattern has a reader told.
    first.handle: Component {
        Item {
            id: thumb
            x: host.leftPadding + (host.horizontal
                                   ? host.first.visualPosition * (host.availableWidth - width)
                                   : (host.availableWidth - width) / 2)
            y: host.topPadding + (host.horizontal
                                  ? (host.availableHeight - height) / 2
                                  : host.first.visualPosition * (host.availableHeight - height))
            readonly property real value: host.first.value
            readonly property real minimumValue: Math.min(host.from, host.to)
            readonly property real maximumValue: host.second.value
            readonly property real stepSize: host.stepSize > 0 ? host.stepSize : 0.1
            readonly property string valueText: host.firstValueText
            // What FocusFrame reads: the ring is this thumb's.
            readonly property bool visualFocus: activeFocus && host.visualFocus
            readonly property bool pressed: host.first.pressed
            readonly property bool hovered: host.enabled && host.first.hovered
            Accessible.name: host.Accessible.name
                             ? qsTr("Minimum %1").arg(host.Accessible.name)
                             : qsTr("Minimum")
            implicitWidth: host.FluentLook.scheme.sliderThumb
            implicitHeight: host.FluentLook.scheme.sliderThumb

            Rectangle {
                id: face
                anchors.fill: parent
                radius: width / 2
                color: host.FluentLook.scheme.controlSolidFill
                border.width: 1
                border.color: host.FluentLook.scheme.controlStroke

                BottomStroke {
                    radius: face.radius
                    reach: face.height / 2
                    color: host.FluentLook.scheme.controlStrokeSecondary
                    visible: host.enabled
                }

                Rectangle {
                    objectName: "dot"
                    property real size: !host.enabled ? 12 : thumb.pressed ? 10 : thumb.hovered ? 14 : 12
                    width: size
                    height: size
                    x: (face.width - width) / 2
                    y: (face.height - height) / 2
                    radius: width / 2
                    color: !host.enabled ? host.FluentLook.scheme.accentDisabled
                         : thumb.pressed ? host.FluentLook.scheme.accentTertiary
                         : thumb.hovered ? host.FluentLook.scheme.accentSecondary : host.FluentLook.scheme.accentDefault

                    Behavior on size {
                        NumberAnimation { duration: host.FluentLook.scheme.moveDuration(host.FluentLook.scheme.fastDuration)
                                          easing.type: Easing.BezierSpline; easing.bezierCurve: host.FluentLook.scheme.decelerate }
                    }
                    Behavior on color {
                        ColorAnimation { duration: host.FluentLook.scheme.fasterDuration }
                    }
                }
            }

            FocusFrame {
                objectName: "focusRing"
                control: thumb
                theme: host.FluentLook.scheme.tokens
                radius: face.radius
            }
        }
    }

    second.handle: Component {
        Item {
            id: thumb
            x: host.leftPadding + (host.horizontal
                                   ? host.second.visualPosition * (host.availableWidth - width)
                                   : (host.availableWidth - width) / 2)
            y: host.topPadding + (host.horizontal
                                  ? (host.availableHeight - height) / 2
                                  : host.second.visualPosition * (host.availableHeight - height))
            readonly property real value: host.second.value
            readonly property real minimumValue: host.first.value
            readonly property real maximumValue: Math.max(host.from, host.to)
            readonly property real stepSize: host.stepSize > 0 ? host.stepSize : 0.1
            readonly property string valueText: host.secondValueText
            readonly property bool visualFocus: activeFocus && host.visualFocus
            readonly property bool pressed: host.second.pressed
            readonly property bool hovered: host.enabled && host.second.hovered
            Accessible.name: host.Accessible.name
                             ? qsTr("Maximum %1").arg(host.Accessible.name)
                             : qsTr("Maximum")
            implicitWidth: host.FluentLook.scheme.sliderThumb
            implicitHeight: host.FluentLook.scheme.sliderThumb

            Rectangle {
                id: face
                anchors.fill: parent
                radius: width / 2
                color: host.FluentLook.scheme.controlSolidFill
                border.width: 1
                border.color: host.FluentLook.scheme.controlStroke

                BottomStroke {
                    radius: face.radius
                    reach: face.height / 2
                    color: host.FluentLook.scheme.controlStrokeSecondary
                    visible: host.enabled
                }

                Rectangle {
                    objectName: "dot"
                    property real size: !host.enabled ? 12 : thumb.pressed ? 10 : thumb.hovered ? 14 : 12
                    width: size
                    height: size
                    x: (face.width - width) / 2
                    y: (face.height - height) / 2
                    radius: width / 2
                    color: !host.enabled ? host.FluentLook.scheme.accentDisabled
                         : thumb.pressed ? host.FluentLook.scheme.accentTertiary
                         : thumb.hovered ? host.FluentLook.scheme.accentSecondary : host.FluentLook.scheme.accentDefault

                    Behavior on size {
                        NumberAnimation { duration: host.FluentLook.scheme.moveDuration(host.FluentLook.scheme.fastDuration)
                                          easing.type: Easing.BezierSpline; easing.bezierCurve: host.FluentLook.scheme.decelerate }
                    }
                    Behavior on color {
                        ColorAnimation { duration: host.FluentLook.scheme.fasterDuration }
                    }
                }
            }

            FocusFrame {
                objectName: "focusRing"
                control: thumb
                theme: host.FluentLook.scheme.tokens
                radius: face.radius
            }
        }
    }

    // The track runs from the middle of one end of the range to the middle
    // of the other, as a slider's does, filled between the two thumbs.
    background: Component {
        SliderGroove {
            readonly property real inset: host.first.handle ? (host.horizontal ? host.first.handle.width : host.first.handle.height) / 2 : 0
            x: host.leftPadding + (host.horizontal ? inset : (host.availableWidth - width) / 2)
            y: host.topPadding + (host.horizontal ? (host.availableHeight - height) / 2 : inset)
            width: host.horizontal ? host.availableWidth - 2 * inset : implicitWidth
            height: host.horizontal ? implicitHeight : host.availableHeight - 2 * inset
            control: host
            theme: host.FluentLook.scheme.tokens
            vertical: host.vertical
            offset: host.first.position
            progress: host.second.position
            scale: host.horizontal && host.mirrored ? -1 : 1
        }
    }
}
