// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' popup, with the same members, drawn as a WinUI 3 flyout.
// Sources: Microsoft's public WinUI 3 dialogs-and-flyouts page
// (learn.microsoft.com/windows/apps/design/controls/dialogs-and-flyouts),
// its rounded-corner and depth pages (8 px overlay radius, shadow depth
// 16), Fluent 2's elevation and motion guidance, and this repository's
// Ljos.Controls Popup. 12 px of padding; it grows and fades in and
// closes at once, as the other popups do.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.Popup {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: host.FluentLook.scheme.spacingLarge

    enter: FlyoutEnter {}
    exit: null

    T.Overlay.modal: Smoke {}
    T.Overlay.modeless: Smoke { modal: false }

    background: Component {
        PopupBackground {
            acrylic: true
            theme: host.FluentLook.scheme.tokens
            radius: host.FluentLook.scheme.overlayCornerRadius
            color: host.FluentLook.scheme.flyoutFill
            depth: 16
        }
    }
}
