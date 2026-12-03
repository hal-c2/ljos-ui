// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/Frame.qml; m3.material.io/components/
// cards/specs (outlined card: 1 px outline variant, shape medium 12).
import QtQuick
import QtQuick.Templates as T

T.Frame {
    id: control

    font.pixelSize: MaterialTheme.bodyMedium

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: MaterialTheme.spacingLarge

    background: Component {
        Rectangle {
            radius: MaterialTheme.shapeMedium
            color: MaterialTheme.surface
            border.width: 1
            border.color: MaterialTheme.outlineVariant
        }
    }
}
