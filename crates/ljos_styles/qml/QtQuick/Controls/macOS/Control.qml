// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html) and Apple's Human
// Interface Guidelines ("Typography": the system font, 13 for a control).
//
// A plain control draws nothing of its own; it only sets the style's font
// size and the sizes its parts give it.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Control {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property var metrics: Aqua.metrics(Aqua.regular)

    font.pixelSize: control.metrics.fontSize

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)
}
