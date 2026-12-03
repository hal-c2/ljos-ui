// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a toolbar, 38 points high
// on the window's background with a separator on the side it meets the
// page, the same API as Ljos.Controls' ToolBar. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Toolbars") and
// QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T

T.ToolBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: MacOSTheme.spacingSmall
    leftPadding: MacOSTheme.spacing
    rightPadding: MacOSTheme.spacing
    spacing: MacOSTheme.spacingSmall

    background: Component {
        Rectangle {
            implicitHeight: 38
            color: MacOSTheme.windowBackground

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 1
                y: control.position === T.ToolBar.Footer ? 0 : parent.height - 1
                color: MacOSTheme.separator
            }
        }
    }
}
