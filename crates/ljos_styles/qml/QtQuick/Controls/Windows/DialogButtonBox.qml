// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the DialogButtonBox page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-command-buttons.
// Buttons side by side at the right, 7 pixels apart, 11 pixels from the edges (vis-layout's margins).
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.DialogButtonBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: WindowsStyle.spacing
    padding: WindowsStyle.margin
    // Windows keeps its buttons at their own width, at the right.
    alignment: Qt.AlignRight

    delegate: Button {}

    background: Component {
        Rectangle {
            implicitHeight: WindowsStyle.controlHeight + 2 * WindowsStyle.margin
            color: WindowsStyle.window(control.palette)
        }
    }
}
