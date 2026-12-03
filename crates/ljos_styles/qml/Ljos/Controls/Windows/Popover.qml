// Ljos.Controls.Windows (docs/research/native-styles.md): Popover with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a popup beside the item it belongs to (its parent), below it unless `edge` says another side, and on the other side where the window has no room (Ljos.Controls.impl's PopoverBase), on a square menu frame. It fades in and closes at once, and shades nothing unless it is made modal. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.impl
import Ljos.Controls.Windows.impl

PopoverBase {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    gap: WindowsTheme.spacingTiny
    margins: WindowsTheme.spacing
    padding: WindowsTheme.spacingSmall

    enter: PopupFade {}
    exit: null

    T.Overlay.modal: Rectangle {
        color: WindowsTheme.scrim
    }
    T.Overlay.modeless: Item {}

    background: Component {
        MenuFrame {}
    }
}
