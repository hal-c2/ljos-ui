// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the ToolSeparator page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-toolbars.
// A 1-pixel separator line with 2 pixels of room each side.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.ToolSeparator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 2

    contentItem: Component {
        Rectangle {
            implicitWidth: control.vertical ? 1 : WindowsStyle.controlHeight
            implicitHeight: control.vertical ? WindowsStyle.controlHeight : 1
            color: WindowsStyle.separator(control.palette)
        }
    }
}
