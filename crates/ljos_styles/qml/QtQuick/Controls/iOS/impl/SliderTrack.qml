// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Sliders") and the
// pictures on https://doc.qt.io/qt-6/qtquickcontrols-ios.html: a 4-point
// rounded track, filled in the tint from `from` to `to` (fractions of
// its length) and systemFill elsewhere.
import QtQuick
import QtQuick.Controls.iOS.impl

Rectangle {
    id: track

    property bool vertical: false
    property bool mirrored: false
    // The filled part, as fractions of the length from the start.
    property real from: 0
    property real to: 0
    property color tint: IOSStyle.tint

    implicitWidth: vertical ? IOSStyle.sliderTrack : 200
    implicitHeight: vertical ? 200 : IOSStyle.sliderTrack
    radius: Math.min(width, height) / 2
    color: IOSStyle.systemFill

    Rectangle {
        readonly property real length: track.vertical ? track.height : track.width
        readonly property real start: Math.min(track.from, track.to) * length
        readonly property real span: Math.abs(track.to - track.from) * length
        // A vertical slider fills from the bottom; a mirrored horizontal
        // one from the right.
        x: track.vertical ? 0 : (track.mirrored ? track.width - start - span : start)
        y: track.vertical ? track.height - start - span : 0
        width: track.vertical ? track.width : span
        height: track.vertical ? span : track.height
        radius: track.radius
        color: track.tint
    }
}
