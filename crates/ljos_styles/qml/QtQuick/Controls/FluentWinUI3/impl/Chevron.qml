// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// the small chevron WinUI 3 draws in a combo box, a split button's
// secondary half, a menu item that opens a submenu or a spin box's
// buttons (learn.microsoft.com/windows/apps/design/controls/combo-box,
// …/controls/menus). Ljós ships no Segoe Fluent Icons, so it is two
// strokes; `direction` is the way it points.
import QtQuick
import QtQuick.Shapes

Item {
    id: chevron

    property color color: "black"
    // Qt.DownArrow, Qt.UpArrow, Qt.LeftArrow or Qt.RightArrow.
    property int direction: Qt.DownArrow
    property real size: 12

    implicitWidth: size
    implicitHeight: size

    Shape {
        width: 12
        height: 12
        x: (chevron.width - width) / 2
        y: (chevron.height - height) / 2
        rotation: chevron.direction === Qt.UpArrow ? 180
                : chevron.direction === Qt.LeftArrow ? 90
                : chevron.direction === Qt.RightArrow ? -90 : 0
        ShapePath {
            strokeColor: chevron.color
            strokeWidth: 1
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: "M 2.5 4.5 L 6 8 L 9.5 4.5" }
        }
    }
}
