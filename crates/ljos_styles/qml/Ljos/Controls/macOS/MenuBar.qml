// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the menu bar, 24 points high
// on the window's background with a separator under it, the same API as
// Ljos.Controls' MenuBar: one stop of the tab chain that answers the keys of
// WAI-ARIA's menubar pattern (`menubarKeys`). CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("The menu bar") and
// QtQuick/Controls/macOS/impl/README.md.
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

    padding: 0
    leftPadding: MacOSTheme.spacingSmall
    rightPadding: MacOSTheme.spacingSmall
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
            color: MacOSTheme.windowBackground

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 1
                y: parent.height - 1
                color: MacOSTheme.separator
            }
        }
    }
}
