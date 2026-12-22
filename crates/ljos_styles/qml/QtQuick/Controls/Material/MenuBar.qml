// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-menubar.html and Material 3's
// menu specs (https://m3.material.io/components/menus/specs).
//
// A row of menu bar items on the surface-container colour, 48 high.
import QtQuick
import QtQuick.Controls.Material
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.MenuBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Qt 6.11: a bar has a padding for each side of its own, so `padding` and
    // its two halves do nothing; `leftPadding` and the others do.
    leftPadding: 0
    rightPadding: 0
    topPadding: 0
    bottomPadding: 0

    delegate: MenuBarItem {}

    contentItem: Component {
        Row {
            spacing: control.spacing
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: control.Material.delegateHeight
            color: M3.surfaceContainer(control.Material.theme === Material.Dark)
        }
    }
}
