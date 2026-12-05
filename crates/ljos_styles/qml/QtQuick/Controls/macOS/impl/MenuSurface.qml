// The macOS style of Ljós (CLEAN_ROOM.md): what a menu, a combo box's
// list, a popover and a popup are drawn on, after Apple's Human Interface
// Guidelines ("Menus", "Popovers", "Materials") and the screenshots of
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// macOS draws menus on a translucent material that blurs what is behind
// it. Ljós does not blur what is under a popup, so the surface is the
// material's colour, nearly opaque (the HIG's "Reduce transparency"
// look), with a hairline edge and a soft shadow below.
//
// With Liquid Glass on (macOS 26; docs/research/liquid-glass.md §5) the
// surface is glass that does blur what is under it: the large tier for a
// menu, a sheet, an alert or a sidebar, the medium one for a popover.
// DECISION: the corner radius stays the flat look's, since the research
// has no measured glass radius for these (§5 "UNKNOWN").
import QtQuick
import QtQuick.Effects
import QtQuick.Controls.macOS.impl
import Ljos.Controls.LiquidGlass

Item {
    id: surface

    property var look
    property real radius: Aqua.menuRadius
    // A popover or a sheet is the window's background, not a menu's.
    property bool menu: true
    // LiquidGlass.large or .medium (a popover).
    property int glassSize: LiquidGlass.large
    readonly property bool glass: look ? look.glass === true : false

    RectangularShadow {
        visible: !surface.glass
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
        visible: !surface.glass
        color: !surface.look ? "transparent"
             : surface.menu ? surface.look.menuBackground : surface.look.windowBackground
        border.width: 0.5
        border.color: surface.look ? surface.look.menuStroke : "transparent"
    }

    Glass {
        anchors.fill: parent
        visible: surface.glass
        size: surface.glassSize
        // Apple's macOS glass keeps the window's appearance.
        adaptsToContent: false
        schemeDark: surface.look ? surface.look.dark === true : false
        highContrast: surface.look ? surface.look.glassContrast === true : false
        borders: surface.look ? surface.look.glassBorders === true : false
        reducedMotion: Aqua.reducedMotion
        glassLook: surface.look && surface.look.glassLook !== undefined ? surface.look.glassLook
                                                                         : LiquidGlass.clearLook
        radius: surface.radius
    }
}
