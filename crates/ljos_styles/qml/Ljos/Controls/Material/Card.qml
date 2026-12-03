// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/Card.qml; m3.material.io/components/
// cards/specs (shape medium 12, padding 16; elevated, filled, outlined).
// DECISION: Ljos.Controls's Card has no variants, is not clickable and is
// flat with a thin edge, so it maps to M3's filled card (surfaceContainer
// Highest), not the elevated one; Frame is the outlined card.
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
            color: MaterialTheme.surfaceContainerHighest
        }
    }
}
