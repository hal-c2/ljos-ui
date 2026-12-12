// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' busy indicator, drawn as WinUI 3's indeterminate progress
// ring. Sources: Microsoft's public WinUI 3 progress controls page
// (learn.microsoft.com/windows/apps/design/controls/progress-controls) and
// Fluent 2's spinner guidance (fluent2.design/components/web/react/spinner):
// a 32 px ring, an arc of the accent 4 px thick turning while `running`.
// The arc runs only while the ring is shown and `running`; with reduced
// motion it pulses instead, so the wait still shows without anything
// turning. It fades in and out as it starts and stops.
import QtQuick
import QtQuick.Shapes
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.BusyIndicator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // DECISION: no padding, so the ring is the 32 px WinUI draws.
    padding: 0

    contentItem: Component {
        Item {
            id: ring

            implicitWidth: 32
            implicitHeight: 32
            opacity: control.running ? 1 : 0
            visible: opacity > 0

            // A fade keeps its time with reduced motion; nothing moves.
            Behavior on opacity {
                NumberAnimation { duration: control.FluentLook.scheme.fastDuration }
            }

            Item {
                id: glyph
                objectName: "glyph"
                anchors.centerIn: parent
                width: Math.min(ring.width, ring.height)
                height: width
                rotation: 0
                opacity: 1

                Shape {
                    anchors.fill: parent
                    // The edge stays smooth as it turns.
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeColor: control.enabled ? control.FluentLook.scheme.accentDefault : control.FluentLook.scheme.accentDisabled
                        strokeWidth: 4
                        fillColor: "transparent"
                        capStyle: ShapePath.RoundCap
                        PathAngleArc {
                            centerX: glyph.width / 2
                            centerY: glyph.height / 2
                            radiusX: glyph.width / 2 - 2
                            radiusY: glyph.height / 2 - 2
                            startAngle: -90
                            sweepAngle: 270
                        }
                    }
                }

                RotationAnimation on rotation {
                    running: ring.visible && control.visible && !control.FluentLook.scheme.reducedMotion
                    from: 0
                    to: 360
                    duration: 1600
                    loops: Animation.Infinite
                    // A stopped animation leaves the angle where it was.
                    onRunningChanged: if (!running) glyph.rotation = 0
                }
                SequentialAnimation on opacity {
                    running: ring.visible && control.visible && control.FluentLook.scheme.reducedMotion
                    loops: Animation.Infinite
                    onRunningChanged: if (!running) glyph.opacity = 1
                    NumberAnimation { to: 0.4; duration: 800; easing.type: Easing.InOutSine }
                    NumberAnimation { to: 1; duration: 800; easing.type: Easing.InOutSine }
                }
            }
        }
    }
}
