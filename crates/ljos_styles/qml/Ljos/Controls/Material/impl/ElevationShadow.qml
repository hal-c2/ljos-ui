// Material 3's elevation as a shadow (the style spec,
// QtQuick/Controls/Material/impl/README.md, "Elevation";
// m3.material.io/styles/elevation/tokens, levels 0–5 = 0, 1, 3, 6, 8, 12
// dp): a key shadow, close and darker, and an ambient one, wide and faint,
// both of the shadow colour. A drawing of our own (CLEAN_ROOM.md). Put it
// first in a background, the size of the shape, with the shape's radius.
import QtQuick
import QtQuick.Effects
import Ljos.Controls.Material.impl

Item {
    id: shadow

    // In dp, as Material.elevation is.
    property int elevation: 0
    property real radius: 0
    property color color: M3.shadow
    // Darker in the dark theme, where a shadow shows less.
    property bool dark: false

    visible: elevation > 0

    RectangularShadow {
        width: shadow.width
        height: shadow.height
        radius: shadow.radius
        offset.y: Math.ceil(shadow.elevation / 2)
        blur: shadow.elevation * 1.5 + 1
        color: M3.alpha(shadow.color, shadow.dark ? 0.45 : 0.30)
    }
    RectangularShadow {
        width: shadow.width
        height: shadow.height
        radius: shadow.radius
        offset.y: Math.ceil(shadow.elevation / 3)
        blur: shadow.elevation * 3
        spread: Math.ceil(shadow.elevation / 4)
        color: M3.alpha(shadow.color, shadow.dark ? 0.25 : 0.15)
    }
}
