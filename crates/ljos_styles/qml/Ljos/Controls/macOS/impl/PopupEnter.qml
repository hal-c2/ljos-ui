// Ljos.Controls.macOS (docs/DIALECT.md §4.16): how a menu, a popup or a
// popover comes in, after Apple's Human Interface Guidelines ("Menus",
// "Popovers", "Motion"): a short fade, and a popover also grows a little
// from where it points (`grows`). Ljos.Design's Motion times it; with
// reduced motion it only fades. CLEAN_ROOM.md: HIG pages only.
import QtQuick
import Ljos.Design

Transition {
    id: root
    property bool grows: false

    NumberAnimation {
        property: "opacity"
        from: 0
        to: 1
        duration: Motion.enterSmall
        easing.type: Easing.OutCubic
    }
    NumberAnimation {
        property: "scale"
        from: root.grows && !Motion.reduced ? 0.95 : 1
        to: 1
        duration: root.grows && !Motion.reduced ? Motion.enterSmall : 0
        easing.type: Easing.OutCubic
    }
}
