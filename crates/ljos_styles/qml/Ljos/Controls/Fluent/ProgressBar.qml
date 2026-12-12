// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' progress bar, with the same members, drawn as WinUI 3's
// progress bar. Sources: Microsoft's public progress-controls page
// (learn.microsoft.com/windows/apps/design/controls/progress-controls: a
// 1 px track in ControlStrongFill, a 3 px accent indicator with rounded
// ends), the colour page and this repository's Ljos.Controls ProgressBar.
//
// Not knowing how far, a short segment sweeps along the track; with
// reduced motion it stays at the start and pulses instead, so the wait
// still shows without anything moving across. Nothing runs unless the bar
// is visible and waiting (0 % CPU when idle).
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.ProgressBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    contentItem: Component {
        Item {
            id: track

            implicitWidth: 200
            implicitHeight: host.FluentLook.scheme.progressIndicator
            clip: host.indeterminate

            Rectangle {
                objectName: "fill"
                visible: !host.indeterminate
                x: host.mirrored ? track.width - width : 0
                width: host.position * track.width
                // On the track, however tall the bar is laid out.
                y: (track.height - height) / 2
                height: host.FluentLook.scheme.progressIndicator
                radius: height / 2
                color: host.enabled ? host.FluentLook.scheme.accentDefault : host.FluentLook.scheme.accentDisabled

                // The indicator grows to a new value rather than jumping;
                // none with reduced motion.
                Behavior on width {
                    NumberAnimation {
                        duration: host.FluentLook.scheme.moveDuration(host.FluentLook.scheme.fastDuration)
                        easing.type: Easing.BezierSpline
                        easing.bezierCurve: host.FluentLook.scheme.decelerate
                    }
                }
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

                visible: host.indeterminate
                x: host.mirrored ? track.width - width - along : along
                width: host.FluentLook.scheme.reducedMotion ? track.width / 3 : track.width / 4
                y: (track.height - height) / 2
                height: host.FluentLook.scheme.progressIndicator
                radius: height / 2
                color: host.enabled ? host.FluentLook.scheme.accentDefault : host.FluentLook.scheme.accentDisabled
                opacity: 1

                NumberAnimation on phase {
                    from: 0
                    to: 1
                    // DECISION: one pass in 1.6 s, a little over WinUI's
                    // slow duration times five, which keeps the sweep calm.
                    duration: host.FluentLook.scheme.slowDuration * 5
                    loops: Animation.Infinite
                    running: host.indeterminate && host.visible && !host.FluentLook.scheme.reducedMotion
                    // A stopped sweep is put back at the start, where the
                    // pulse shows it.
                    onRunningChanged: if (!running) sweep.phase = Qt.binding(() => sweep.way > 0 ? sweep.width / sweep.way : 0)
                }
                SequentialAnimation on opacity {
                    running: host.indeterminate && host.visible && host.FluentLook.scheme.reducedMotion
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
            implicitHeight: host.FluentLook.scheme.progressIndicator
            y: (host.height - height) / 2
            height: host.FluentLook.scheme.progressTrack
            radius: height / 2
            color: host.enabled ? host.FluentLook.scheme.controlStrongFill : host.FluentLook.scheme.controlStrongFillDisabled
        }
    }
}
