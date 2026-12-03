// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Sheets", "Alerts", "Layout",
// "Motion").
//
// A dialog is a sheet: the window's background with rounded corners, the
// title centred above in 13 point bold, the buttons below, 20 points from
// the edges. A modal dialog dims the window behind it.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Dialog {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    T.Overlay.modal: Rectangle {
        color: Qt.rgba(0, 0, 0, control.look.dark ? 0.4 : 0.2)
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    padding: Aqua.windowMargin

    enter: PopupFade {}
    exit: PopupFadeOut {}

    background: Component {
        MenuSurface {
            look: control.look
            menu: false
            radius: Aqua.sheetRadius
        }
    }

    header: Component {
        Item {
            property alias text: label.text
            property alias font: label.font

            visible: control.title.length > 0
            implicitWidth: label.implicitWidth + 2 * Aqua.windowMargin
            implicitHeight: label.implicitHeight + Aqua.windowMargin

            Label {
                id: label
                x: Aqua.windowMargin
                y: Aqua.windowMargin
                width: parent.width - 2 * Aqua.windowMargin
                text: control.title
                font.bold: true
                font.pixelSize: Aqua.fontSize
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
            }
        }
    }

    footer: Component {
        DialogButtonBox {
            visible: count > 0
        }
    }
}
