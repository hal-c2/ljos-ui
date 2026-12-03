// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the Label page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts.
// Text in the window text colour, 12 pixels (Segoe UI 9 points); the family comes from the platform.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.Label {
    id: control

    font.pixelSize: WindowsStyle.fontSize
    color: control.enabled ? WindowsStyle.windowText(control.palette)
                           : WindowsStyle.grayText(control.palette)
}
