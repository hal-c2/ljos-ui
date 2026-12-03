// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-frame.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// outlined card (https://m3.material.io/components/cards/specs).
//
// An outline of the theme's frame colour, 1 px, with the extra small shape
// (4) and nothing inside it.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

T.Frame {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: 12

    background: Component {
        Rectangle {
            radius: M3.radiusOr(control.Material.roundedScale, M3.shapeExtraSmall, height)
            color: "transparent"
            border.width: 1
            border.color: control.Material.frameColor
        }
    }
}
