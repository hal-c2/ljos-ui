// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// ProgressBar drawn after Apple's Human Interface Guidelines, "Progress
// indicators" (developer.apple.com/design/human-interface-guidelines/progress-indicators):
// a 4-point systemFill track filled from the start in the tint. Not knowing
// how far, a short segment slides along the track, only while the bar is
// shown; with reduced motion it stays at the start and pulses instead.
import QtQuick
import QtQuick.Templates as T

T.ProgressBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    contentItem: Component {
        Item {
            id: track

            implicitWidth: 200
            implicitHeight: IOSTheme.sliderTrack
            clip: control.indeterminate

            Rectangle {
                objectName: "fill"
                visible: !control.indeterminate
                x: control.mirrored ? track.width - width : 0
                width: control.position * track.width
                // On the track, however tall the bar is laid out.
                y: (track.height - height) / 2
                height: IOSTheme.sliderTrack
                radius: height / 2
                color: IOSTheme.tint
            }

            Rectangle {
                id: sweep
                objectName: "sweep"

                // How far along its way the sweep is, 0 to 1. The way is
                // worked out from the track's width as it is now, so the
                // sweep follows a track that is laid out or resized after
                // it starts. At rest it is at the start of the track.
                property real phase: way > 0 ? width / way : 0
                readonly property real way: track.width + width
                readonly property real along: phase * way - width

                visible: control.indeterminate
                x: control.mirrored ? track.width - width - along : along
                width: IOSTheme.reducedMotion ? track.width / 3 : track.width / 4
                y: (track.height - height) / 2
                height: IOSTheme.sliderTrack
                radius: height / 2
                color: IOSTheme.tint
                opacity: 1

                NumberAnimation on phase {
                    from: 0
                    to: 1
                    duration: 1400
                    loops: Animation.Infinite
                    running: control.indeterminate && control.visible && !IOSTheme.reducedMotion
                    // A stopped sweep is put back at the start, where the
                    // pulse shows it.
                    onRunningChanged: if (!running) sweep.phase = Qt.binding(() => sweep.way > 0 ? sweep.width / sweep.way : 0)
                }
                SequentialAnimation on opacity {
                    running: control.indeterminate && control.visible && IOSTheme.reducedMotion
                    loops: Animation.Infinite
                    onRunningChanged: if (!running) sweep.opacity = 1
                    NumberAnimation { to: 0.4; duration: 800; easing.type: Easing.InOutSine }
                    NumberAnimation { to: 1; duration: 800; easing.type: Easing.InOutSine }
                }
            }
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 200
            implicitHeight: IOSTheme.sliderTrack
            y: (control.height - height) / 2
            height: IOSTheme.sliderTrack
            radius: height / 2
            color: IOSTheme.systemFill
        }
    }
}
