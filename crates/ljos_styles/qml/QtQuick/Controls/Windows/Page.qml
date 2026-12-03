// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the Page page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout.
// The window colour.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.Page {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    font.pixelSize: WindowsStyle.fontSize

    background: Component {
        Rectangle {
            color: WindowsStyle.window(control.palette)
        }
    }
}
