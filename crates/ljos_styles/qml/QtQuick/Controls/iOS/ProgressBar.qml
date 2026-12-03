// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Progress indicators" (developer.apple.com/design/human-interface-guidelines/progress-indicators), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.ProgressBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    opacity: enabled ? 1 : IOSStyle.disabledOpacity

    contentItem: Component {
        Item {
            id: track

            // 0..1 along the indeterminate sweep; only moves while the bar
            // is shown and indeterminate.
            property real sweep: 0
            // Reduce Motion: the segment stays and pulses instead.
            property real pulse: 1

            implicitWidth: 200
            implicitHeight: IOSStyle.progressTrack
            clip: true

            Rectangle {
                visible: !host.indeterminate
                x: host.mirrored ? track.width - width : 0
                width: host.position * track.width
                height: track.height
                radius: height / 2
                color: host.palette.accent

                Behavior on width {
                    enabled: !IOSStyle.reducedMotion
                    NumberAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic }
                }
            }

            Rectangle {
                id: segment

                visible: host.indeterminate
                width: IOSStyle.reducedMotion ? track.width : track.width * 0.3
                height: track.height
                radius: height / 2
                color: host.palette.accent
                x: IOSStyle.reducedMotion ? 0 : -width + track.sweep * (track.width + width)
                opacity: IOSStyle.reducedMotion ? track.pulse : 1
            }

            NumberAnimation {
                target: track
                property: "sweep"
                from: 0
                to: 1
                duration: 1200
                loops: Animation.Infinite
                running: host.indeterminate && host.visible && !IOSStyle.reducedMotion
            }

            SequentialAnimation {
                loops: Animation.Infinite
                running: host.indeterminate && host.visible && IOSStyle.reducedMotion
                NumberAnimation { target: track; property: "pulse"; to: 0.3; duration: 800; easing.type: Easing.InOutSine }
                NumberAnimation { target: track; property: "pulse"; to: 1; duration: 800; easing.type: Easing.InOutSine }
            }
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 200
            implicitHeight: IOSStyle.progressTrack
            y: (host.height - height) / 2
            height: IOSStyle.progressTrack
            radius: height / 2
            color: IOSStyle.systemFill
        }
    }
}
