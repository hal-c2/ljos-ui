// The Material 3 look of Ljós's Slider (CLEAN_ROOM.md), written from
// https://m3.material.io/components/sliders/specs (the 2024 expressive
// slider) and the API of crates/ljos_controls/qml/Ljos/Controls/Slider.qml,
// which it keeps.
//
// A 16 px high full-radius track: the active part primary, the rest
// secondaryContainer, each end of the cut rounded 2 px. The handle is a
// 4 × 44 primary bar with a 6 px gap of the background round it (the track
// is cut either side of it); the bar narrows to 2 while pressed. Where
// `stepSize` gives 50 steps or fewer a 4 px tick sits on each step. A bubble
// with the value (inverseSurface, labelLarge) shows above the handle while
// pressed. Vertical sliders are the same turned a quarter. Disabled: the
// whole control at .38.
// DECISION: the bar's focus ring is drawn round the bar itself.
// DECISION: the track is drawn by the background and cut round the handle by
// reading the handle's width, so the handle stays a plain bar.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import Ljos.Design

T.Slider {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitHandleHeight + topPadding + bottomPadding)

    // Room for the bar's ring.
    padding: 4
    hoverEnabled: true
    opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity
    // The keys of WAI-ARIA's slider pattern, as the range slider has them.
    fullKeyboard: true

    handle: Component {
        Item {
            id: bar

            // What the bubble says: the number, to as many places as the
            // step has.
            readonly property string valueLabel: {
                const s = String(control.stepSize)
                const places = control.stepSize > 0 ? (s.split(".")[1] || "").length : 2
                return String(Number(control.value.toFixed(places)))
            }

            implicitWidth: 4
            implicitHeight: 44
            // Along the slider the bar is 4 wide, 2 pressed; across it, 44.
            width: control.horizontal ? (control.pressed ? 2 : 4) : 44
            height: control.horizontal ? 44 : (control.pressed ? 2 : 4)
            x: control.leftPadding + (control.horizontal
                                      ? control.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.visualPosition * (control.availableHeight - height))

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
                shown: control.visualFocus
            }

            // The value bubble, above a horizontal bar and to the left of a
            // vertical one.
            Rectangle {
                visible: control.pressed
                width: Math.max(48, bubbleText.implicitWidth + 24)
                height: 32
                radius: 16
                x: control.horizontal ? (parent.width - width) / 2 : -width - 8
                y: control.horizontal ? -height - 8 : (parent.height - height) / 2
                color: MaterialTheme.inverseSurface
                Text {
                    id: bubbleText
                    anchors.centerIn: parent
                    text: bar.valueLabel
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

            // The track is laid out left to right and turned a quarter when
            // the slider is vertical (its start is then the bottom), or
            // flipped when the slider is mirrored.
            readonly property real length: control.horizontal ? width : height
            readonly property real barWidth: control.handle ? (control.horizontal ? control.handle.width : control.handle.height) : 4
            // Where the bar's middle is, from the start.
            readonly property real middle: control.position * (length - barWidth) + barWidth / 2
            readonly property real gap: 6
            readonly property real activeWidth: Math.max(0, middle - barWidth / 2 - gap)
            readonly property real restStart: middle + barWidth / 2 + gap
            readonly property int steps: control.stepSize > 0
                                         ? Math.round(Math.abs(control.to - control.from) / control.stepSize) : 0

            Item {
                id: track
                width: frame.length
                height: 16
                anchors.centerIn: parent
                rotation: control.horizontal ? 0 : -90
                scale: control.horizontal && control.mirrored ? -1 : 1

                // Active.
                Rectangle {
                    visible: frame.activeWidth > 0
                    width: frame.activeWidth
                    height: parent.height
                    topLeftRadius: 8
                    bottomLeftRadius: 8
                    topRightRadius: 2
                    bottomRightRadius: 2
                    color: MaterialTheme.primary
                }
                // Inactive.
                Rectangle {
                    visible: frame.restStart < track.width
                    x: frame.restStart
                    width: Math.max(0, track.width - frame.restStart)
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
                        readonly property real at: index / frame.steps * (frame.length - frame.barWidth)
                                                   + frame.barWidth / 2
                        visible: Math.abs(at - frame.middle) > frame.barWidth / 2 + frame.gap + 2
                        x: at - width / 2
                        y: (parent.height - height) / 2
                        width: 4
                        height: 4
                        radius: 2
                        color: at < frame.middle ? MaterialTheme.onPrimary : MaterialTheme.onSecondaryContainer
                    }
                }
            }
        }
    }
}
