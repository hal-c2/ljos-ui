// Ljos.Controls.Windows: a trackbar's thumb, a drawing of our own
// (CLEAN_ROOM.md) after the Qt Windows style's screenshot of its "Audio"
// sliders (https://doc.qt.io/qt-6/qtquickcontrols-windows.html) and
// Windows' sliders, whose guidance keeps the indicator at its default
// size (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-sliders):
// a slim upright plate, 11 by 21, in the highlight; darker under the
// pointer, the pressed face while held, gray when disabled. Laid on its
// side for a vertical slider. The dotted focus rectangle goes round it.
import QtQuick
import Ljos.Controls.Windows

Rectangle {
    id: thumb

    property bool horizontal: true
    property bool hovered: false
    property bool pressed: false
    // Whether the control is enabled; not `enabled`, which the part has
    // as an Item and would turn off its own drawing.
    property bool live: true
    property bool showsFocus: false

    implicitWidth: horizontal ? WindowsTheme.thumbWidth : WindowsTheme.thumbHeight
    implicitHeight: horizontal ? WindowsTheme.thumbHeight : WindowsTheme.thumbWidth
    radius: Math.min(width, height) / 2 > 4 ? 2 : 0
    color: !live ? WindowsTheme.disabledBorder
           : pressed ? WindowsTheme.buttonPressed
           : hovered ? WindowsTheme.windowText : WindowsTheme.highlight
    border.width: pressed ? 1 : 0
    border.color: WindowsTheme.highlightPressed

    FocusFrame {
        inset: -3
        visible: thumb.showsFocus
    }
}
