// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a page on the window's
// background, a separator line under its header and over its footer, the
// same API as Ljos.Controls' Page. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Toolbars", "Layout") and
// QtQuick/Controls/macOS/impl/README.md.
//
// DECISION: a header or footer that draws its own edge (a ToolBar or a
// TabBar has a `position`) is left alone, so the line is not drawn twice.
import QtQuick
import QtQuick.Templates as T

T.Page {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))


    background: Component {
        Rectangle {
            color: MacOSTheme.windowBackground

            Rectangle {
                objectName: "headerEdge"
                visible: control.header !== null && control.header.visible
                         && control.header.position === undefined
                x: control.header ? control.header.x : 0
                y: control.header ? control.header.y + control.header.height - height : 0
                width: control.header ? control.header.width : 0
                height: 1
                color: MacOSTheme.separator
            }

            Rectangle {
                objectName: "footerEdge"
                visible: control.footer !== null && control.footer.visible
                         && control.footer.position === undefined
                x: control.footer ? control.footer.x : 0
                y: control.footer ? control.footer.y : 0
                width: control.footer ? control.footer.width : 0
                height: 1
                color: MacOSTheme.separator
            }
        }
    }
}
