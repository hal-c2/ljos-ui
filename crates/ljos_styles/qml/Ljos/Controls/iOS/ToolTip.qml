// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' ToolTip drawn after Apple's Human Interface Guidelines, "Materials" and "Typography": a small Platter of radius 8 around footnote text.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.LiquidGlass
import Ljos.Controls.iOS.impl

T.ToolTip {
    id: control

    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 3

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 6
    padding: control.IOSLook.scheme.spacingSmall
    horizontalPadding: control.IOSLook.scheme.spacing

    contentItem: Component {
        Text {
            text: control.text
            font.family: control.font.family
            font.pixelSize: control.IOSLook.scheme.footnoteSize
            wrapMode: Text.Wrap
            color: control.IOSLook.scheme.label
        }
    }

    background: Component {
        Platter {
            radius: control.IOSLook.scheme.radius
            color: control.IOSLook.scheme.elevatedBackground
            // Liquid Glass follows the app's IOSTheme, not only the system.
            glass: control.IOSLook.scheme.glass
            glassLook: control.IOSLook.scheme.glassLook
            // DECISION: a tooltip is a popover's tier, the middle one.
            glassSize: LiquidGlass.medium
        }
    }
}
