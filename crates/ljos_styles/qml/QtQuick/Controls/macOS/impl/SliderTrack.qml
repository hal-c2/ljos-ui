// The macOS style of Ljós (CLEAN_ROOM.md): a slider's track and its tick
// marks, after Apple's Human Interface Guidelines ("Sliders") and the
// screenshots of https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// A thin rounded groove, filled with the accent from its start to the
// knob. With tick marks, short lines stand below a horizontal track (to
// the right of a vertical one), evenly spaced from end to end, and the
// fill is left out, as AppKit's ticked sliders have none.
//
// With Liquid Glass on (macOS 26) the groove is a plain fill of the
// label's colour at 10 % with no edge (Aqua.glassGroove), as measured on
// macOS 27; Aqua.glassMetrics makes it thicker.
import QtQuick
import QtQuick.Controls.macOS.impl

Item {
    id: track

    property var look
    property bool horizontal: true
    property bool mirrored: false
    property real thickness: 4
    // Where the fill ends and starts, 0 to 1 along the track (a range
    // slider fills between its two knobs).
    property real fillFrom: 0
    property real fillTo: 0
    // How many tick marks, at least 2 to draw any; 0 has none.
    property int tickCount: 0
    property real tickLength: 5
    // The knob's size, so the ticks line up with its middle at each end.
    property real knobSize: 20
    property bool dimmed: false
    property bool glass: look ? look.glass === true : false

    opacity: dimmed ? 0.5 : 1

    Rectangle {
        id: groove
        x: track.horizontal ? 0 : (track.width - track.thickness) / 2
        y: track.horizontal ? (track.height - track.thickness) / 2 : 0
        width: track.horizontal ? track.width : track.thickness
        height: track.horizontal ? track.thickness : track.height
        radius: track.thickness / 2
        color: !track.look ? "transparent"
             : track.glass ? Aqua.glassGroove(track.look.dark === true) : track.look.well
        border.width: track.glass ? 0 : 0.5
        border.color: track.look ? track.look.fieldStroke : "transparent"

        Rectangle {
            readonly property real a: Math.min(track.fillFrom, track.fillTo)
            readonly property real b: Math.max(track.fillFrom, track.fillTo)
            readonly property real start: track.horizontal && track.mirrored ? 1 - b : a
            visible: track.tickCount < 2 && b > a
            x: track.horizontal ? start * parent.width : 0
            y: track.horizontal ? 0 : (1 - b) * parent.height
            width: track.horizontal ? (b - a) * parent.width : parent.width
            height: track.horizontal ? parent.height : (b - a) * parent.height
            radius: parent.radius
            color: track.look ? track.look.accent : "transparent"
        }
    }

    Repeater {
        model: track.tickCount >= 2 ? track.tickCount : 0
        Rectangle {
            readonly property real along: track.knobSize / 2
                + index / (track.tickCount - 1) * ((track.horizontal ? track.width : track.height) - track.knobSize)
            x: track.horizontal ? along - 0.5 : groove.x + groove.width + 2
            y: track.horizontal ? groove.y + groove.height + 2 : along - 0.5
            width: track.horizontal ? 1 : track.tickLength
            height: track.horizontal ? track.tickLength : 1
            color: track.look ? track.look.tertiaryLabel : "transparent"
        }
    }
}
