// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Materials", "Dark Mode")
// and the pictures on https://doc.qt.io/qt-6/qtquickcontrols-ios.html: a
// soft shadow under a raised thing (a thumb, a selected segment, a menu),
// three widening rounded outlines that fade out. Put it first, under what
// it shades, and as large as it.
import QtQuick
import QtQuick.Controls.iOS.impl

Item {
    id: shadow

    property real radius: 0
    // How far it falls, in points: about a tenth of a thumb's size.
    property real offset: 2
    property real spread: 3
    property color color: IOSStyle.shadow

    Repeater {
        model: 3

        Rectangle {
            required property int index
            readonly property real grow: shadow.spread * (index + 1) / 3
            x: -grow
            y: shadow.offset - grow
            width: shadow.width + grow * 2
            height: shadow.height + grow * 2
            radius: shadow.radius + grow
            color: IOSStyle.alpha(shadow.color, (3 - index) / 6)
        }
    }
}
