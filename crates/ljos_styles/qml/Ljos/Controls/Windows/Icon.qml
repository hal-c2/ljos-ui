// Ljos.Controls.Windows (docs/research/native-styles.md): Icon with Ljos.Controls' API (its file says what each member is for). Windows has no icon set of its own to draw from here, so it is Ljos.Controls' stroked icon with the Windows size and text colour as defaults. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts.
import QtQuick
import Ljos.Controls as Base

Base.Icon {
    size: WindowsTheme.iconSize
    color: WindowsTheme.windowText
}
