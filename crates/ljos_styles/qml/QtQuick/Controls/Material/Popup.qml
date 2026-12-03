// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// menus and dialogs (https://m3.material.io/components/menus/specs,
// https://m3.material.io/styles/elevation/tokens), with the shade
// features/controls/overlay-shade.feature measured on qml6.
//
// A popup is the theme's dialog colour in the extra small shape (4) at
// elevation level 2 (3 dp). It comes in with a fade and a grow from 0.9
// and goes with a fade; under reduced motion it only fades.
// DECISION: the partial file's 1 px divider border goes (M3 draws a popup
// by its shadow); nothing measured it.
// DECISION: the exit is a 150 ms fade, as Qt's Material has; the dialect has
// none (Ljos.Controls.Material.impl.PopupEnter) because it could swallow
// the next open, and the shade features set their own exit.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Design

T.Popup {
    id: control

    // What is under the popup while it dims it: a dark shade in the light
    // theme and a light one in the dark, modal or not. It fades in as the
    // popup opens and out as it closes (measured: 0.60 alpha, 150 ms).
    T.Overlay.modal: Rectangle {
        color: control.Material.theme === Material.Dark ? "#99fafafa" : "#99303030"
        Behavior on opacity { NumberAnimation { duration: 150 } }
    }
    T.Overlay.modeless: Rectangle {
        color: control.Material.theme === Material.Dark ? "#99fafafa" : "#99303030"
        Behavior on opacity { NumberAnimation { duration: 150 } }
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: 12

    enter: Transition {
        NumberAnimation {
            property: "opacity"; from: 0; to: 1; duration: M3.short4
            easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate
        }
        NumberAnimation {
            property: "scale"; from: Motion.reduced ? 1 : 0.9; to: 1
            duration: Motion.reduced ? 0 : M3.medium2
            easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate
        }
    }
    exit: Transition {
        NumberAnimation {
            property: "opacity"; from: 1; to: 0; duration: M3.short3
            easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standardAccelerate
        }
    }

    background: Component {
        Rectangle {
            radius: M3.radiusOr(control.Material.roundedScale, M3.shapeExtraSmall, height)
            color: control.Material.dialogColor

            ElevationShadow {
                z: -1
                width: parent.width
                height: parent.height
                radius: parent.radius
                dark: control.Material.theme === Material.Dark
                elevation: 3
            }
        }
    }
}
