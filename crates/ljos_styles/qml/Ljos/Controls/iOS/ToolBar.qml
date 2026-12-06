// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' ToolBar drawn after Apple's Human Interface Guidelines, "Toolbars" and "Navigation bars" (developer.apple.com/design/human-interface-guidelines/toolbars).
//
// A 44-point bar on the secondary system background with a hairline on
// the side it meets the page: under a header, over a footer.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.LiquidGlass

T.ToolBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: IOSTheme.spacingSmall
    leftPadding: IOSTheme.spacing
    rightPadding: IOSTheme.spacing
    spacing: IOSTheme.spacingSmall

    // Liquid Glass (iOS 26; docs/research/liquid-glass.md §6): the items
    // float in glass that one group joins, and the bar draws no plate or
    // edge of its own. Off, the group is a plain item.
    contentItem: Component {
        GlassGroup {}
    }

    background: Component {
        Rectangle {
            implicitHeight: IOSTheme.minimumTarget
            color: IOSTheme.glass ? "transparent" : IOSTheme.secondarySystemBackground

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 0.5
                y: control.position === T.ToolBar.Footer ? 0 : parent.height - height
                color: IOSTheme.separator
                visible: !IOSTheme.glass
            }
        }
    }
}
