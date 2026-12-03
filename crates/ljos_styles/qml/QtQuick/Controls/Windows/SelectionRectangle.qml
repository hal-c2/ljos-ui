// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the SelectionRectangle page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-list-views (CLEAN_ROOM.md).
// A handle is a 9-pixel square on the field colour in a 1-pixel highlight edge.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.SelectionRectangle {
    id: control

    topLeftHandle: Component {
        Rectangle {
            width: 9
            height: 9
            color: WindowsStyle.field(control.palette)
            border.width: 1
            border.color: WindowsStyle.highlight(control.palette)
        }
    }

    bottomRightHandle: Component {
        Rectangle {
            width: 9
            height: 9
            color: WindowsStyle.field(control.palette)
            border.width: 1
            border.color: WindowsStyle.highlight(control.palette)
        }
    }
}
