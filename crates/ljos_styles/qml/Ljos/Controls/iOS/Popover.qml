// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Popover drawn after Apple's Human Interface Guidelines, "Popovers": a Platter of radius 13 beside its parent, placed as PopoverBase places it. DECISION: no arrow, as Ljos.Controls' Popover draws none.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.impl
import Ljos.Controls.iOS.impl as I

PopoverBase {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    gap: IOSTheme.spacingSmall
    margins: IOSTheme.spacing
    padding: IOSTheme.spacingSmall

    enter: I.PopupEnter { fromScale: 0.95 }
    exit: null

    T.Overlay.modal: I.PopupShade {}
    T.Overlay.modeless: I.PopupShade { modal: false }

    background: Component {
        Platter {
            radius: IOSTheme.radiusMenu
            color: IOSTheme.elevatedBackground
        }
    }
}
