// Ljos.Controls.Windows (docs/research/native-styles.md): MenuBar with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a bar of menus on the window colour with a separator line under it. It takes the keyboard as one stop of the tab chain and answers the keys of WAI-ARIA's menubar pattern (`menubarKeys`). Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus.
import QtQuick
import QtQuick.Templates as T

T.MenuBar {
    id: control

    menubarKeys: true
    // Tab reaches it, as a click does.
    focusPolicy: Qt.StrongFocus

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Titles touch, each with its own 8px of padding (MenuBarItem).
    padding: 0
    spacing: 0

    delegate: MenuBarItem {}

    contentItem: Component {
        Row {
            spacing: control.spacing
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: WindowsTheme.menuItemHeight
            color: WindowsTheme.window

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 1
                y: parent.height - 1
                color: WindowsTheme.separator
            }
        }
    }
}
