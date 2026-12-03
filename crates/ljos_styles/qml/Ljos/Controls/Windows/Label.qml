// Ljos.Controls.Windows (docs/research/native-styles.md): Label with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: text in the window text colour, gray when disabled. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts.
import QtQuick
import QtQuick.Templates as T

T.Label {
    color: enabled ? WindowsTheme.windowText : WindowsTheme.grayText
    linkColor: WindowsTheme.link
}
