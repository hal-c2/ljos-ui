// Ljos.Controls.macOS (docs/DIALECT.md §4.16): an icon. Sources: Apple's
// Human Interface Guidelines ("Icons", "SF Symbols": a symbol takes the
// colour and the weight of the text beside it, 16 points in a regular
// control); crates/ljos_controls/qml/Ljos/Controls/Icon.qml for the API.
//
// DECISION: SF Symbols are Apple's and may not ship outside its
// platforms; the icon is Ljos.Controls' own Lucide set, sized and
// coloured from the item's MacOSLook.scheme.
import QtQuick
import Ljos.Controls as LC
import Ljos.Controls.macOS.impl

LC.Icon {
    id: control
    size: control.MacOSLook.scheme.iconSize
    color: control.MacOSLook.scheme.label
}
