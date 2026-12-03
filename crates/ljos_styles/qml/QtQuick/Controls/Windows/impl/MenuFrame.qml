// The Windows style of Ljós (QtQuick.Controls.Windows):
// what a menu, a combo box's list, a popup and a
// tooltip are drawn on, a drawing of our own (CLEAN_ROOM.md) after the Qt
// Windows style's screenshots (https://doc.qt.io/qt-6/qtquickcontrols-windows.html)
// and Windows' menus (https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus):
// the field's colour in a gray 1-pixel edge, square, with a short soft
// shadow to the bottom right.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Effects

Item {
    id: frame

    // The popup it is drawn for (a menu, a combo box's list, a tooltip):
    // its palette gives the colours.
    property T.Popup control

    property color color: WindowsStyle.field(frame.control.palette)
    property bool shadowed: true

    implicitWidth: 120
    implicitHeight: WindowsStyle.menuItemHeight

    RectangularShadow {
        visible: frame.shadowed
        x: surface.x
        y: surface.y
        width: surface.width
        height: surface.height
        offset.x: 2
        offset.y: 2
        blur: 6
        color: Qt.rgba(0, 0, 0, WindowsStyle.dark(frame.control.palette) ? 0.5 : 0.25)
    }

    Rectangle {
        id: surface
        width: parent.width
        height: parent.height
        color: frame.color
        border.width: 1
        border.color: WindowsStyle.border(frame.control.palette)
    }
}
