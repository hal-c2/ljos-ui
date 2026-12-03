// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Pane drawn after Apple's Human Interface Guidelines, "Color": a plain area of the grouped background; a group raised from it is a Card or a Frame.
import QtQuick
import QtQuick.Templates as T

T.Pane {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: IOSTheme.spacing + IOSTheme.spacingSmall

    background: Component {
        Rectangle {
            color: IOSTheme.systemGroupedBackground
        }
    }
}
