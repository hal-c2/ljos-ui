// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' scroll bar, with the same members, drawn as WinUI 3's
// scroll bar. Sources: Microsoft's public scroll-controls page
// (learn.microsoft.com/windows/apps/design/controls/scroll-controls: the
// thin indicator that widens into the full bar under the pointer), the
// colour page (ControlStrongFill) and this repository's Ljos.Controls
// ScrollBar.
//
// A 2 px rounded indicator that grows to 6 px while the pointer is on the
// bar or it is dragged; the growing is a movement, so it is none with
// reduced motion. The indicator shows while the view is scrolled and
// fades a while after; a fade moves nothing, so reduced motion keeps it.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent

T.ScrollBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 2
    hoverEnabled: true
    visible: host.policy !== T.ScrollBar.AlwaysOff
    // A handle is never shorter than the bar is thick.
    minimumSize: orientation === Qt.Horizontal ? height / width : width / height

    contentItem: Component {
        Rectangle {
            id: handle

            readonly property bool shown: host.policy === T.ScrollBar.AlwaysOn
                                          || (host.active && host.size < 1.0)
            // 2 px at rest, 6 px under the pointer or held, on a bar the
            // pointer can take hold of.
            property real thickness: host.interactive && (host.hovered || host.pressed) ? 6 : 2

            implicitWidth: thickness
            implicitHeight: thickness
            radius: Math.min(width, height) / 2
            color: FluentTheme.controlStrongFill
            opacity: 0

            Behavior on thickness {
                NumberAnimation {
                    duration: FluentTheme.moveDuration(FluentTheme.fastDuration)
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: FluentTheme.decelerate
                }
            }

            onShownChanged: {
                if (shown) {
                    fade.stop()
                    opacity = 1
                } else {
                    fade.restart()
                }
            }
            Component.onCompleted: if (shown) opacity = 1

            SequentialAnimation {
                id: fade
                PauseAnimation { duration: 600 }
                NumberAnimation {
                    target: handle
                    property: "opacity"
                    to: 0
                    duration: FluentTheme.fastDuration
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: FluentTheme.decelerate
                }
            }
        }
    }

    // The track, only while the pointer is on an interactive bar.
    background: Component {
        Rectangle {
            radius: Math.min(width, height) / 2
            color: FluentTheme.controlFill
            visible: host.interactive && (host.hovered || host.pressed)
                     && host.size < 1.0
        }
    }
}
