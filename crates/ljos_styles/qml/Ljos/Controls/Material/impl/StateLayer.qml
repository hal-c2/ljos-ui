// A Material 3 state layer (the style spec,
// QtQuick/Controls/Material/impl/README.md, "States";
// m3.material.io/foundations/interaction/states/state-layers): the
// content colour laid over a container, at 8 % while hovered, 10 % while
// focused by a key or pressed, 16 % while dragged. A drawing of our own
// (CLEAN_ROOM.md). Size and place it over the shape it lights; give it the
// shape's radius (or per-corner radii).
import QtQuick
import Ljos.Controls.Material.impl

Rectangle {
    id: layer

    // The ink: onSurface on a surface, onPrimary on a filled control, the
    // accent on a selected one.
    property color ink: "#000000"
    property bool hovered: false
    property bool focused: false
    property bool pressed: false
    property bool dragged: false

    readonly property real level: M3.stateOpacity(pressed, dragged, focused, hovered)

    color: M3.alpha(ink, level)
    // Comes in quickly and leaves slower, so a quick press still shows.
    Behavior on color {
        ColorAnimation {
            duration: layer.level > 0 ? M3.short1 : M3.short3
            easing.type: Easing.BezierSpline
            easing.bezierCurve: M3.standard
        }
    }
}
