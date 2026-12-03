// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' ToolTip drawn after Apple's Human Interface Guidelines, "Materials" and "Typography": a small Platter of radius 8 around footnote text.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.LiquidGlass

T.ToolTip {
    id: control

    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 3

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 6
    padding: IOSTheme.spacingSmall
    horizontalPadding: IOSTheme.spacing

    contentItem: Component {
        Text {
            text: control.text
            font.family: control.font.family
            font.pixelSize: IOSTheme.footnoteSize
            wrapMode: Text.Wrap
            color: IOSTheme.label
        }
    }

    background: Component {
        Platter {
            radius: IOSTheme.radius
            color: IOSTheme.elevatedBackground
            // Liquid Glass follows the app's IOSTheme, not only the system.
            glass: IOSTheme.glass
            glassLook: IOSTheme.glassLook
            // DECISION: a tooltip is a popover's tier, the middle one.
            glassSize: LiquidGlass.medium
        }
    }
}
