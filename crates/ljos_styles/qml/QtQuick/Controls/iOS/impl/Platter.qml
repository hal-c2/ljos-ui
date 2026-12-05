// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Menus",
// "Popovers", "Sheets", "Alerts", "Materials"): what a menu, a popover, a
// sheet or an alert is drawn on, the elevated background rounded, on a
// soft shadow, slightly translucent as UIKit's thick material is.
//
// With Liquid Glass on (iOS 26; docs/research/liquid-glass.md §5) it is
// glass instead: the large tier for a menu, a sheet or an alert, the
// medium one for a popover or a tooltip. DECISION: an opaque platter
// (translucency 0, a full-height sheet) stays opaque, as iOS 26's sheets
// are at full height.
import QtQuick
import QtQuick.Controls.iOS.impl
import Ljos.Controls.LiquidGlass

Item {
    id: platter

    property real radius: IOSStyle.menuRadius
    property color color: IOSStyle.elevatedBackground
    // How much shows through: a menu's material is thick, not opaque.
    property real translucency: 0.06
    property bool shadowed: true
    // Liquid Glass, IOSStyle's unless the control passes its theme's.
    property bool glass: IOSStyle.glass
    property int glassLook: IOSStyle.glassLook
    // LiquidGlass.large or .medium.
    property int glassSize: LiquidGlass.large
    readonly property bool glassy: glass && translucency > 0

    SoftShadow {
        visible: platter.shadowed && !platter.glassy
        width: parent.width
        height: parent.height
        radius: platter.radius
        offset: 6
        spread: 12
    }
    Rectangle {
        width: parent.width
        height: parent.height
        radius: platter.radius
        visible: !platter.glassy
        color: IOSStyle.alpha(platter.color, 1 - platter.translucency)
    }
    Glass {
        width: parent.width
        height: parent.height
        visible: platter.glassy
        size: platter.glassSize
        schemeDark: IOSStyle.dark
        highContrast: IOSStyle.highContrast
        borders: IOSStyle.glassBorders
        reducedMotion: IOSStyle.reducedMotion
        glassLook: platter.glassLook
        radius: platter.radius
    }
}
