// The macOS style of Ljós (CLEAN_ROOM.md): how a menu, a popup or a
// popover comes in, after Apple's Human Interface Guidelines ("Menus",
// "Popovers", "Motion"): a short fade. A popover also grows a little from
// where it points (`grows`). With reduced motion it only fades.
import QtQuick
import QtQuick.Controls.macOS.impl

Transition {
    id: root
    property bool grows: false

    NumberAnimation {
        property: "opacity"
        from: 0
        to: 1
        duration: Aqua.enterDuration
        easing.type: Easing.OutCubic
    }
    NumberAnimation {
        property: "scale"
        from: root.grows && !Aqua.reducedMotion ? 0.95 : 1
        to: 1
        duration: root.grows && !Aqua.reducedMotion ? Aqua.enterDuration : 0
        easing.type: Easing.OutCubic
    }
}
