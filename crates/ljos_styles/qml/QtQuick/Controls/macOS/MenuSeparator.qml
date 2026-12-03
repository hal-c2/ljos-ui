// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Menus": separators).
//
// A hairline in the separator colour, 11 points of room round it, 10 in
// from each side.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.MenuSeparator {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    topPadding: 5
    bottomPadding: 5
    leftPadding: 10
    rightPadding: 10

    contentItem: Component {
        Rectangle {
            implicitWidth: 180
            implicitHeight: 1
            color: control.look.separator
        }
    }
}
