// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Windows", "Color", "Dark Mode").
//
// A window is the system's window background: light grey, or dark grey
// in the dark appearance.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.ApplicationWindow {
    id: window

    readonly property var look: Aqua.roles(window.palette)

    color: window.look.windowBackground
}
