// Ljos.Controls.Windows (docs/research/native-styles.md): MenuSeparator with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a 1px separator line with 2px above and below it. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus.
import QtQuick
import QtQuick.Templates as T

T.MenuSeparator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    topPadding: 2
    bottomPadding: 2

    contentItem: Component {
        Rectangle {
            implicitWidth: 188
            implicitHeight: 1
            color: WindowsTheme.separator
        }
    }
}
