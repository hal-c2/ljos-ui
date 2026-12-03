// Ljos.Controls.Windows (docs/research/native-styles.md): Card with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a Frame-like panel on the field colour with a 1px border, no shadow and square corners. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-group-boxes.
import QtQuick
import QtQuick.Templates as T

T.Frame {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: WindowsTheme.margin

    background: Component {
        Rectangle {
            radius: WindowsTheme.radius
            color: WindowsTheme.field
            border.width: 1
            border.color: WindowsTheme.separator
        }
    }
}
