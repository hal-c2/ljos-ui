// Ljos.Controls.Windows (docs/research/native-styles.md): Dialog with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a square window-coloured frame over the scrim, 11px margins, its title in 15px, and its buttons at the right of its foot, 7px apart, the one that accepts it the default button. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/win-dialog-box.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.Dialog {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    // vis-layout: 11px between the dialog's edge and its contents.
    padding: WindowsTheme.margin

    enter: PopupFade {}
    exit: null

    T.Overlay.modal: Rectangle {
        color: WindowsTheme.scrim
    }
    T.Overlay.modeless: Item {}

    background: Component {
        MenuFrame {
            color: WindowsTheme.window
        }
    }

    header: Component {
        Item {
            property alias text: label.text
            property alias font: label.font

            visible: control.title.length > 0
            implicitWidth: label.implicitWidth + WindowsTheme.margin * 2
            implicitHeight: label.implicitHeight + WindowsTheme.margin

            Text {
                id: label
                objectName: "title"
                x: WindowsTheme.margin
                y: WindowsTheme.margin
                width: parent.width - WindowsTheme.margin * 2
                text: control.title
                font.pixelSize: WindowsTheme.fontSizeHeading
                color: WindowsTheme.windowText
                elide: Text.ElideRight
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }

    footer: Component {
        DialogButtonBox {
            visible: count > 0
        }
    }
}
