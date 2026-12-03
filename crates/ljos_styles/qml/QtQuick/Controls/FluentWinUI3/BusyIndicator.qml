// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// BusyIndicator page, and Microsoft's public WinUI 3 design documentation
// of the progress ring (learn.microsoft.com/windows/apps/design/controls/
// progress-controls): 32 px across, a 4 px accent stroke with round ends.
//
// DECISION: the arc keeps one length (120°) turning round; WinUI's ring
// grows and shrinks it, which a plain rotation does not.
// DECISION: it keeps turning with reduced motion. The ring says "this is
// working", which is a signal about progress and not decoration, and a
// frozen one would read as hung. It runs only while it is shown and busy,
// so a stopped one costs nothing.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.BusyIndicator {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    contentItem: Component {
        Item {
            id: ring

            readonly property var theme: Tokens.of(host.palette)
            readonly property real stroke: 4

            implicitWidth: 32
            implicitHeight: 32
            opacity: host.running ? 1 : 0
            visible: opacity > 0

            // A fade is colour, not movement: it keeps its time.
            Behavior on opacity {
                NumberAnimation { duration: ring.theme.fastDuration }
            }

            Shape {
                anchors.fill: parent

                ShapePath {
                    strokeColor: host.enabled ? ring.theme.accentDefault : ring.theme.accentDisabled
                    strokeWidth: ring.stroke
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap

                    PathAngleArc {
                        centerX: ring.width / 2
                        centerY: ring.height / 2
                        radiusX: (Math.min(ring.width, ring.height) - ring.stroke) / 2
                        radiusY: (Math.min(ring.width, ring.height) - ring.stroke) / 2
                        startAngle: -90
                        sweepAngle: 120
                    }
                }
            }

            RotationAnimator {
                target: ring
                from: 0
                to: 360
                duration: 1333
                loops: Animation.Infinite
                running: ring.visible
            }
        }
    }
}
