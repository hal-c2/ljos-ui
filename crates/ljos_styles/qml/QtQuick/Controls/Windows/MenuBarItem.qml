// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the MenuBarItem page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus (CLEAN_ROOM.md).
// The text with 8 pixels either side; the item under the pointer or with its
// menu open has the hover fill in a 1-pixel highlight edge.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.MenuBarItem {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    topPadding: 0
    bottomPadding: 0
    leftPadding: 8
    rightPadding: 8
    spacing: WindowsStyle.spacingSmall

    icon.width: WindowsStyle.iconSize
    icon.height: WindowsStyle.iconSize

    font.pixelSize: WindowsStyle.fontSize

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: Qt.AlignLeft
            icon: control.icon
            text: control.text
            font: control.font
            color: control.enabled ? WindowsStyle.windowText(control.palette)
                                   : WindowsStyle.grayText(control.palette)
        }
    }

    // The item under the pointer, or the one whose menu is open.
    background: Component {
        Rectangle {
            implicitWidth: 40
            implicitHeight: WindowsStyle.menuItemHeight
            visible: control.enabled && control.highlighted
            color: WindowsStyle.hoverFill(control.palette)
            border.width: 1
            border.color: WindowsStyle.highlight(control.palette)
        }
    }
}
