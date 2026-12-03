// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the ApplicationWindow page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout.
// The window colour.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.ApplicationWindow {
    id: window

    color: WindowsStyle.window(window.palette)
}
