// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-drawer.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// navigation drawer (https://m3.material.io/components/navigation-drawer/specs),
// with the shade features/controls/overlay-shade.feature measured on qml6.
//
// A sheet of surfaceContainerLow rounded (16) on the side that faces the
// page, at elevation level 3 (6 dp) while modal and flat when it is not.
// It slides in over 300 ms (emphasized decelerate) and out over 200 ms
// (emphasized accelerate); under reduced motion it does not slide, it fades.
// DECISION: the shade has no Behavior of its own (the partial's form): the
// drawer's position drives its opacity, as it comes and goes with it.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Design

T.Drawer {
    id: control

    T.Overlay.modal: Rectangle {
        color: control.Material.theme === Material.Dark ? "#99fafafa" : "#99303030"
    }
    T.Overlay.modeless: Rectangle {
        color: control.Material.theme === Material.Dark ? "#99fafafa" : "#99303030"
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    enter: Transition {
        NumberAnimation {
            property: "position"; to: 1.0
            duration: Motion.reduced ? 0 : M3.medium2
            easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate
        }
        // Reduced motion: no slide, the sheet fades in whole.
        NumberAnimation {
            property: "opacity"; from: Motion.reduced ? 0 : 1; to: 1
            duration: Motion.reduced ? M3.short4 : 0
        }
    }
    exit: Transition {
        NumberAnimation {
            property: "position"; to: 0.0
            duration: Motion.reduced ? 0 : M3.short4
            easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedAccelerate
        }
        NumberAnimation {
            property: "opacity"; to: Motion.reduced ? 0 : 1
            duration: Motion.reduced ? M3.short3 : 0
        }
    }

    background: Component {
        Rectangle {
            readonly property real round: M3.radiusOr(control.Material.roundedScale, M3.shapeLarge, 4 * M3.shapeLarge)
            // Rounded where the sheet meets the page, square at the window's edge.
            topLeftRadius: control.edge === Qt.RightEdge || control.edge === Qt.BottomEdge ? round : 0
            topRightRadius: control.edge === Qt.LeftEdge || control.edge === Qt.BottomEdge ? round : 0
            bottomLeftRadius: control.edge === Qt.RightEdge || control.edge === Qt.TopEdge ? round : 0
            bottomRightRadius: control.edge === Qt.LeftEdge || control.edge === Qt.TopEdge ? round : 0
            color: M3.surfaceContainerLow(control.Material.theme === Material.Dark)

            ElevationShadow {
                z: -1
                width: parent.width
                height: parent.height
                radius: parent.round
                dark: control.Material.theme === Material.Dark
                elevation: control.modal ? 6 : 0
            }
        }
    }
}
