// Material's busy ring (impl/README.md, "Metrics"; Material 3's circular
// progress indicator, m3.material.io/components/progress-indicators/specs):
// a stroke 4 arc of `color` a little under three quarters round, turning
// while `running`. A drawing of our own (CLEAN_ROOM.md) under the name and
// properties Qt's QtQuick.Controls.Material.impl has, so a file written for
// Qt that draws its own indicator with it loads here (measured on qml6
// 6.11: black and stopped unless set, and no size of its own).
// DECISION: under reduced motion (Ljos.Design's Motion.reduced) the arc does
// not turn: the ring is a still three-quarter arc whose opacity pulses
// slowly.
import QtQuick
import QtQuick.Shapes
import Ljos.Design

Item {
    id: ring

    property color color: "#000000"
    property bool running: false

    // The arc, turning as a whole.
    Item {
        id: arc
        width: ring.width
        height: ring.height

        Shape {
            anchors.fill: parent
            ShapePath {
                strokeWidth: 4
                strokeColor: ring.color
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
            running: ring.running && ring.visible && !Motion.reduced
        }
    }

    // Reduced motion: a slow pulse in place of the turn.
    SequentialAnimation {
        running: ring.running && ring.visible && Motion.reduced
        loops: Animation.Infinite
        NumberAnimation { target: arc; property: "opacity"; from: 1; to: 0.4; duration: 900 }
        NumberAnimation { target: arc; property: "opacity"; from: 0.4; to: 1; duration: 900 }
    }
}
