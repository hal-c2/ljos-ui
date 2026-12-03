// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Popovers", "Sheets", "Materials",
// "Motion").
//
// A popup is a panel in the window's background with rounded corners, a
// hairline edge and a soft shadow, fading in and out. A modal popup dims
// what is behind it; a modeless one does not.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Popup {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    T.Overlay.modal: Rectangle {
        color: Qt.rgba(0, 0, 0, control.look.dark ? 0.4 : 0.2)
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: 12

    enter: PopupFade {}
    exit: PopupFadeOut {}

    background: Component {
        MenuSurface {
            look: control.look
            menu: false
            radius: Aqua.sheetRadius
        }
    }
}
