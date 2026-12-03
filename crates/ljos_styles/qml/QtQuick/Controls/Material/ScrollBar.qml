// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-scrollbar.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// public guidance on scrolling surfaces (https://m3.material.io/foundations).
//
// A handle of full radius, 4 px thick at rest and 8 while the pointer is on
// the bar or holds it, in onSurfaceVariant at 38 % (60 % held). It shows
// while the bar is in use and fades a while after: at once it would flicker
// between the notches of a wheel.
// DECISION: under reduced motion (Ljos.Design's Motion.reduced) it does not
// grow: it stays 4 thick and a hover or a press changes its opacity only;
// the fade-out stays.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Design

T.ScrollBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    readonly property bool __dark: control.Material.theme === Material.Dark

    padding: 2
    hoverEnabled: true
    visible: control.policy !== T.ScrollBar.AlwaysOff
    // A handle is never shorter than the bar is thick.
    minimumSize: orientation === Qt.Horizontal ? height / width : width / height

    // The bar has room for the thick handle; the handle in it is as thick as
    // the state says, at the edge away from the content.
    contentItem: Component {
        Item {
            id: lane

            readonly property bool shown: control.policy === T.ScrollBar.AlwaysOn
                                          || ((control.active || control.hovered) && control.size < 1.0)
            readonly property bool wide: (control.hovered || control.pressed) && !Motion.reduced
            readonly property real thick: wide ? 8 : 4

            implicitWidth: 8
            implicitHeight: 8
            opacity: 0.0

            onShownChanged: {
                if (shown) {
                    fade.stop()
                    opacity = 1.0
                } else {
                    fade.restart()
                }
            }
            Component.onCompleted: if (shown) opacity = 1.0

            SequentialAnimation {
                id: fade
                PauseAnimation { duration: 450 }
                NumberAnimation { target: lane; property: "opacity"; to: 0.0; duration: 200 }
            }

            Rectangle {
                readonly property bool vertical: control.orientation === Qt.Vertical
                x: vertical ? (control.mirrored ? 0 : lane.width - width) : 0
                y: vertical ? 0 : lane.height - height
                width: vertical ? lane.thick : lane.width
                height: vertical ? lane.height : lane.thick
                radius: Math.min(width, height) / 2
                color: M3.alpha(M3.onSurfaceVariant(control.__dark),
                                control.pressed ? 0.6 : (control.hovered && Motion.reduced) ? 0.5 : 0.38)
                Behavior on width {
                    enabled: !Motion.reduced
                    NumberAnimation { duration: M3.short2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                }
                Behavior on height {
                    enabled: !Motion.reduced
                    NumberAnimation { duration: M3.short2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                }
                Behavior on color { ColorAnimation { duration: M3.short2 } }
            }
        }
    }
}
