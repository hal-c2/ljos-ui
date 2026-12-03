// The Windows style of Ljós (QtQuick.Controls.Windows):
// a check box's box, a drawing of our own
// (CLEAN_ROOM.md) after the Qt Windows style's screenshots
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html) and Windows' check
// boxes (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-check-boxes):
// a 13-pixel square in a dark 1-pixel edge on the field's colour, a tick
// in the text's colour when checked and a filled square when partly
// checked. Under the pointer the edge and the mark take the highlight;
// held down the box is tinted toward it.
import QtQuick
import QtQuick.Shapes
import QtQuick.Templates as T

Rectangle {
    id: box

    property T.AbstractButton control
    property int checkState: control && control.checked ? Qt.Checked : Qt.Unchecked
    readonly property bool hovered: control ? control.enabled && control.hovered : false
    readonly property bool pressed: control ? control.down === true : false
    readonly property color ink: control && !control.enabled ? WindowsStyle.grayText(box.control.palette)
                                 : hovered || pressed ? WindowsStyle.highlight(box.control.palette)
                                 : WindowsStyle.fieldText(box.control.palette)

    implicitWidth: WindowsStyle.indicatorSize
    implicitHeight: WindowsStyle.indicatorSize
    color: control && !control.enabled ? WindowsStyle.disabledFace(box.control.palette)
           : pressed ? WindowsStyle.buttonPressed(box.control.palette) : WindowsStyle.field(box.control.palette)
    border.width: 1
    border.color: control && !control.enabled ? WindowsStyle.disabledBorder(box.control.palette)
                  : hovered || pressed ? WindowsStyle.highlight(box.control.palette) : WindowsStyle.borderStrong(box.control.palette)

    Shape {
        anchors.fill: parent
        visible: box.checkState === Qt.Checked
        ShapePath {
            strokeColor: box.ink
            strokeWidth: 1.5
            fillColor: "transparent"
            capStyle: ShapePath.FlatCap
            joinStyle: ShapePath.MiterJoin
            PathSvg { path: "M 3 6.5 L 5.5 9 L 10 3.5" }
        }
    }

    Rectangle {
        x: 3
        y: 3
        width: parent.width - 6
        height: parent.height - 6
        visible: box.checkState === Qt.PartiallyChecked
        color: box.ink
    }
}
