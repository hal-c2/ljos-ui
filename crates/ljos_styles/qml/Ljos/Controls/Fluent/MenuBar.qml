// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' menu bar, a bar of menus drawn as WinUI 3's: 40 px tall,
// no plate of its own, the page's ground showing through. Sources:
// Microsoft's public WinUI 3 menu bar page (learn.microsoft.com/windows/apps/
// design/controls/menus#menu-bar). It takes the keyboard as one stop of the
// tab chain and answers the keys of WAI-ARIA's menubar pattern
// (`menubarKeys`).
// DECISION: no edge under the bar, as Ljos.Controls' draws; WinUI's bar is
// flat on the page, so the "edge" part has no Fluent counterpart.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.MenuBar {
    id: control

    menubarKeys: true
    // Tab reaches it, as a click does.
    focusPolicy: Qt.StrongFocus

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: control.FluentLook.scheme.spacingSmall
    leftPadding: control.FluentLook.scheme.spacingSmall
    rightPadding: control.FluentLook.scheme.spacingSmall
    spacing: 0
    font: control.FluentLook.scheme.bodyFont

    delegate: MenuBarItem {}

    contentItem: Component {
        Row {
            spacing: control.spacing
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: 40
            color: "transparent"
        }
    }
}
