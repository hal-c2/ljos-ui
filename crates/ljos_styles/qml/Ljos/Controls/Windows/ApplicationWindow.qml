// Ljos.Controls.Windows (docs/research/native-styles.md): ApplicationWindow with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a window on the window colour. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout.
import QtQuick
import QtQuick.Templates as T

T.ApplicationWindow {
    id: window

    color: WindowsTheme.window
}
