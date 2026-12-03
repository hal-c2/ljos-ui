// Ljos.Controls.Windows: a radio button's circle, a drawing of our own
// (CLEAN_ROOM.md) after the Qt Windows style's screenshot of its "Font
// Size" radio buttons (https://doc.qt.io/qt-6/qtquickcontrols-windows.html)
// and Windows' radio buttons
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-radio-buttons):
// a 13-pixel circle in a dark 1-pixel edge on the field's colour, a dot in
// it when checked. Under the pointer the edge and the dot take the
// highlight; held down the circle is tinted toward it.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows

Rectangle {
    id: circle

    property T.AbstractButton control
    readonly property bool hovered: control ? control.enabled && control.hovered : false
    readonly property bool pressed: control ? control.down === true : false

    implicitWidth: WindowsTheme.indicatorSize
    implicitHeight: WindowsTheme.indicatorSize
    radius: width / 2
    color: control && !control.enabled ? WindowsTheme.disabledFace
           : pressed ? WindowsTheme.buttonPressed : WindowsTheme.field
    border.width: 1
    border.color: control && !control.enabled ? WindowsTheme.disabledBorder
                  : hovered || pressed ? WindowsTheme.highlight : WindowsTheme.borderStrong

    Rectangle {
        x: (parent.width - width) / 2
        y: (parent.height - height) / 2
        width: 7
        height: 7
        radius: width / 2
        visible: circle.control && circle.control.checked
        color: circle.control && !circle.control.enabled ? WindowsTheme.grayText
               : circle.hovered || circle.pressed ? WindowsTheme.highlight
               : WindowsTheme.fieldText
    }
}
