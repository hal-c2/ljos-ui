// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-menu.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// menus (https://m3.material.io/components/menus/specs), with the shade
// features/controls/overlay-shade.feature measured on qml6.
//
// surfaceContainer in the extra small shape (4), 8 px above and below the
// rows, 112 to 280 wide, at elevation level 2 (3 dp). The rows are
// `MenuItem`s of this style.
// DECISION: the fill is M3's surfaceContainer (no menu colour is attached
// natively); the popup's dialog colour would be M3's higher container.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Design

T.Menu {
    id: control

    // What is under the popup while it dims it: a dark shade in the light
    // theme and a light one in the dark, modal or not. It fades in as the
    // popup opens and out as it closes.
    T.Overlay.modal: Rectangle {
        color: control.Material.theme === Material.Dark ? "#99fafafa" : "#99303030"
        Behavior on opacity { NumberAnimation { duration: 150 } }
    }
    T.Overlay.modeless: Rectangle {
        color: control.Material.theme === Material.Dark ? "#99fafafa" : "#99303030"
        Behavior on opacity { NumberAnimation { duration: 150 } }
    }

    implicitWidth: Math.min(280, Math.max(112,
                            implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding))
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 0
    verticalPadding: 8

    // What an `Action` or a `Menu` declared in the menu is shown as.
    delegate: MenuItem {}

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

    // The items are the rows of `contentModel`; the view scrolls them
    // only when the menu is lower than they are together, which is when
    // its window is.
    contentItem: Component {
        ListView {
            implicitHeight: contentHeight
            model: control.contentModel
            interactive: contentHeight + control.topPadding + control.bottomPadding > control.height
            clip: true
            currentIndex: control.currentIndex

            ScrollIndicator.vertical: ScrollIndicator {}
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 112
            implicitHeight: control.Material.delegateHeight
            radius: M3.radiusOr(control.Material.roundedScale, M3.shapeExtraSmall, height)
            color: M3.surfaceContainer(control.Material.theme === Material.Dark)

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
