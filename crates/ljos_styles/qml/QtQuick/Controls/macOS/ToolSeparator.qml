// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of this control) and Apple's Human Interface Guidelines
// ("Toolbars": separators). The look is the spec in impl/README.md.
import QtQuick
import QtQuick.Controls.macOS.impl
import QtQuick.Templates as T

T.ToolSeparator {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // More room across the line than along it.
    horizontalPadding: vertical ? 6 : 2
    verticalPadding: vertical ? 2 : 6

    contentItem: Component {
        Rectangle {
            implicitWidth: control.vertical ? 1 : 16
            implicitHeight: control.vertical ? 16 : 1
            color: control.look.separator
        }
    }
}
