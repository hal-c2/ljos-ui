// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Sliders") and the
// pictures on https://doc.qt.io/qt-6/qtquickcontrols-ios.html: the round
// white thumb of a slider, 28 points across, on a soft shadow. It is the
// same in light and dark mode.
//
// With Liquid Glass on (iOS 26; docs/research/liquid-glass.md §4, §5) the
// thumb held or dragged turns to glass, materializing in and out, and is
// white again when let go.
import QtQuick
import QtQuick.Controls.iOS.impl
import Ljos.Controls.LiquidGlass

Item {
    id: handle

    property bool pressed: false
    property bool visualFocus: false
    // Liquid Glass, IOSStyle's unless the control passes its theme's.
    property bool glass: IOSStyle.glass
    property int glassLook: IOSStyle.glassLook
    readonly property bool glassy: glass && pressed

    implicitWidth: IOSStyle.sliderThumb
    implicitHeight: IOSStyle.sliderThumb

    SoftShadow {
        visible: !handle.glassy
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
        visible: !handle.glassy
        color: IOSStyle.thumb
        border.width: IOSStyle.dark ? 0 : 0.5
        border.color: IOSStyle.alpha("#000000", 0.04)
    }
    Glass {
        id: thumbGlass
        width: parent.width
        height: parent.height
        // Kept while it materializes out after a release.
        visible: handle.glass && (handle.pressed || thumbGlass.presence > 0)
        shown: handle.pressed
        size: LiquidGlass.small
        schemeDark: IOSStyle.dark
        highContrast: IOSStyle.highContrast
        borders: IOSStyle.glassBorders
        reducedMotion: IOSStyle.reducedMotion
        glassLook: handle.glassLook
        interactive: true
        pressed: handle.pressed
        radius: width / 2
    }
    FocusRing {
        cornerRadius: handle.width / 2
        shown: handle.visualFocus
    }
}
