// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Lists and
// tables", "Menus", "Pickers"): the checkmark a selected row, a checked
// menu item or a check box shows, two strokes drawn with a Shape.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.iOS.impl

Item {
    id: mark

    property color color: IOSStyle.tint
    // The stroke is a little heavier on a small mark (HIG pictures a
    // semibold checkmark).
    property real lineWidth: Math.max(1.5, width / 7)

    implicitWidth: 14
    implicitHeight: 14

    Shape {
        width: mark.width
        height: mark.height
        ShapePath {
            strokeColor: mark.color
            strokeWidth: mark.lineWidth
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            startX: mark.width * 0.12
            startY: mark.height * 0.52
            PathLine { x: mark.width * 0.4; y: mark.height * 0.8 }
            PathLine { x: mark.width * 0.9; y: mark.height * 0.18 }
        }
    }
}
