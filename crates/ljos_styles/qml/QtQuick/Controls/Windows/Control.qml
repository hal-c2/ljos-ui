// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the Control page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout.
// Only the structure and the 12-pixel text size of Basic's; a bare control draws nothing.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.Control {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    font.pixelSize: WindowsStyle.fontSize
}
