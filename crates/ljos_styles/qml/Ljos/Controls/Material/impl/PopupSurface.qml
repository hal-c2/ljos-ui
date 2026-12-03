// Material 3's raised surface for a popup, a menu, a dialog or a combo
// box's list (m3.material.io/styles/elevation/tokens; components/menus
// and dialogs/specs): a container colour at a level's shadow. M3 tints by
// colour, not by a border, so there is none. Ljós's own drawing.
import QtQuick
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material

Item {
    id: surface

    property color color: MaterialTheme.surfaceContainer
    property real radius: MaterialTheme.shapeExtraSmall
    // In dp: 3 (level 2) for a menu, 6 (level 3) for a dialog.
    property real elevation: 3

    ElevationShadow {
        width: surface.width
        height: surface.height
        elevation: surface.elevation
        radius: surface.radius
        dark: MaterialTheme.dark
    }

    Rectangle {
        width: surface.width
        height: surface.height
        radius: surface.radius
        color: surface.color
    }
}
