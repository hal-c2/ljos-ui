// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-menuseparator.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// menu divider (https://m3.material.io/components/menus/specs).
// A 1 px line of the theme's divider colour with 8 px above and below it.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T

T.MenuSeparator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    verticalPadding: 8

    contentItem: Component {
        Rectangle {
            implicitWidth: 112
            implicitHeight: 1
            color: control.Material.dividerColor
        }
    }
}
