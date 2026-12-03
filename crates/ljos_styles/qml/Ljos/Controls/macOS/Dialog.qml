// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a dialog, the HIG's sheet:
// the window's background rounded 10 with the popup's edge and shadow over a
// shade, its title 13 points bold and centred, its buttons at the foot's
// trailing end; the same API as Ljos.Controls' Dialog. CLEAN_ROOM.md:
// written from https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its
// screenshots), Apple's Human Interface Guidelines ("Sheets", "Alerts") and
// QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl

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

    padding: Aqua.windowMargin
    topPadding: MacOSTheme.spacing

    enter: PopupEnter {}
    exit: PopupExit {}

    T.Overlay.modal: Rectangle {
        color: Qt.rgba(0, 0, 0, MacOSTheme.dark ? 0.4 : 0.2)
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

    background: Component {
        MenuSurface {
            look: MacOSTheme
            menu: false
            radius: Aqua.sheetRadius
        }
    }

    header: Component {
        Item {
            property alias text: label.text
            property alias font: label.font

            visible: control.title.length > 0
            implicitWidth: label.implicitWidth + Aqua.windowMargin * 2
            implicitHeight: label.implicitHeight + Aqua.windowMargin

            Text {
                id: label
                objectName: "title"
                x: Aqua.windowMargin
                y: Aqua.windowMargin
                width: parent.width - Aqua.windowMargin * 2
                text: control.title
                font.family: control.font.family
                font.pixelSize: MacOSTheme.fontSize
                font.weight: Font.Bold
                color: MacOSTheme.label
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignHCenter
            }
        }
    }

    footer: Component {
        DialogButtonBox {
            visible: count > 0
        }
    }
}
