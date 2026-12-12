// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Sliders" (developer.apple.com/design/human-interface-guidelines/sliders), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import QtQuick.Shapes

T.Dial {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    opacity: enabled ? 1 : IOSStyle.disabledOpacity

    // The ring is a circular slider track; the handle rides on it.
    background: Component {
        Item {
            id: ring

            readonly property real diameter: Math.max(64, Math.min(host.width, host.height))
            readonly property real reach: diameter / 2 - IOSStyle.sliderTrack / 2

            implicitWidth: 184
            implicitHeight: 184
            x: host.width / 2 - width / 2
            y: host.height / 2 - height / 2
            width: diameter
            height: diameter

            Rectangle {
                x: IOSStyle.sliderTrack / 2
                y: IOSStyle.sliderTrack / 2
                width: parent.width - IOSStyle.sliderTrack
                height: width
                radius: width / 2
                color: "transparent"
                border.width: IOSStyle.sliderTrack
                border.color: IOSStyle.systemFill
            }

            Shape {
                anchors.fill: parent

                ShapePath {
                    fillColor: "transparent"
                    strokeColor: host.palette.accent
                    strokeWidth: IOSStyle.sliderTrack
                    capStyle: ShapePath.RoundCap

                    // Qt's dial angles run from the top; the arc's from 3 o'clock.
                    PathAngleArc {
                        centerX: ring.width / 2
                        centerY: ring.height / 2
                        radiusX: ring.reach
                        radiusY: ring.reach
                        startAngle: host.startAngle - 90
                        sweepAngle: host.angle - host.startAngle
                    }
                }
            }
        }
    }

    handle: Component {
        SliderHandle {
            readonly property real reach: Math.max(64, Math.min(host.width, host.height)) / 2 - IOSStyle.sliderTrack / 2
            readonly property real turn: host.angle * Math.PI / 180

            x: host.width / 2 + Math.sin(turn) * reach - width / 2
            y: host.height / 2 - Math.cos(turn) * reach - height / 2
            pressed: host.pressed
            visualFocus: host.visualFocus
            // DECISION: no glass; Apple has no dial to show what its knob
            // would be, and a slider's thumb lens is for a straight track.
            glass: false
        }
    }
}
