// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a popup on the overlay
// surface, a sheet-like panel on the window's background with the menu's
// edge and shadow, that fades in and out and shades what is under it while
// it is modal; the same API as Ljos.Controls' Popup. CLEAN_ROOM.md:
// written from https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its
// screenshots), Apple's Human Interface Guidelines ("Sheets", "Popovers",
// "Materials") and QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl

T.Popup {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: control.MacOSLook.scheme.spacing

    enter: PopupEnter {}
    exit: PopupExit {}

    T.Overlay.modal: Rectangle {
        color: Qt.rgba(0, 0, 0, control.MacOSLook.scheme.dark ? 0.4 : 0.2)
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

    background: Component {
        MenuSurface {
            look: control.MacOSLook.scheme
            menu: false
        }
    }
}
