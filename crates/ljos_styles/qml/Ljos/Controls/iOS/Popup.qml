// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Popup drawn after Apple's Human Interface Guidelines, "Materials" and "Sheets": a Platter of radius 13 over the style's dimming, fading in with a small scale.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.iOS.impl as I
import Ljos.Controls.iOS.impl

T.Popup {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: control.IOSLook.scheme.spacingSmall

    enter: I.PopupEnter { fromScale: 0.9 }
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
        }
    }
}
