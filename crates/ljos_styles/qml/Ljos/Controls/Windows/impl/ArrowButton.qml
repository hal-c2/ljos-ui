// Ljos.Controls.Windows: a square button with an arrow on it, the ends of
// a classic scroll bar and the halves of a spin box's up-down control, a
// drawing of our own (CLEAN_ROOM.md) after the Qt Windows style's
// screenshots (https://doc.qt.io/qt-6/qtquickcontrols-windows.html) and
// Windows' scroll bars and spin controls
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-scroll-bars,
// https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-spin-controls).
// The face is flat until the pointer is over it, then the button face;
// held down, the pressed face; the arrow darkens with it.
import QtQuick
import Ljos.Controls.Windows

Rectangle {
    id: button

    property int direction: Qt.UpArrow
    property bool hovered: false
    property bool pressed: false
    // Whether the control is enabled; not `enabled`, which the part has
    // as an Item and would turn off its own drawing.
    property bool live: true
    // A spin box's halves sit on a button face of their own; a scroll
    // bar's ends sit on its track.
    property bool raised: false

    implicitWidth: WindowsTheme.scrollBarSize
    implicitHeight: WindowsTheme.scrollBarSize
    color: !live ? (raised ? WindowsTheme.disabledFace : "transparent")
           : pressed ? WindowsTheme.buttonPressed
           : hovered ? WindowsTheme.buttonHover
           : raised ? WindowsTheme.buttonFace : "transparent"
    border.width: raised || hovered || pressed ? 1 : 0
    border.color: !live ? WindowsTheme.disabledBorder
                  : pressed ? WindowsTheme.highlightPressed
                  : hovered ? WindowsTheme.highlight : WindowsTheme.border

    Arrow {
        x: Math.round((parent.width - width) / 2)
        y: Math.round((parent.height - height) / 2)
        direction: button.direction
        size: Math.max(5, Math.min(WindowsTheme.arrowSize, Math.min(parent.width, parent.height) - 6))
        color: !button.live ? WindowsTheme.grayText
               : button.pressed ? WindowsTheme.windowText : WindowsTheme.glyph
    }
}
