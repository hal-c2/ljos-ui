// Ljos.Controls.Windows: how a menu, a popup or a combo box's list comes
// in, a short fade as Windows' menus fade in
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus), in
// Ljos.Design's duration for a frequent panel. A fade moves nothing, so
// reduced motion keeps it; it goes at once, as Windows' menus close.
import QtQuick
import Ljos.Controls.Windows

Transition {
    NumberAnimation { property: "opacity"; from: 0; to: 1; duration: WindowsTheme.menuIn; easing.type: Easing.OutCubic }
}
