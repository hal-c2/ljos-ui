// Ljos.Controls.macOS (docs/DIALECT.md §4.16): how a menu or a popover
// goes, a fade shorter than its coming in (HIG "Menus", "Motion"), timed
// by Ljos.Design's Motion. CLEAN_ROOM.md: HIG pages only.
import QtQuick
import Ljos.Design

Transition {
    NumberAnimation {
        property: "opacity"
        from: 1
        to: 0
        duration: Motion.exitSmall
        easing.type: Easing.InCubic
    }
}
