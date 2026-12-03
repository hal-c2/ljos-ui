// The Material 3 look of Ljós's ScrollBar (CLEAN_ROOM.md), written from
// https://m3.material.io/components/scrollbars (the baseline's thin overlay
// bar) and the API of crates/ljos_controls/qml/Ljos/Controls/ScrollBar.qml,
// which it keeps.
//
// A full-radius handle in onSurfaceVariant at .38 (.6 pressed): 4 px thick
// idle, 8 px while hovered or pressed. It shows while the view is scrolled
// and fades a while after; at once it would flicker between the notches of
// a wheel. A fade moves nothing, so reduced motion keeps it; the thickening
// only grows when motion is allowed.
// DECISION: an idle handle is 4 px even where the bar is not `interactive`
// (a touch bar); the track behind it (surfaceContainerHighest at .5) only
// shows under the pointer.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Design

T.ScrollBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // Room for the 8 px handle.
    padding: 2
    hoverEnabled: true
    visible: control.policy !== T.ScrollBar.AlwaysOff
    // A handle is never shorter than the bar is thick.
    minimumSize: orientation === Qt.Horizontal ? height / width : width / height

    contentItem: Component {
        Item {
            id: slot

            readonly property bool wide: control.interactive && (control.hovered || control.pressed)
            readonly property real thickness: wide ? 8 : 4
            readonly property bool shown: control.policy === T.ScrollBar.AlwaysOn
                                          || (control.active && control.size < 1.0)

            implicitWidth: 8
            implicitHeight: 8
            opacity: 0

            onShownChanged: {
                if (shown) {
                    fade.stop()
                    opacity = 1
                } else {
                    fade.restart()
                }
            }
            Component.onCompleted: if (shown) opacity = 1

            // The thin handle sits against the bar's far edge from the view
            // and grows toward it, so a bar on the right grows leftward.
            Rectangle {
                id: handle
                anchors.verticalCenter: control.horizontal ? parent.verticalCenter : undefined
                anchors.horizontalCenter: control.horizontal ? undefined : parent.horizontalCenter
                width: control.horizontal ? parent.width : slot.thickness
                height: control.horizontal ? slot.thickness : parent.height
                radius: Math.min(width, height) / 2
                color: MaterialTheme.alpha(MaterialTheme.onSurfaceVariant, control.pressed ? 0.6 : 0.38)

                Behavior on width {
                    enabled: !Motion.reduced && !control.horizontal
                    NumberAnimation { duration: M3.short2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                }
                Behavior on height {
                    enabled: !Motion.reduced && control.horizontal
                    NumberAnimation { duration: M3.short2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                }
                Behavior on color { ColorAnimation { duration: M3.short2 } }
            }

            SequentialAnimation {
                id: fade
                PauseAnimation { duration: 600 }
                NumberAnimation {
                    target: slot
                    property: "opacity"
                    to: 0
                    duration: M3.short4
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: M3.standard
                }
            }
        }
    }

    // The track, only while the pointer is on an interactive bar.
    background: Component {
        Rectangle {
            radius: Math.min(width, height) / 2
            color: MaterialTheme.alpha(MaterialTheme.surfaceContainerHighest, 0.5)
            visible: control.interactive && (control.hovered || control.pressed)
                     && control.size < 1.0
        }
    }
}
