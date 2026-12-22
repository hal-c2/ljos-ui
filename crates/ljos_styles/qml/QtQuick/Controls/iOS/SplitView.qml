// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Split views" (developer.apple.com/design/human-interface-guidelines/split-views), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.SplitView {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // DECISION: the handle takes 1 point of layout (the separator) and a
    // 44-point target through containmentMask, so panes keep their room.
    handle: Component {
        Item {
            readonly property bool across: host.orientation === Qt.Horizontal

            implicitWidth: across ? IOSStyle.separatorWidth : host.width
            implicitHeight: across ? host.height : IOSStyle.separatorWidth

            containmentMask: QtObject {
                function contains(point: point): bool {
                    return across
                        ? Math.abs(point.x - width / 2) <= IOSStyle.minimumTarget / 2
                        : Math.abs(point.y - height / 2) <= IOSStyle.minimumTarget / 2
                }
            }

            Rectangle {
                anchors.fill: parent
                color: T.SplitHandle.pressed ? host.palette.accent : IOSStyle.separator

                Behavior on color { ColorAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic } }
            }
        }
    }
}
