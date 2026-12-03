// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Help tags", "Motion").
//
// A tooltip is a small rounded plate in the tooltip colours with a
// hairline edge, its text 11 points, 4 above and below it and 6 at the
// sides. It fades in and out.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.ToolTip {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 3

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 6
    padding: 6
    verticalPadding: 4
    font.pixelSize: Aqua.fontSizeSmall

    enter: PopupFade {}
    exit: PopupFadeOut {}

    contentItem: Component {
        Text {
            text: control.text
            font: control.font
            wrapMode: Text.Wrap
            color: control.look.toolTipText
        }
    }

    background: Component {
        Rectangle {
            radius: Aqua.toolTipRadius
            color: control.look.toolTipBackground
            border.width: 0.5
            border.color: control.look.separator
        }
    }
}
