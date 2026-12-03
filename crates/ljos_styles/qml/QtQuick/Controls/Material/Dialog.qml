// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-dialog.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// basic dialog (https://m3.material.io/components/dialogs/specs), with the
// shade features/controls/overlay-shade.feature measured on qml6.
//
// The dialog colour in the extra large shape (28), 24 px of padding, a
// headline small title (24 px), 280 to 560 wide, at elevation level 3
// (6 dp). The footer is the style's DialogButtonBox.
// DECISION: the fill is `Material.dialogColor` (Qt's attached colour, M3's
// surfaceContainerHigh in the baseline theme), not a neutral of M3.qml.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Design

T.Dialog {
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

    implicitWidth: Math.min(560, Math.max(280,
                            implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth))
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    padding: 24
    // 16 between the title and the body, as the spec has it.
    topPadding: implicitHeaderHeight > 0 ? 8 : 24
    spacing: 8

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
            radius: M3.radiusOr(control.Material.roundedScale, M3.shapeExtraLarge, height)
            color: control.Material.dialogColor

            ElevationShadow {
                z: -1
                width: parent.width
                height: parent.height
                radius: parent.radius
                dark: control.Material.theme === Material.Dark
                elevation: 6
            }
        }
    }

    header: Component {
        Item {
            property alias text: label.text
            property alias font: label.font

            visible: control.title.length > 0
            implicitWidth: label.implicitWidth + 48
            implicitHeight: label.implicitHeight + 24

            Label {
                id: label
                x: 24
                y: 24
                width: parent.width - 48
                text: control.title
                font.pixelSize: 24
                font.weight: Font.Normal
                color: control.Material.foreground
                elide: Text.ElideRight
            }
        }
    }

    footer: Component {
        DialogButtonBox {
            visible: count > 0
        }
    }
}
