// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("The menu bar", "Menus").
//
// The menu bar is 24 points high, in the window's background, its titles
// in a row.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.MenuBar {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: 0

    delegate: MenuBarItem {}

    contentItem: Component {
        Row {
            spacing: control.spacing
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: 24
            color: control.look.windowBackground
        }
    }
}
