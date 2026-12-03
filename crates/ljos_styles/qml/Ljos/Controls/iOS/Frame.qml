// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Frame drawn after Apple's Human Interface Guidelines, "Lists and tables": an inset-grouped card, the secondary grouped background at the group radius, with no border.
import QtQuick
import QtQuick.Templates as T

T.Frame {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: IOSTheme.spacing + IOSTheme.spacingSmall

    background: Component {
        Rectangle {
            radius: IOSTheme.groupRadius
            color: IOSTheme.secondarySystemGroupedBackground
        }
    }
}
