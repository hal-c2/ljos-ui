// The macOS style of Ljós (CLEAN_ROOM.md): the small marks the controls
// draw (a check mark, a dash, the chevrons of a pop-up button and a
// stepper, a disclosure triangle), drawings of our own after the shapes
// Apple's Human Interface Guidelines show. Each is a stroke on a 16-unit
// grid, scaled to `size`, 2 units wide unless `strokes` says otherwise.
//
// "chevrons-up-down-glass" is macOS 26's pop-up button's pair, measured on
// macOS 27 (PR #942, round 5, at 2x): at 16 each chevron's ink is 7 wide
// and 4.5 high, its stroke 1.5, the two 1.5 apart, 7 by 10.5 in all.
import QtQuick
import QtQuick.Shapes

Item {
    id: glyph

    // "check", "dash", "chevron-up", "chevron-down", "chevrons-up-down",
    // "chevrons-up-down-glass", "chevron-left", "chevron-right", "disclosure" (a triangle pointing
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
        "chevrons-up-down-glass": "M5.25 6.5 L8 3.5 L10.75 6.5 M5.25 9.5 L8 12.5 L10.75 9.5",
        "chevron-left": "M10 4.5 L6.5 8 L10 11.5",
        "chevron-right": "M6 4.5 L9.5 8 L6 11.5",
        "disclosure": "M6 4 L11 8 L6 12 Z",
        "disclosure-open": "M4 6 L12 6 L8 11 Z"
    })
    readonly property bool solid: name === "disclosure" || name === "disclosure-open"
    // The strokes that are not 2 units wide.
    readonly property var strokes: ({
        "chevrons-up-down-glass": 1.5
    })
    // The stroke's width on the 16-unit grid; 0 for a solid mark.
    readonly property real stroke: solid ? 0 : (strokes[name] ?? 2)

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
            strokeWidth: glyph.stroke
            fillColor: glyph.solid ? glyph.color : "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: glyph.paths[glyph.name] ?? "" }
        }
    }
}
