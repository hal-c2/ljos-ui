// The macOS style of Ljós (CLEAN_ROOM.md): the small marks the controls
// draw (a check mark, a dash, the chevrons of a pop-up button and a
// stepper, a disclosure triangle), drawings of our own after the shapes
// Apple's Human Interface Guidelines show. Each is a stroke on a 16-unit
// grid, scaled to `size`.
import QtQuick
import QtQuick.Shapes

Item {
    id: glyph

    // "check", "dash", "chevron-up", "chevron-down", "chevrons-up-down",
    // "chevron-left", "chevron-right", "disclosure" (a triangle pointing
    // right), "disclosure-open" (pointing down).
    property string name: ""
    property real size: 16
    property color color: "black"

    readonly property var paths: ({
        "check": "M3.5 8.5 L6.5 11.5 L12.5 4.5",
        "dash": "M4 8 L12 8",
        "chevron-up": "M4.5 10 L8 6.5 L11.5 10",
        "chevron-down": "M4.5 6 L8 9.5 L11.5 6",
        "chevrons-up-down": "M5 6.5 L8 3.5 L11 6.5 M5 9.5 L8 12.5 L11 9.5",
        "chevron-left": "M10 4.5 L6.5 8 L10 11.5",
        "chevron-right": "M6 4.5 L9.5 8 L6 11.5",
        "disclosure": "M6 4 L11 8 L6 12 Z",
        "disclosure-open": "M4 6 L12 6 L8 11 Z"
    })
    readonly property bool solid: name === "disclosure" || name === "disclosure-open"

    implicitWidth: size
    implicitHeight: size
    Accessible.ignored: true

    Shape {
        width: 16
        height: 16
        transform: Scale {
            xScale: glyph.size / 16
            yScale: glyph.size / 16
        }
        ShapePath {
            strokeColor: glyph.color
            strokeWidth: glyph.solid ? 0 : 2
            fillColor: glyph.solid ? glyph.color : "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: glyph.paths[glyph.name] ?? "" }
        }
    }
}
