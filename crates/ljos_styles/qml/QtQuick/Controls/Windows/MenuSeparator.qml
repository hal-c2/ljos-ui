// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the MenuSeparator page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus (CLEAN_ROOM.md).
// A 1-pixel line with 2 pixels above and below it, in the separator colour.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.MenuSeparator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    topPadding: 2
    bottomPadding: 2
    leftPadding: 2
    rightPadding: 2

    contentItem: Component {
        Rectangle {
            implicitWidth: 188
            implicitHeight: 1
            color: WindowsStyle.separator(control.palette)
        }
    }
}
