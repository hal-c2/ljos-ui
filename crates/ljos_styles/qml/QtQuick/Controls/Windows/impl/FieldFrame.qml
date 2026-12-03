// The Windows style of Ljós (QtQuick.Controls.Windows):
// a text box's frame, a drawing of our own
// (CLEAN_ROOM.md) after Windows' text boxes
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-text-boxes)
// and the Qt Windows style's screenshots
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html): the field's
// colour in a gray 1-pixel edge, darker under the pointer, the highlight
// while it has focus. 23 pixels high for one line.
import QtQuick

Rectangle {
    // An Item, not a Control: a TextField and a TextArea are not Controls.
    property Item control
    // Red edge for a field that holds a wrong value.
    property bool invalid: false

    implicitWidth: 120
    implicitHeight: WindowsStyle.controlHeight
    radius: WindowsStyle.radius
    color: control && !control.enabled ? WindowsStyle.window(control.palette) : WindowsStyle.field(control.palette)
    border.width: 1
    border.color: control && !control.enabled ? WindowsStyle.disabledBorder(control.palette)
                  : invalid ? WindowsStyle.danger(control.palette)
                  : control && control.activeFocus ? WindowsStyle.highlight(control.palette)
                  : control && control.hovered ? WindowsStyle.windowText(control.palette)
                  : WindowsStyle.borderStrong(control.palette)
}
