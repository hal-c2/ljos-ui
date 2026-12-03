// Ljos.Controls.Windows: what a menu, a combo box's list, a popup and a
// tooltip are drawn on, a drawing of our own (CLEAN_ROOM.md) after the Qt
// Windows style's screenshots (https://doc.qt.io/qt-6/qtquickcontrols-windows.html)
// and Windows' menus (https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus):
// the field's colour in a gray 1-pixel edge, square, with a short soft
// shadow to the bottom right.
import QtQuick
import QtQuick.Effects
import Ljos.Controls.Windows

Item {
    id: frame

    property color color: WindowsTheme.field
    property bool shadowed: true

    implicitWidth: 120
    implicitHeight: WindowsTheme.menuItemHeight

    RectangularShadow {
        visible: frame.shadowed
        x: surface.x
        y: surface.y
        width: surface.width
        height: surface.height
        offset.x: 2
        offset.y: 2
        blur: 6
        color: Qt.rgba(0, 0, 0, WindowsTheme.dark ? 0.5 : 0.25)
    }

    Rectangle {
        id: surface
        width: parent.width
        height: parent.height
        color: frame.color
        border.width: 1
        border.color: WindowsTheme.border
    }
}
