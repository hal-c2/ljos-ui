// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of this control) and Apple's Human Interface Guidelines
// ("Toolbars"). The look is the spec in impl/README.md.
import QtQuick
import QtQuick.Controls.macOS.impl
import QtQuick.Templates as T

T.ToolBar {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    horizontalPadding: 8
    spacing: 8

    background: Component {
        Rectangle {
            implicitHeight: 38
            color: control.look.windowBackground

            // The line toward the content: below a header, above a footer.
            Rectangle {
                width: parent.width
                height: 1
                y: control.position === T.ToolBar.Footer ? 0 : parent.height - 1
                color: control.look.separator
            }
        }
    }
}
