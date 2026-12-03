// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the Dialog page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/win-dialog-box (CLEAN_ROOM.md).
// A dialog on the window's colour in a MenuFrame; margins of 11, a 15-pixel title
// and the buttons at the bottom right, 7 pixels apart.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.Dialog {
    id: host

    // What is under the popup while it dims it: a faint black behind a
    // modal dialog, nothing behind one that is not.
    T.Overlay.modal: Rectangle {
        color: Qt.rgba(0, 0, 0, 0.3)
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

    padding: WindowsStyle.margin

    enter: PopupFade {}

    background: Component {
        MenuFrame {
            control: host
            color: WindowsStyle.window(host.palette)
        }
    }

    // The title sits in an item that has the label's `text` and `font`.
    header: Component {
        Item {
            property alias text: label.text
            property alias font: label.font

            visible: host.title.length > 0
            implicitWidth: label.implicitWidth + 2 * WindowsStyle.margin
            implicitHeight: label.implicitHeight + 2 * WindowsStyle.margin

            Text {
                id: label
                x: WindowsStyle.margin
                y: WindowsStyle.margin
                width: parent.width - 2 * WindowsStyle.margin
                text: host.title
                font.pixelSize: WindowsStyle.fontSizeHeading
                color: WindowsStyle.windowText(host.palette)
                elide: Text.ElideRight
            }
        }
    }

    footer: Component {
        DialogButtonBox {
            visible: count > 0
            spacing: WindowsStyle.spacing
            padding: WindowsStyle.margin
        }
    }
}
