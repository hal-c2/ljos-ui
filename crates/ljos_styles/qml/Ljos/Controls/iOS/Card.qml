// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Card drawn after Apple's Human Interface Guidelines, "Materials": a frame on the secondary grouped background at the large radius, with a soft shadow in light mode only (dark mode raises by colour, not shadow).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.Frame {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: IOSTheme.spacing + IOSTheme.spacingSmall

    background: Component {
        Item {
            SoftShadow {
                visible: !IOSTheme.dark
                width: parent.width
                height: parent.height
                radius: IOSTheme.radiusLarge
                offset: 2
                spread: 6
                color: IOSTheme.shadow
            }
            Rectangle {
                width: parent.width
                height: parent.height
                radius: IOSTheme.radiusLarge
                color: IOSTheme.secondarySystemGroupedBackground
            }
        }
    }
}
