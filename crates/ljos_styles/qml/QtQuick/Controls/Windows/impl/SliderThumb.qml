// The Windows style of Ljós (QtQuick.Controls.Windows):
// a trackbar's thumb, a drawing of our own
// (CLEAN_ROOM.md) after the Qt Windows style's screenshot of its "Audio"
// sliders (https://doc.qt.io/qt-6/qtquickcontrols-windows.html) and
// Windows' sliders, whose guidance keeps the indicator at its default
// size (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-sliders):
// a slim upright plate, 11 by 21, in the highlight; darker under the
// pointer, the pressed face while held, gray when disabled. Laid on its
// side for a vertical slider. The dotted focus rectangle goes round it.
import QtQuick
import QtQuick.Templates as T

Rectangle {
    id: thumb

    // The control it is drawn for: its palette gives the colours.
    property T.Control control

    property bool horizontal: true
    property bool hovered: false
    property bool pressed: false
    // Whether the control is enabled; not `enabled`, which the part has
    // as an Item and would turn off its own drawing.
    property bool live: true
    property bool showsFocus: false

    implicitWidth: horizontal ? WindowsStyle.thumbWidth : WindowsStyle.thumbHeight
    implicitHeight: horizontal ? WindowsStyle.thumbHeight : WindowsStyle.thumbWidth
    radius: Math.min(width, height) / 2 > 4 ? 2 : 0
    color: !live ? WindowsStyle.disabledBorder(thumb.control.palette)
           : pressed ? WindowsStyle.buttonPressed(thumb.control.palette)
           : hovered ? WindowsStyle.windowText(thumb.control.palette) : WindowsStyle.highlight(thumb.control.palette)
    border.width: pressed ? 1 : 0
    border.color: WindowsStyle.highlightPressed(thumb.control.palette)

    FocusFrame {
        control: thumb.control
        inset: -3
        visible: thumb.showsFocus
    }
}
