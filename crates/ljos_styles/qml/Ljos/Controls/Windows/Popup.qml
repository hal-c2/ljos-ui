// Ljos.Controls.Windows (docs/research/native-styles.md): Popup with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a square menu frame on the field colour with a 1px border and a hard shadow, fading in and closing at once; what it shades is the scrim, and only while it is modal. Menu.qml draws with the same parts. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.Popup {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: WindowsTheme.spacingSmall

    // PopupFade carries the reduced-motion duration (WindowsTheme.menuIn).
    enter: PopupFade {}
    exit: null

    T.Overlay.modal: Rectangle {
        color: WindowsTheme.scrim
    }
    // A popup that only dims shades nothing in the Windows look.
    T.Overlay.modeless: Item {}

    background: Component {
        MenuFrame {}
    }
}
