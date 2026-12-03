// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Lists and
// tables": a row that opens more shows a disclosure chevron at its end in
// tertiaryLabel; "Pull-down buttons", "Pop-up buttons": an up-down
// chevron). Points right (start-to-end), down, or up and down.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.iOS.impl

Item {
    id: chevron

    // "right", "left", "down", "up" or "updown".
    property string direction: "right"
    property color color: IOSStyle.tertiaryLabel
    property real lineWidth: 2

    implicitWidth: direction === "right" || direction === "left" ? 8 : 12
    implicitHeight: direction === "right" || direction === "left" ? 13 : (direction === "updown" ? 14 : 8)

    Shape {
        width: chevron.width
        height: chevron.height
        ShapePath {
            strokeColor: chevron.color
            strokeWidth: chevron.lineWidth
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg {
                readonly property real w: chevron.width
                readonly property real h: chevron.height
                readonly property real p: chevron.lineWidth / 2
                path: chevron.direction === "right"
                      ? "M " + p + " " + p + " L " + (w - p) + " " + h / 2 + " L " + p + " " + (h - p)
                      : chevron.direction === "left"
                      ? "M " + (w - p) + " " + p + " L " + p + " " + h / 2 + " L " + (w - p) + " " + (h - p)
                      : chevron.direction === "down"
                      ? "M " + p + " " + p + " L " + w / 2 + " " + (h - p) + " L " + (w - p) + " " + p
                      : chevron.direction === "up"
                      ? "M " + p + " " + (h - p) + " L " + w / 2 + " " + p + " L " + (w - p) + " " + (h - p)
                      : "M " + p + " " + (h * 0.38) + " L " + w / 2 + " " + p + " L " + (w - p) + " " + (h * 0.38)
                        + " M " + p + " " + (h * 0.62) + " L " + w / 2 + " " + (h - p) + " L " + (w - p) + " " + (h * 0.62)
            }
        }
    }
}
