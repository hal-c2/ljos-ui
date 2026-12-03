// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Sliders") and the
// pictures on https://doc.qt.io/qt-6/qtquickcontrols-ios.html: the round
// white thumb of a slider, 28 points across, on a soft shadow. It is the
// same in light and dark mode.
import QtQuick
import QtQuick.Controls.iOS.impl

Item {
    id: handle

    property bool pressed: false
    property bool visualFocus: false

    implicitWidth: IOSStyle.sliderThumb
    implicitHeight: IOSStyle.sliderThumb

    SoftShadow {
        width: parent.width
        height: parent.height
        radius: width / 2
        offset: 3
        spread: 4
    }
    Rectangle {
        width: parent.width
        height: parent.height
        radius: width / 2
        color: IOSStyle.thumb
        border.width: IOSStyle.dark ? 0 : 0.5
        border.color: IOSStyle.alpha("#000000", 0.04)
    }
    FocusRing {
        cornerRadius: handle.width / 2
        shown: handle.visualFocus
    }
}
