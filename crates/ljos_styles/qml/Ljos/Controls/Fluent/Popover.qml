// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' popover, with the same members, a popup beside the item
// it belongs to (impl/PopoverBase.qml places it) drawn as a WinUI 3
// flyout. Sources: Microsoft's public flyout and teaching-tip pages
// (learn.microsoft.com/windows/apps/design/controls/dialogs-and-flyouts/
// flyouts, …/controls/dialogs-and-flyouts/teaching-tip), Fluent 2's
// elevation guidance and this repository's Ljos.Controls Popover.
// DECISION: 16 px of padding as a WinUI flyout has, 4 px from its parent.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.impl
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

PopoverBase {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    gap: host.FluentLook.scheme.spacingSmall
    margins: host.FluentLook.scheme.spacing
    padding: host.FluentLook.scheme.spacingXLarge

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
