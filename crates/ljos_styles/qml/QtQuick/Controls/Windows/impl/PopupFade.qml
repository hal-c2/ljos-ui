// The Windows style of Ljós (QtQuick.Controls.Windows): how a menu, a
// popup or a combo box's list comes in, a short fade as Windows' menus
// fade in (https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus).
// It goes at once, as Windows' menus close.
import QtQuick

Transition {
    NumberAnimation { property: "opacity"; from: 0; to: 1; duration: WindowsStyle.menuIn; easing.type: Easing.OutCubic }
}
