// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the ToolBar page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-toolbars.
// The window colour with a 1-pixel separator line under a header and over a footer.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.ToolBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: 2

    background: Component {
        Rectangle {
            // A 23-pixel button, 2 pixels round it and the line.
            implicitHeight: WindowsStyle.controlHeight + 5
            color: WindowsStyle.window(control.palette)

            Rectangle {
                width: parent.width
                height: 1
                y: control.position === T.ToolBar.Header ? parent.height - 1 : 0
                color: WindowsStyle.separator(control.palette)
            }
        }
    }
}
