// The Material 3 look of Ljós's RangeSlider (CLEAN_ROOM.md), written from
// https://m3.material.io/components/sliders/specs (the 2024 expressive
// slider) and the API of crates/ljos_controls/qml/Ljos/Controls/RangeSlider.qml,
// which it keeps.
//
// The slider's track (Slider.qml: 16 px high, full radius, ends cut 2 px
// round each bar), active in primary between the two handles and
// secondaryContainer outside them; each handle a 4 × 44 primary bar with a
// 6 px gap round it that narrows to 2 while pressed, and a value bubble
// (inverseSurface, labelLarge) while pressed. Ticks where `stepSize` gives
// 50 steps or fewer. Vertical is the same turned a quarter. Disabled: the
// whole control at .38. Each handle is a slider of its own to the keyboard
// and to a screen reader, as in Ljos.Controls.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import Ljos.Design

T.RangeSlider {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            first.implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             first.implicitHandleHeight + topPadding + bottomPadding)

    // Room for the bars' rings.
    padding: 4
    hoverEnabled: true
    opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity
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
        Item {
            id: bar

            readonly property real value: control.first.value
            readonly property real minimumValue: Math.min(control.from, control.to)
            readonly property real maximumValue: control.second.value
            readonly property real stepSize: control.stepSize > 0 ? control.stepSize : 0.1
            readonly property string valueText: control.firstValueText
            Accessible.name: control.Accessible.name
                             ? qsTr("Minimum %1").arg(control.Accessible.name)
                             : qsTr("Minimum")

            implicitWidth: 4
            implicitHeight: 44
            // Along the slider the bar is 4 wide, 2 pressed; across it, 44.
            width: control.horizontal ? (control.first.pressed ? 2 : 4) : 44
            height: control.horizontal ? 44 : (control.first.pressed ? 2 : 4)
            x: control.leftPadding + (control.horizontal
                                      ? control.first.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.first.visualPosition * (control.availableHeight - height))

            Behavior on width {
                enabled: !Motion.reduced && control.horizontal
                NumberAnimation { duration: M3.short2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
            }
            Behavior on height {
                enabled: !Motion.reduced && !control.horizontal
                NumberAnimation { duration: M3.short2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
            }

            Rectangle {
                id: shape
                width: parent.width
                height: parent.height
                radius: 2
                color: MaterialTheme.primary
            }

            FocusRing {
                target: shape
                targetRadius: 2
                shown: bar.activeFocus && control.visualFocus
            }

            // The value bubble, above a horizontal bar and to the left of a
            // vertical one.
            Rectangle {
                visible: control.first.pressed
                width: Math.max(48, bubbleText.implicitWidth + 24)
                height: 32
                radius: 16
                x: control.horizontal ? (parent.width - width) / 2 : -width - 8
                y: control.horizontal ? -height - 8 : (parent.height - height) / 2
                color: MaterialTheme.inverseSurface
                Text {
                    id: bubbleText
                    anchors.centerIn: parent
                    text: bar.valueText
                    color: MaterialTheme.inverseOnSurface
                    font.pixelSize: MaterialTheme.labelLarge
                    font.weight: MaterialTheme.weightMedium
                }
            }
        }
    }

    second.handle: Component {
        Item {
            id: bar

            readonly property real value: control.second.value
            readonly property real minimumValue: control.first.value
            readonly property real maximumValue: Math.max(control.from, control.to)
            readonly property real stepSize: control.stepSize > 0 ? control.stepSize : 0.1
            readonly property string valueText: control.secondValueText
            Accessible.name: control.Accessible.name
                             ? qsTr("Maximum %1").arg(control.Accessible.name)
                             : qsTr("Maximum")

            implicitWidth: 4
            implicitHeight: 44
            // Along the slider the bar is 4 wide, 2 pressed; across it, 44.
            width: control.horizontal ? (control.second.pressed ? 2 : 4) : 44
            height: control.horizontal ? 44 : (control.second.pressed ? 2 : 4)
            x: control.leftPadding + (control.horizontal
                                      ? control.second.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.second.visualPosition * (control.availableHeight - height))

            Behavior on width {
                enabled: !Motion.reduced && control.horizontal
                NumberAnimation { duration: M3.short2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
            }
            Behavior on height {
                enabled: !Motion.reduced && !control.horizontal
                NumberAnimation { duration: M3.short2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
            }

            Rectangle {
                id: shape
                width: parent.width
                height: parent.height
                radius: 2
                color: MaterialTheme.primary
            }

            FocusRing {
                target: shape
                targetRadius: 2
                shown: bar.activeFocus && control.visualFocus
            }

            // The value bubble, above a horizontal bar and to the left of a
            // vertical one.
            Rectangle {
                visible: control.second.pressed
                width: Math.max(48, bubbleText.implicitWidth + 24)
                height: 32
                radius: 16
                x: control.horizontal ? (parent.width - width) / 2 : -width - 8
                y: control.horizontal ? -height - 8 : (parent.height - height) / 2
                color: MaterialTheme.inverseSurface
                Text {
                    id: bubbleText
                    anchors.centerIn: parent
                    text: bar.valueText
                    color: MaterialTheme.inverseOnSurface
                    font.pixelSize: MaterialTheme.labelLarge
                    font.weight: MaterialTheme.weightMedium
                }
            }
        }
    }

    background: Component {
        Item {
            id: frame

            implicitWidth: control.horizontal ? 200 : 44
            implicitHeight: control.horizontal ? 44 : 200
            x: control.leftPadding
            y: control.topPadding
            width: control.availableWidth
            height: control.availableHeight

            // Laid out left to right, turned a quarter when vertical (the
            // start is then the bottom) and flipped when mirrored.
            readonly property real length: control.horizontal ? width : height
            readonly property real barOne: control.first.handle
                                           ? (control.horizontal ? control.first.handle.width : control.first.handle.height) : 4
            readonly property real barTwo: control.second.handle
                                           ? (control.horizontal ? control.second.handle.width : control.second.handle.height) : 4
            // Where each bar's middle is, from the start.
            readonly property real middleOne: control.first.position * (length - barOne) + barOne / 2
            readonly property real middleTwo: control.second.position * (length - barTwo) + barTwo / 2
            readonly property real gap: 6
            readonly property real leftEnd: Math.max(0, middleOne - barOne / 2 - gap)
            readonly property real midStart: middleOne + barOne / 2 + gap
            readonly property real midEnd: middleTwo - barTwo / 2 - gap
            readonly property real rightStart: middleTwo + barTwo / 2 + gap
            readonly property int steps: control.stepSize > 0
                                         ? Math.round(Math.abs(control.to - control.from) / control.stepSize) : 0

            Item {
                id: track
                width: frame.length
                height: 16
                anchors.centerIn: parent
                rotation: control.horizontal ? 0 : -90
                scale: control.horizontal && control.mirrored ? -1 : 1

                // Inactive before the first bar.
                Rectangle {
                    visible: frame.leftEnd > 0
                    width: frame.leftEnd
                    height: parent.height
                    topLeftRadius: 8
                    bottomLeftRadius: 8
                    topRightRadius: 2
                    bottomRightRadius: 2
                    color: MaterialTheme.secondaryContainer
                }
                // Active between the bars.
                Rectangle {
                    objectName: "fill"
                    visible: frame.midEnd > frame.midStart
                    x: frame.midStart
                    width: Math.max(0, frame.midEnd - frame.midStart)
                    height: parent.height
                    radius: 2
                    color: MaterialTheme.primary
                }
                // Inactive after the second bar.
                Rectangle {
                    visible: frame.rightStart < track.width
                    x: frame.rightStart
                    width: Math.max(0, track.width - frame.rightStart)
                    height: parent.height
                    topLeftRadius: 2
                    bottomLeftRadius: 2
                    topRightRadius: 8
                    bottomRightRadius: 8
                    color: MaterialTheme.secondaryContainer
                }
                // Ticks, on the steps only where there are few.
                Repeater {
                    model: frame.steps >= 1 && frame.steps <= 50 ? frame.steps + 1 : 0
                    Rectangle {
                        required property int index
                        readonly property real at: index / frame.steps * (frame.length - frame.barOne)
                                                   + frame.barOne / 2
                        readonly property bool inside: at > frame.middleOne && at < frame.middleTwo
                        visible: Math.abs(at - frame.middleOne) > frame.barOne / 2 + frame.gap + 2
                                 && Math.abs(at - frame.middleTwo) > frame.barTwo / 2 + frame.gap + 2
                        x: at - width / 2
                        y: (parent.height - height) / 2
                        width: 4
                        height: 4
                        radius: 2
                        color: inside ? MaterialTheme.onPrimary : MaterialTheme.onSecondaryContainer
                    }
                }
            }
        }
    }
}
