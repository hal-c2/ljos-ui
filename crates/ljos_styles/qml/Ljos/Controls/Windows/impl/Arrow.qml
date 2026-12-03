// Ljos.Controls.Windows: the small solid arrow on scroll bars, spin boxes
// and drop-down buttons, a drawing of our own (CLEAN_ROOM.md) after the
// Qt Windows style's screenshots
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html). `direction` is
// Qt.UpArrow, Qt.DownArrow, Qt.LeftArrow or Qt.RightArrow.
import QtQuick
import QtQuick.Shapes
import Ljos.Controls.Windows

Item {
    id: arrow

    property int direction: Qt.DownArrow
    property color color: WindowsTheme.glyph
    // The arrow's long side; the other is half of it.
    property real size: WindowsTheme.arrowSize

    readonly property bool vertical: direction === Qt.UpArrow || direction === Qt.DownArrow

    implicitWidth: vertical ? size : Math.ceil(size / 2)
    implicitHeight: vertical ? Math.ceil(size / 2) : size

    Shape {
        anchors.fill: parent
        ShapePath {
            strokeColor: "transparent"
            fillColor: arrow.color
            PathSvg {
                path: {
                    const w = arrow.width
                    const h = arrow.height
                    if (arrow.direction === Qt.UpArrow)
                        return "M 0 " + h + " L " + w + " " + h + " L " + (w / 2) + " 0 Z"
                    if (arrow.direction === Qt.LeftArrow)
                        return "M " + w + " 0 L " + w + " " + h + " L 0 " + (h / 2) + " Z"
                    if (arrow.direction === Qt.RightArrow)
                        return "M 0 0 L 0 " + h + " L " + w + " " + (h / 2) + " Z"
                    return "M 0 0 L " + w + " 0 L " + (w / 2) + " " + h + " Z"
                }
            }
        }
    }
}
