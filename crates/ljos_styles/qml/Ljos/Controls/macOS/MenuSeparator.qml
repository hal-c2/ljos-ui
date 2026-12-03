// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the line between groups of a
// menu, one point in the separator colour, eleven high with ten of margin
// each side, the same API as Ljos.Controls' MenuSeparator. CLEAN_ROOM.md:
// written from Apple's Human Interface Guidelines ("Menus") and
// QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T

T.MenuSeparator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    topPadding: 5
    bottomPadding: 5
    leftPadding: 10
    rightPadding: 10

    contentItem: Component {
        Rectangle {
            implicitWidth: 188
            implicitHeight: 1
            color: MacOSTheme.separator
        }
    }
}
