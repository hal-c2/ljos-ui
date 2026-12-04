// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a toolbar, 38 points high
// on the window's background with a separator on the side it meets the
// page, the same API as Ljos.Controls' ToolBar. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Toolbars") and
// QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.LiquidGlass

T.ToolBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Liquid Glass (macOS 26; docs/research/liquid-glass.md §6): the items
    // float in glass that one group joins, and the bar draws no plate or
    // edge of its own. Off, the group is a plain item.
    // DECISION: with glass on the bar is its items: no padding and no
    // height of its own, so items put at a point draw from it, as Apple's
    // row of glass buttons does (PR #942's pictures, macOS 27). A bar that
    // wants room from the window's edge sets its own padding.
    padding: MacOSTheme.glass ? 0 : MacOSTheme.spacingSmall
    leftPadding: MacOSTheme.glass ? 0 : MacOSTheme.spacing
    rightPadding: MacOSTheme.glass ? 0 : MacOSTheme.spacing
    spacing: MacOSTheme.spacingSmall

    contentItem: Component {
        GlassGroup {}
    }

    background: Component {
        Rectangle {
            implicitHeight: MacOSTheme.glass ? 0 : 38
            color: MacOSTheme.glass ? "transparent" : MacOSTheme.windowBackground

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 1
                y: control.position === T.ToolBar.Footer ? 0 : parent.height - 1
                color: MacOSTheme.separator
                visible: !MacOSTheme.glass
            }
        }
    }
}
