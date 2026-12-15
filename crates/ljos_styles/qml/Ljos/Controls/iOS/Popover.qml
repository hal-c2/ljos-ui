// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Popover drawn after Apple's Human Interface Guidelines, "Popovers": a Platter of radius 13 beside its parent, placed as PopoverBase places it. DECISION: no arrow, as Ljos.Controls' Popover draws none.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.impl
import Ljos.Controls.iOS.impl as I
import Ljos.Controls.LiquidGlass
import Ljos.Controls.iOS.impl

PopoverBase {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    gap: control.IOSLook.scheme.spacingSmall
    margins: control.IOSLook.scheme.spacing
    padding: control.IOSLook.scheme.spacingSmall

    enter: I.PopupEnter { fromScale: 0.95 }
    exit: null

    T.Overlay.modal: I.PopupShade {}
    T.Overlay.modeless: I.PopupShade { modal: false }

    background: Component {
        Platter {
            radius: control.IOSLook.scheme.radiusMenu
            color: control.IOSLook.scheme.elevatedBackground
            // Liquid Glass follows the app's IOSTheme, not only the system.
            glass: control.IOSLook.scheme.glass
            glassLook: control.IOSLook.scheme.glassLook
            // A popover is the middle tier (docs/research/liquid-glass.md §3).
            glassSize: LiquidGlass.medium
        }
    }
}
