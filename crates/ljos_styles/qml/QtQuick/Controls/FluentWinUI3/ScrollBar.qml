// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// ScrollBar page, and Microsoft's public WinUI 3 design documentation of
// scroll bars (learn.microsoft.com/windows/apps/design/controls/
// scroll-controls): a thin 2 px indicator that widens to a 6 px rounded
// thumb in ControlStrongFillColorDefault under the pointer or held, with no
// arrows.
//
// DECISION: while it is wide, a faint plate in the flyout's colour lies
// behind the thumb, as WinUI's track does.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.ScrollBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 2
    hoverEnabled: true
    visible: host.policy !== T.ScrollBar.AlwaysOff
    // A thumb is never shorter than the bar is thick.
    minimumSize: orientation === Qt.Horizontal ? height / width : width / height

    // Wide only for a pointer: a bar that only shows what is scrolled stays
    // thin.
    readonly property bool expanded: host.interactive && (host.pressed || host.hovered)

    background: Component {
        Rectangle {
            readonly property var theme: Tokens.of(host.palette)

            radius: Math.min(width, height) / 2
            color: theme.flyoutFill
            opacity: host.expanded ? 0.9 : 0

            Behavior on opacity {
                NumberAnimation { duration: theme.fasterDuration }
            }
        }
    }

    // The thumb. It shows while the bar is in use and fades a while after:
    // at once it would flicker between the notches of a wheel.
    contentItem: Component {
        Item {
            id: handle

            readonly property var theme: Tokens.of(host.palette)
            readonly property bool vertical: host.orientation === Qt.Vertical
            readonly property bool shown: host.policy === T.ScrollBar.AlwaysOn
                                          || (host.active && host.size < 1.0)
                                          || host.expanded

            implicitWidth: 6
            implicitHeight: 6
            opacity: 0.0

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
                PauseAnimation { duration: 450 }
                NumberAnimation { target: handle; property: "opacity"; to: 0.0; duration: 200 }
            }

            Rectangle {
                // Held to the far edge, where WinUI's thin indicator lies.
                property real thickness: host.expanded ? 6 : 2

                width: handle.vertical ? thickness : parent.width
                height: handle.vertical ? parent.height : thickness
                x: handle.vertical ? (host.mirrored ? 0 : parent.width - width) : 0
                y: handle.vertical ? 0 : parent.height - height
                radius: thickness / 2
                color: !host.enabled ? handle.theme.controlStrongFillDisabled : handle.theme.controlStrongFill

                Behavior on thickness {
                    NumberAnimation {
                        duration: Tokens.moveDuration(handle.theme.fastDuration)
                        easing.type: Easing.BezierSpline
                        easing.bezierCurve: handle.theme.decelerate
                    }
                }
            }
        }
    }
}
