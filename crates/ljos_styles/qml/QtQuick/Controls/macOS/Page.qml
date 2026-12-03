// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Toolbars", "Layout", "Color").
//
// A page is the window's background. A header and a footer are set off
// from the content by a hairline separator, as a toolbar is.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Page {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    background: Component {
        Rectangle {
            color: control.look.windowBackground

            // The lines sit just beyond the header's and the footer's
            // edges, on the page, so an opaque header does not cover them.
            Rectangle {
                visible: control.header && control.header.visible
                x: 0
                y: control.header ? control.header.y + control.header.height : 0
                width: parent.width
                height: 1
                color: control.look.separator
            }
            Rectangle {
                visible: control.footer && control.footer.visible
                x: 0
                y: control.footer ? control.footer.y - 1 : 0
                width: parent.width
                height: 1
                color: control.look.separator
            }
        }
    }
}
