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
    // The bar keeps its room from the window's edge with glass on, as a
    // window's toolbar keeps its items off the edge; only its plate goes.
    padding: MacOSTheme.spacingSmall
    leftPadding: MacOSTheme.spacing
    rightPadding: MacOSTheme.spacing
    spacing: MacOSTheme.spacingSmall

    contentItem: Component {
        GlassGroup {}
    }

    background: Component {
        Rectangle {
            implicitHeight: 38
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
