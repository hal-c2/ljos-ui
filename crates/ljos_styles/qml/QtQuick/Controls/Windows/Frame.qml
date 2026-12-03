// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the Frame page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-group-boxes.
// A 1-pixel border round the content, 11 pixels of room inside (vis-layout's margin).
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.Frame {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: WindowsStyle.margin
    font.pixelSize: WindowsStyle.fontSize

    background: Component {
        Rectangle {
            color: "transparent"
            border.width: 1
            border.color: WindowsStyle.separator(control.palette)
        }
    }
}
