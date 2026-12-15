// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' ToolBar drawn after Apple's Human Interface Guidelines, "Toolbars" and "Navigation bars" (developer.apple.com/design/human-interface-guidelines/toolbars).
//
// A 44-point bar on the secondary system background with a hairline on
// the side it meets the page: under a header, over a footer.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.LiquidGlass
import Ljos.Controls.iOS.impl

T.ToolBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: control.IOSLook.scheme.spacingSmall
    leftPadding: control.IOSLook.scheme.spacing
    rightPadding: control.IOSLook.scheme.spacing
    spacing: control.IOSLook.scheme.spacingSmall

    // Liquid Glass (iOS 26; docs/research/liquid-glass.md §6): the items
    // float in glass that one group joins, and the bar draws no plate or
    // edge of its own. Off, the group is a plain item.
    contentItem: Component {
        GlassGroup {}
    }

    background: Component {
        Rectangle {
            implicitHeight: control.IOSLook.scheme.minimumTarget
            color: control.IOSLook.scheme.glass ? "transparent" : control.IOSLook.scheme.secondarySystemBackground

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 0.5
                y: control.position === T.ToolBar.Footer ? 0 : parent.height - height
                color: control.IOSLook.scheme.separator
                visible: !control.IOSLook.scheme.glass
            }
        }
    }
}
