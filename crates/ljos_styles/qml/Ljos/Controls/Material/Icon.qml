// Ljós's dialect in Material 3 (docs/research/native-styles.md): an icon.
// Sources: m3.material.io/styles/icons (24 px, a 2 px stroke at that
// size, the content colour of what holds it); crates/ljos_controls/qml/
// Ljos/Controls/Icon.qml for the API.
//
// DECISION: Material Symbols are not bundled (a font Ljós does not ship);
// the icon is Ljos.Controls's own Lucide set, which draws strokes of the
// same weight on the same 24-unit grid, sized and coloured from
// MaterialTheme.
import QtQuick
import Ljos.Controls as LC

LC.Icon {
    size: MaterialTheme.iconSize
    color: MaterialTheme.onSurfaceVariant
}
