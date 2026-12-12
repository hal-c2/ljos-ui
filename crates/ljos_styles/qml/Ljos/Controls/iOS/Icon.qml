// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Icon, with the iOS defaults of Apple's Human Interface Guidelines, "Icons" (developer.apple.com/design/human-interface-guidelines/icons).
//
// DECISION: it wraps Ljos.Controls' Icon, so `name`, `size`, `color`,
// `strokeWidth`, `filled` and `paths` are exactly its own, and only the
// defaults of `size` and `color` change: the style's icon size and the
// label colour.
import QtQuick
import Ljos.Controls as L
import Ljos.Controls.iOS.impl

L.Icon {
    id: control
    size: control.IOSLook.scheme.iconSize
    color: control.IOSLook.scheme.label
}
