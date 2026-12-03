// The macOS style of Ljós (CLEAN_ROOM.md): how a menu or a popup goes,
// after Apple's Human Interface Guidelines ("Menus", "Motion"): a quicker
// fade than it came with, the same with reduced motion.
import QtQuick
import QtQuick.Controls.macOS.impl

Transition {
    NumberAnimation {
        property: "opacity"
        from: 1
        to: 0
        duration: Aqua.exitDuration
        easing.type: Easing.InCubic
    }
}
