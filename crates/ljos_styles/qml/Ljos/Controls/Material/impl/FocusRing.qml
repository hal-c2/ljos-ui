// Material 3's focus indicator (m3.material.io/foundations/interaction/
// states/applying-states, "focus"): a 3 px ring in `secondary`, 2 px
// outside the control's shape, shown only when focus came from the
// keyboard. Ljós's own drawing.
//
// Lay it over the control's background: `FocusRing { target: bg;
// radius: bg.radius; shown: control.visualFocus }`. It sits outside its
// target, so the control must not clip.
import QtQuick
import Ljos.Design
import Ljos.Controls.Material

Rectangle {
    property Item target: parent
    property bool shown: false
    // The shape's own radius; the ring's grows with the offset.
    property real targetRadius: 0

    readonly property real offset: MaterialTheme.focusRingOffset + MaterialTheme.focusRingWidth

    x: (target ? target.x : 0) - offset
    y: (target ? target.y : 0) - offset
    width: (target ? target.width : 0) + 2 * offset
    height: (target ? target.height : 0) + 2 * offset
    radius: targetRadius > 0 ? targetRadius + offset : 0
    color: "transparent"
    border.width: MaterialTheme.focusRingWidth
    border.color: MaterialTheme.focusRing
    opacity: shown ? 1 : 0
    visible: opacity > 0

    Behavior on opacity {
        NumberAnimation { duration: 100; easing.type: Easing.OutCubic }
    }
}
