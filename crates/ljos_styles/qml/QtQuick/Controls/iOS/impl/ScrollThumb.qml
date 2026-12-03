// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Scroll views" (developer.apple.com/design/human-interface-guidelines/scroll-views), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
// The thumb of a scroll bar or indicator: a round pill, label at 35 %,
// 3 points thick (6 when `thick`), inset in the area the template gives
// it. It fades in at once and out slowly; nothing runs while it is idle.
import QtQuick
import QtQuick.Controls.iOS.impl

Item {
    id: thumb

    property bool vertical: true
    property bool shown: false
    property bool thick: false

    readonly property real thickness: thick ? 6 : 3

    implicitWidth: 6
    implicitHeight: 6
    opacity: shown ? 1 : 0
    visible: opacity > 0

    Behavior on opacity {
        NumberAnimation {
            duration: thumb.shown ? IOSStyle.quick : IOSStyle.sheet
            easing.type: Easing.OutCubic
        }
    }

    Rectangle {
        // Against the edge of the area, the way UIScrollView's sits.
        x: thumb.vertical ? parent.width - width : 0
        y: thumb.vertical ? 0 : parent.height - height
        width: thumb.vertical ? thumb.thickness : parent.width
        height: thumb.vertical ? parent.height : thumb.thickness
        radius: Math.min(width, height) / 2
        color: IOSStyle.alpha(IOSStyle.label, 0.35)

        Behavior on width { NumberAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic } }
        Behavior on height { NumberAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic } }
    }
}
