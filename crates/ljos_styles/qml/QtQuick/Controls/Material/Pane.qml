// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-pane.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// elevated card (https://m3.material.io/components/cards/specs).
//
// A pane is the theme's background colour; with `Material.elevation` above
// 0 it casts the elevation's shadow. Its corners are square unless the
// `Material.roundedScale` says otherwise.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

T.Pane {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: 12

    background: Component {
        Rectangle {
            radius: M3.radiusOr(control.Material.roundedScale, M3.shapeNone, height)
            color: control.Material.backgroundColor

            ElevationShadow {
                z: -1
                width: parent.width
                height: parent.height
                radius: parent.radius
                dark: control.Material.theme === Material.Dark
                elevation: control.Material.elevation
            }
        }
    }
}
