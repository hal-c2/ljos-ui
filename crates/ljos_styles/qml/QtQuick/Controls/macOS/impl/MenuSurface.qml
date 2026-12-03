// The macOS style of Ljós (CLEAN_ROOM.md): what a menu, a combo box's
// list, a popover and a popup are drawn on, after Apple's Human Interface
// Guidelines ("Menus", "Popovers", "Materials") and the screenshots of
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// macOS draws menus on a translucent material that blurs what is behind
// it. Ljós does not blur what is under a popup, so the surface is the
// material's colour, nearly opaque (the HIG's "Reduce transparency"
// look), with a hairline edge and a soft shadow below.
import QtQuick
import QtQuick.Effects
import QtQuick.Controls.macOS.impl

Item {
    id: surface

    property var look
    property real radius: Aqua.menuRadius
    // A popover or a sheet is the window's background, not a menu's.
    property bool menu: true

    RectangularShadow {
        x: frame.x
        y: frame.y
        width: frame.width
        height: frame.height
        radius: frame.radius
        offset.y: 6
        blur: 18
        color: surface.look ? surface.look.shadow : "transparent"
    }

    Rectangle {
        id: frame
        width: parent.width
        height: parent.height
        radius: surface.radius
        color: !surface.look ? "transparent"
             : surface.menu ? surface.look.menuBackground : surface.look.windowBackground
        border.width: 0.5
        border.color: surface.look ? surface.look.menuStroke : "transparent"
    }
}
