// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("The menu bar").
//
// A menu bar title is 24 points high; the open one is a plate in the
// accent with a 4 point radius, its text in the accent's text colour.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.MenuBarItem {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property bool lit: control.highlighted || control.down

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    horizontalPadding: 8
    spacing: 6
    font.pixelSize: Aqua.fontSize

    icon.width: 16
    icon.height: 16

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: Qt.AlignLeft
            text: control.text
            font: control.font
            color: !control.enabled ? control.look.disabledControlText
                 : control.lit ? control.look.accentText : control.look.label
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 40
            implicitHeight: 24
            y: 2
            height: control.height - 4
            radius: 4
            color: control.enabled && control.lit ? control.look.accent : "transparent"
        }
    }
}
