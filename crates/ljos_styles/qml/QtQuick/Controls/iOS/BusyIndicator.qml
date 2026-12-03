// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Progress indicators" (developer.apple.com/design/human-interface-guidelines/progress-indicators), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.BusyIndicator {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    contentItem: Component {
        // A wrapper, so that the fade is ours and the spokes keep their
        // own opacity for Reduce Motion's pulse.
        Item {
            implicitWidth: IOSStyle.activitySize
            implicitHeight: IOSStyle.activitySize
            opacity: host.running ? 1 : 0
            visible: opacity > 0

            Behavior on opacity {
                NumberAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic }
            }

            ActivitySpokes {
                anchors.fill: parent
                color: IOSStyle.systemGray
                running: host.running
            }
        }
    }
}
