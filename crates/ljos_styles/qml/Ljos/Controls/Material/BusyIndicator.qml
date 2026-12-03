// The Material 3 look of Ljós's BusyIndicator (CLEAN_ROOM.md), written from
// https://m3.material.io/components/progress-indicators/specs and the API of
// crates/ljos_controls/qml/Ljos/Controls/BusyIndicator.qml, which it keeps.
//
// M3 circular: 48 px, a 4 px primary stroke with round ends. An arc turns and
// grows and shrinks between about 20° and 270° while `running`. Under reduced
// motion nothing turns or changes length: a 270° arc pulses slowly in
// opacity. It fades in and out as it starts and stops, and runs no animation
// while it is not shown.
// DECISION: no padding, so the indicator is the 48 px of the spec.
import QtQuick
import QtQuick.Shapes
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Design

T.BusyIndicator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0

    contentItem: Component {
        Item {
            id: ring

            readonly property bool animated: ring.visible && control.visible && !Motion.reduced
            property real sweep: 270

            implicitWidth: 48
            implicitHeight: 48
            opacity: control.running ? 1 : 0
            visible: opacity > 0

            Behavior on opacity {
                NumberAnimation { duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
            }

            Shape {
                id: arc
                objectName: "glyph"
                anchors.fill: parent
                rotation: 0
                opacity: 1

                ShapePath {
                    strokeColor: MaterialTheme.primary
                    // Inside the box: the stroke is centred on the path.
                    strokeWidth: 4
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap

                    PathAngleArc {
                        centerX: ring.width / 2
                        centerY: ring.height / 2
                        radiusX: Math.min(ring.width, ring.height) / 2 - 2
                        radiusY: Math.min(ring.width, ring.height) / 2 - 2
                        startAngle: -90
                        sweepAngle: ring.sweep
                    }
                }

                RotationAnimation on rotation {
                    running: ring.animated
                    from: 0
                    to: 360
                    duration: 1400
                    loops: Animation.Infinite
                    onRunningChanged: if (!running) arc.rotation = 0
                }
                SequentialAnimation on opacity {
                    running: ring.visible && control.visible && Motion.reduced
                    loops: Animation.Infinite
                    onRunningChanged: if (!running) arc.opacity = 1
                    NumberAnimation { to: 0.4; duration: 800; easing.type: Easing.InOutSine }
                    NumberAnimation { to: 1; duration: 800; easing.type: Easing.InOutSine }
                }
            }

            // The arc grows and shrinks as it turns.
            SequentialAnimation {
                running: ring.animated
                loops: Animation.Infinite
                onRunningChanged: if (!running) ring.sweep = 270
                NumberAnimation {
                    target: ring
                    property: "sweep"
                    from: 20
                    to: 270
                    duration: 700
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: M3.standard
                }
                NumberAnimation {
                    target: ring
                    property: "sweep"
                    from: 270
                    to: 20
                    duration: 700
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: M3.standard
                }
            }
        }
    }
}
