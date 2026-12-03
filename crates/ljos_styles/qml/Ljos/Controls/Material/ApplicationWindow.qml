// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/ApplicationWindow.qml; Material 3's
// colour roles (m3.material.io/styles/color/roles): a window's ground is
// `surface`. Ljós's own drawing (CLEAN_ROOM.md).
import QtQuick
import QtQuick.Templates as T

T.ApplicationWindow {
    id: window

    color: MaterialTheme.surface
    // Ljos.Controls's window sets no font; M3's body medium is the base type.
    font.pixelSize: MaterialTheme.bodyMedium
}
