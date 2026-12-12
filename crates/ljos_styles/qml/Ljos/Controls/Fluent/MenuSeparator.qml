// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' menu separator, the 1 px divider WinUI draws between the
// groups of a menu, with 4 px of room above, below and at its sides.
// Sources: Microsoft's public WinUI 3 menu and colour documentation
// (learn.microsoft.com/windows/apps/design/controls/menus, …/style/color:
// DividerStrokeColorDefault).
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.MenuSeparator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    leftPadding: control.FluentLook.scheme.spacingSmall
    rightPadding: control.FluentLook.scheme.spacingSmall
    topPadding: control.FluentLook.scheme.spacingSmall
    bottomPadding: control.FluentLook.scheme.spacingSmall

    contentItem: Component {
        Rectangle {
            implicitWidth: 188
            implicitHeight: 1
            color: control.FluentLook.scheme.dividerStroke
        }
    }
}
