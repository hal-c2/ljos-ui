// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Toolbars" (developer.apple.com/design/human-interface-guidelines/toolbars),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A bar in secondarySystemBackground with a hairline at the edge that
// meets the content (the bottom of a header, the top of a footer).
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.LiquidGlass
import QtQuick.Controls.iOS.impl

T.ToolBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Liquid Glass (iOS 26; docs/research/liquid-glass.md §6): the items
    // float in glass that one group joins, and the bar draws no plate or
    // edge of its own. Off, the group is a plain item.
    contentItem: Component {
        GlassGroup {}
    }

    background: Component {
        Rectangle {
            implicitHeight: IOSStyle.minimumTarget
            color: IOSStyle.glass ? "transparent" : IOSStyle.secondarySystemBackground

            Rectangle {
                width: parent.width
                height: IOSStyle.separatorWidth
                y: host.position === T.ToolBar.Footer ? 0 : parent.height - height
                color: IOSStyle.separator
                visible: !IOSStyle.glass
            }
        }
    }
}
