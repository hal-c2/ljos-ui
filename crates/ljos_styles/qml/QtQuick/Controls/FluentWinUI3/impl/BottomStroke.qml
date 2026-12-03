// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// the darker bottom edge of WinUI 3's elevation border, which makes a
// button or a field look lifted by a pixel (learn.microsoft.com/windows/
// apps/design/style/color, "ControlElevationBorder" and
// "TextControlElevationBorder"; fluent2.design/elevation).
//
// It fills its parent and draws the parent's rounded outline again in
// `color` and `thickness`, but only its bottom `reach` pixels show, so the
// outline turns to this colour along the bottom edge and up into the
// bottom corners.
import QtQuick

Item {
    id: stroke

    property color color: "transparent"
    property real thickness: 1
    property real radius: 4
    // How far up from the bottom the colour shows: through the corners.
    property real reach: radius + thickness

    width: parent ? parent.width : 0
    height: parent ? parent.height : 0

    Item {
        y: stroke.height - height
        width: stroke.width
        height: Math.min(stroke.height, stroke.reach)
        clip: true

        Rectangle {
            y: parent.height - height
            width: stroke.width
            height: stroke.height
            radius: stroke.radius
            color: "transparent"
            border.width: stroke.thickness
            border.color: stroke.color
        }
    }
}
