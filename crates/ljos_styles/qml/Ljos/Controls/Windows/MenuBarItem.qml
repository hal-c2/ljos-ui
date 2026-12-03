// Ljos.Controls.Windows (docs/research/native-styles.md): MenuBarItem with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: the title of a menu of a bar, flat until the pointer is over it, the keyboard is on it or its menu is open (`highlighted`), then on the hover fill inside a 1px highlight border. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

T.MenuBarItem {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // 8px each side of the title (cmd-menus).
    padding: 2
    leftPadding: WindowsTheme.spacing + 1
    rightPadding: WindowsTheme.spacing + 1
    spacing: WindowsTheme.spacing

    icon.width: WindowsTheme.iconSize
    icon.height: WindowsTheme.iconSize
    icon.color: control.enabled ? WindowsTheme.windowText : WindowsTheme.grayText

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: Qt.AlignLeft | Qt.AlignVCenter
            icon: control.icon
            text: control.text
            font: control.font
            color: control.enabled ? WindowsTheme.windowText : WindowsTheme.grayText
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: WindowsTheme.controlHeight
            implicitHeight: WindowsTheme.menuItemHeight
            readonly property bool lit: control.enabled && (control.highlighted || control.hovered)
            color: lit ? WindowsTheme.hoverFill : "transparent"
            border.width: lit ? 1 : 0
            border.color: WindowsTheme.highlight
        }
    }
}
