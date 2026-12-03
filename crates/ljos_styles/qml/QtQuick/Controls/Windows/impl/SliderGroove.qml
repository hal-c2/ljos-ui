// The Windows style of Ljós (QtQuick.Controls.Windows):
// a trackbar's groove and its tick marks, a drawing
// of our own (CLEAN_ROOM.md) after the Qt Windows style's screenshot of
// its "Audio" sliders (https://doc.qt.io/qt-6/qtquickcontrols-windows.html)
// and Windows' sliders
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-sliders:
// "Optional tick marks show values"; under a horizontal slider, to the
// right of a vertical one). A 4-pixel sunken groove in a gray edge. Ticks
// are drawn when `tickCount` is above one; Windows draws the groove
// unfilled, so the value is the thumb's place alone.
import QtQuick
import QtQuick.Templates as T

Item {
    id: groove

    // The control it is drawn for: its palette gives the colours.
    property T.Control control

    property bool horizontal: true
    // Whether the control is enabled; not `enabled`, which the part has
    // as an Item and would turn off its own drawing.
    property bool live: true
    // Where the ticks run: the groove's length less the thumb's, so the
    // first and last are under the thumb's centre at either end.
    property real thumbLength: WindowsStyle.thumbWidth
    property int tickCount: 0
    // Two values the groove covers, as positions from 0 to 1, drawn in
    // the highlight between them; a range slider's selection. Equal, none.
    property real from: 0
    property real to: 0

    implicitWidth: horizontal ? 160 : WindowsStyle.sliderHeight
    implicitHeight: horizontal ? WindowsStyle.sliderHeight : 160

    Rectangle {
        id: track
        x: groove.horizontal ? 0 : Math.round((groove.width - width) / 2)
        y: groove.horizontal ? Math.round((groove.height - height) / 2) : 0
        width: groove.horizontal ? groove.width : WindowsStyle.grooveSize
        height: groove.horizontal ? WindowsStyle.grooveSize : groove.height
        color: WindowsStyle.progressTrack(groove.control.palette)
        border.width: 1
        border.color: groove.live ? WindowsStyle.border(groove.control.palette) : WindowsStyle.disabledBorder(groove.control.palette)

        Rectangle {
            readonly property real lo: Math.min(groove.from, groove.to)
            readonly property real hi: Math.max(groove.from, groove.to)
            visible: hi > lo
            x: groove.horizontal ? groove.thumbLength / 2 + lo * (track.width - groove.thumbLength) : 1
            y: groove.horizontal ? 1 : groove.thumbLength / 2 + lo * (track.height - groove.thumbLength)
            width: groove.horizontal ? (hi - lo) * (track.width - groove.thumbLength) : track.width - 2
            height: groove.horizontal ? track.height - 2 : (hi - lo) * (track.height - groove.thumbLength)
            color: groove.live ? WindowsStyle.highlight(groove.control.palette) : WindowsStyle.grayText(groove.control.palette)
        }
    }

    Repeater {
        model: groove.tickCount > 1 ? groove.tickCount : 0
        delegate: Rectangle {
            required property int index
            readonly property real along: groove.thumbLength / 2
                                          + index * ((groove.horizontal ? groove.width : groove.height)
                                                     - groove.thumbLength) / (groove.tickCount - 1)
            x: groove.horizontal ? Math.round(along) : track.x + track.width + 4
            y: groove.horizontal ? track.y + track.height + 4 : Math.round(along)
            width: groove.horizontal ? 1 : WindowsStyle.tickLength
            height: groove.horizontal ? WindowsStyle.tickLength : 1
            color: groove.live ? WindowsStyle.borderStrong(groove.control.palette) : WindowsStyle.disabledBorder(groove.control.palette)
        }
    }
}
