// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a popover, a panel beside
// the item it belongs to (its parent), below it unless `edge` says another
// side, and on the other side where the window has no room; the placing is
// Ljos.Controls' own (impl/PopoverBase.qml), the surface is the macOS
// popover's: rounded 10 on the window's background, growing from 0.95 as it
// fades in unless motion is reduced. The same API as Ljos.Controls'
// Popover. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Popovers", "Motion") and
// QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl
import Ljos.Controls.LiquidGlass
// Both modules have a PopupEnter, so the placing's is named.
import Ljos.Controls.impl as Base

Base.PopoverBase {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    gap: control.MacOSLook.scheme.spacingSmall
    margins: control.MacOSLook.scheme.spacing
    padding: control.MacOSLook.scheme.spacing + control.MacOSLook.scheme.spacingSmall

    enter: PopupEnter { grows: true }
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
            glassSize: LiquidGlass.medium
            radius: Aqua.popoverRadius
        }
    }
}
