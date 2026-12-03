// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Menus",
// "Popovers", "Sheets", "Alerts", "Materials"): what a menu, a popover, a
// sheet or an alert is drawn on, the elevated background rounded, on a
// soft shadow, slightly translucent as UIKit's thick material is.
import QtQuick
import QtQuick.Controls.iOS.impl

Item {
    id: platter

    property real radius: IOSStyle.menuRadius
    property color color: IOSStyle.elevatedBackground
    // How much shows through: a menu's material is thick, not opaque.
    property real translucency: 0.06
    property bool shadowed: true

    SoftShadow {
        visible: platter.shadowed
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
        color: IOSStyle.alpha(platter.color, 1 - platter.translucency)
    }
}
