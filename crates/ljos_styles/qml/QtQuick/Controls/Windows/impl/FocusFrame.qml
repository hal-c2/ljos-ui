// The Windows style of Ljós (QtQuick.Controls.Windows):
// the dotted focus rectangle Windows draws inside a
// control that the keyboard reached, a drawing of our own (CLEAN_ROOM.md)
// after the Qt Windows style's screenshots
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html) and Microsoft's
// guidance that keyboard focus is always shown
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/inter-keyboard).
// One pixel on, one off: Ljós's dashed border (`border.dash`).
import QtQuick
import QtQuick.Templates as T

Rectangle {

    // The control it is drawn for: its palette gives the colours.
    property T.Control control
    // How far inside the control's edge it is drawn.
    property real inset: 3
    x: inset
    y: inset
    width: parent ? parent.width - 2 * inset : 0
    height: parent ? parent.height - 2 * inset : 0
    color: "transparent"
    border.width: 1
    border.color: WindowsStyle.focus(control.palette)
    border.dash: [1, 1]
}
