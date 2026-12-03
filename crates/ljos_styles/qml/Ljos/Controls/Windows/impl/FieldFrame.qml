// Ljos.Controls.Windows: a text box's frame, a drawing of our own
// (CLEAN_ROOM.md) after Windows' text boxes
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-text-boxes)
// and the Qt Windows style's screenshots
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html): the field's
// colour in a gray 1-pixel edge, darker under the pointer, the highlight
// while it has focus. 23 pixels high for one line.
import QtQuick
import Ljos.Controls.Windows

Rectangle {
    // An Item, not a Control: a TextField and a TextArea are not Controls.
    property Item control
    // Red edge for a field that holds a wrong value.
    property bool invalid: false

    implicitWidth: 120
    implicitHeight: WindowsTheme.controlHeight
    radius: WindowsTheme.radius
    color: control && !control.enabled ? WindowsTheme.window : WindowsTheme.field
    border.width: 1
    border.color: control && !control.enabled ? WindowsTheme.disabledBorder
                  : invalid ? WindowsTheme.danger
                  : control && control.activeFocus ? WindowsTheme.highlight
                  : control && control.hovered ? WindowsTheme.windowText
                  : WindowsTheme.borderStrong
}
