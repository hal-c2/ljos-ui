// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html) and Apple's Human
// Interface Guidelines ("Typography", "Color": the label colour).
//
// Text in the label colour (the window text at 85 %), 13 points.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Label {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    font.pixelSize: Aqua.fontSize
    color: control.look.label
}
