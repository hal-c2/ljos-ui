// A Material 3 text field's label (the style spec,
// QtQuick/Controls/Material/impl/README.md, "Metrics";
// m3.material.io/components/text-fields/specs): in the field, as large as
// its text, while the field is empty and unfocused; once it is focused or
// has text the label floats to the top, 12 px, inside a filled field and
// across the outline of an outlined one (Qt's docs: "floating placeholder
// text above the control"). A drawing of our own (CLEAN_ROOM.md).
//
// Under reduced motion (Ljos.Design's Motion.reduced) it does not travel:
// it is at its place at once, and only its colour fades.
import QtQuick
import Ljos.Design
import Ljos.Controls.Material.impl

Text {
    id: label

    property bool floating: false
    property bool filled: true
    // Where it rests, vertically centred in the field's text line, and
    // where it floats to: 8 px from the top inside a filled field, the
    // middle of the top edge for an outlined one.
    property real restY: 0
    property real floatY: filled ? 8 : -implicitHeight * floatScale / 2
    // The body large size it rests at and the body small size it floats at.
    property real restSize: 16
    property real floatSize: 12

    readonly property real floatScale: restSize > 0 ? floatSize / restSize : 1

    // Drawn at the size it rests at; floating scales it down.
    font.pixelSize: restSize

    // The width it takes on the outline once floated, for the gap.
    readonly property real floatedWidth: Math.min(width, implicitWidth) * floatScale

    y: floating ? floatY : restY
    scale: floating ? floatScale : 1
    transformOrigin: Item.TopLeft
    elide: Text.ElideRight
    verticalAlignment: Text.AlignTop

    Behavior on y {
        enabled: !Motion.reduced
        NumberAnimation { duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
    }
    Behavior on scale {
        enabled: !Motion.reduced
        NumberAnimation { duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
    }
    Behavior on color {
        ColorAnimation { duration: M3.short3 }
    }
}
