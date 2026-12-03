// Ljos.Controls.Windows (docs/research/native-styles.md): Pane with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: the window colour with the 11px margins of a dialog. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout.
import QtQuick
import QtQuick.Templates as T

T.Pane {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: WindowsTheme.margin

    background: Component {
        Rectangle {
            color: WindowsTheme.window
        }
    }
}
