// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Boxes").
//
// A frame is the HIG's box without a title: a rounded well a shade
// darker than the window, with a hairline edge.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Frame {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: 12

    background: Component {
        Rectangle {
            radius: Aqua.boxRadius
            color: Aqua.alpha(control.look.label, 0.05)
            border.width: 1
            border.color: control.look.separator
        }
    }
}
