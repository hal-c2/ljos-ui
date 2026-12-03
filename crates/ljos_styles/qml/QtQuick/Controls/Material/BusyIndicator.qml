// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-busyindicator.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// circular progress indicator specs
// (https://m3.material.io/components/progress-indicators/specs).
//
// A 48 ring, stroke 4, an arc of the accent a little under three quarters
// round it turning while the indicator runs. It fades out when it stops,
// and a stopped one turns nothing.
// DECISION: under reduced motion (Ljos.Design's Motion.reduced) the arc does
// not turn: the ring is a still three-quarter arc whose opacity pulses
// slowly.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Design

T.BusyIndicator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    contentItem: Component {
        Item {
            id: ring

            implicitWidth: 48
            implicitHeight: 48
            opacity: control.running ? 1 : 0
            visible: opacity > 0

            Behavior on opacity {
                NumberAnimation { duration: 250 }
            }

            // The arc, turning as a whole.
            Item {
                id: arc
                width: ring.width
                height: ring.height

                Shape {
                    anchors.fill: parent
                    ShapePath {
                        strokeWidth: 4
                        strokeColor: control.Material.accent
                        fillColor: "transparent"
                        capStyle: ShapePath.RoundCap
                        PathAngleArc {
                            centerX: ring.width / 2
                            centerY: ring.height / 2
                            radiusX: Math.max(0, ring.width / 2 - 2)
                            radiusY: Math.max(0, ring.height / 2 - 2)
                            startAngle: -90
                            sweepAngle: 270
                        }
                    }
                }

                RotationAnimation on rotation {
                    from: 0
                    to: 360
                    duration: 1400
                    loops: Animation.Infinite
                    running: ring.visible && !Motion.reduced
                }
            }

            // Reduced motion: a slow pulse in place of the turn.
            SequentialAnimation {
                running: ring.visible && Motion.reduced
                loops: Animation.Infinite
                NumberAnimation { target: arc; property: "opacity"; from: 1; to: 0.4; duration: 900 }
                NumberAnimation { target: arc; property: "opacity"; from: 0.4; to: 1; duration: 900 }
            }
        }
    }
}
