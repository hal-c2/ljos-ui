// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/Pane.qml; m3.material.io colour
// roles: the ground is `surface`. Padding 16 (M3's layout margin).
import QtQuick
import QtQuick.Templates as T

T.Pane {
    id: control

    font.pixelSize: MaterialTheme.bodyMedium

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: MaterialTheme.spacingLarge

    background: Component {
        Rectangle {
            color: MaterialTheme.surface
        }
    }
}
