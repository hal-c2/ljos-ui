// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-tooltip.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// plain tooltip (https://m3.material.io/components/tooltips/specs).
//
// inverseSurface with inverseOnSurface text of 12 px, 24 high, 8 px of
// padding at the sides, the extra small shape (4). It fades in and out over
// 150 ms (under reduced motion too: a fade is allowed).
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

T.ToolTip {
    id: control

    // Above the middle of what it is about.
    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 4

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 8
    horizontalPadding: 8
    verticalPadding: 4

    enter: Transition {
        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: M3.short3 }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; from: 1; to: 0; duration: M3.short3 }
    }

    contentItem: Component {
        Text {
            text: control.text
            font.family: control.font.family
            font.pixelSize: 12
            wrapMode: Text.Wrap
            color: M3.inverseOnSurface(control.Material.theme === Material.Dark)
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: 24
            radius: M3.radiusOr(control.Material.roundedScale, M3.shapeExtraSmall, height)
            color: M3.inverseSurface(control.Material.theme === Material.Dark)
        }
    }
}
