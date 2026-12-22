// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of SplitView on doc.qt.io, and Apple's
// Human Interface Guidelines ("Split views").
//
// A thin divider: a 1-point `separator` line in the middle of a 9-point
// wide grab area, which is the handle the pointer finds. Held down, the
// line takes the accent.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.SplitView {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    handle: Component {
        Item {
            readonly property bool horizontal: control.orientation === Qt.Horizontal

            implicitWidth: horizontal ? 9 : control.width
            implicitHeight: horizontal ? control.height : 9

            Rectangle {
                x: parent.horizontal ? (parent.width - width) / 2 : 0
                y: parent.horizontal ? 0 : (parent.height - height) / 2
                width: parent.horizontal ? 1 : parent.width
                height: parent.horizontal ? parent.height : 1
                color: T.SplitHandle.pressed ? control.look.accent : control.look.separator
            }
        }
    }
}
