// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-dial.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// slider specs (https://m3.material.io/components/sliders/specs), which M3
// has no dial for.
//
// DECISION: a dial is a slider bent round: a 4 px track arc in
// onSurfaceVariant at 38 % from `startAngle` to `endAngle`, the accent over
// it up to the value, and the Slider's 13 handle (impl/SliderHandle.qml, with
// its 40 state layer) at the value's angle. Drawn with a Shape and
// PathAngleArc; round caps. Nothing animates, so reduced motion changes
// nothing here.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.Dial {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    readonly property bool __dark: control.Material.theme === Material.Dark
    // The dial's square side, which its parts are measured by.
    readonly property real side: Math.min(width, height)
    // Where the middle of the track and of the handle runs.
    readonly property real reach: Math.max(0, side / 2 - 8)

    background: Component {
        Item {
            implicitWidth: 100
            implicitHeight: 100
            x: (control.width - width) / 2
            y: (control.height - height) / 2
            width: control.side
            height: control.side

            Shape {
                anchors.fill: parent

                // The whole sweep, faint.
                ShapePath {
                    strokeWidth: 4
                    strokeColor: control.enabled ? M3.alpha(M3.onSurfaceVariant(control.__dark), 0.38)
                                                 : M3.disabledContainer(control.__dark)
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathAngleArc {
                        centerX: control.side / 2
                        centerY: control.side / 2
                        radiusX: control.reach
                        radiusY: control.reach
                        // QML's angles start at three o'clock; the dial's at twelve.
                        startAngle: control.startAngle - 90
                        sweepAngle: control.endAngle - control.startAngle
                    }
                }

                // Up to the value.
                ShapePath {
                    strokeWidth: 4
                    strokeColor: control.enabled ? control.Material.accent : M3.disabledContent(control.__dark)
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathAngleArc {
                        centerX: control.side / 2
                        centerY: control.side / 2
                        radiusX: control.reach
                        radiusY: control.reach
                        startAngle: control.startAngle - 90
                        sweepAngle: control.angle - control.startAngle
                    }
                }
            }
        }
    }

    handle: Component {
        SliderHandle {
            readonly property real turn: control.angle * Math.PI / 180
            x: control.width / 2 + Math.sin(turn) * control.reach - width / 2
            y: control.height / 2 - Math.cos(turn) * control.reach - height / 2
            size: 13
            handleColor: control.enabled ? control.Material.accent
                                         : M3.blend(control.Material.background, M3.onSurface(control.__dark), M3.disabledContentOpacity)
            pressed: control.pressed
            hovered: control.hovered
            focused: control.visualFocus
        }
    }
}
