// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/Label.qml; m3.material.io colour
// roles (onSurface for text) and type scale (body medium 14).
// Muted text is `onSurfaceVariant`: set `color: MaterialTheme.onSurfaceVariant`.
import QtQuick
import QtQuick.Templates as T

T.Label {
    color: MaterialTheme.onSurface
    linkColor: MaterialTheme.primary
    font.pixelSize: MaterialTheme.bodyMedium
}
