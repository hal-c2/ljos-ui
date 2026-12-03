// Ljos.Controls.Windows (docs/research/native-styles.md): ToolBar with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: the window colour with a 1px separator line on the side that meets the page. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-toolbars.
import QtQuick
import QtQuick.Templates as T

T.ToolBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: WindowsTheme.spacingTiny
    leftPadding: WindowsTheme.spacingSmall
    rightPadding: WindowsTheme.spacingSmall
    spacing: WindowsTheme.spacingTiny

    background: Component {
        Rectangle {
            // A 23px button with 2px above and below it (cmd-toolbars).
            implicitHeight: WindowsTheme.controlHeight + WindowsTheme.spacingSmall
            color: WindowsTheme.window

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 1
                y: control.position === T.ToolBar.Footer ? 0 : parent.height - 1
                color: WindowsTheme.separator
            }
        }
    }
}
