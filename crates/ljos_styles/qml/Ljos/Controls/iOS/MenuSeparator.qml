// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' MenuSeparator drawn after Apple's Human Interface Guidelines, "Menus". DECISION: an 8pt gap between groups, in the separator colour at a low alpha.
import QtQuick
import QtQuick.Templates as T

T.MenuSeparator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0

    contentItem: Component {
        Rectangle {
            implicitWidth: IOSTheme.menuWidth
            implicitHeight: IOSTheme.spacing
            color: IOSTheme.alpha(IOSTheme.separator, 0.5)
        }
    }
}
