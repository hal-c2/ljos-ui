// Ljos.Controls.Windows (docs/research/native-styles.md): ProgressBar with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a 15px sunken track in a 1px border, filled from the start in green. Not knowing how far, a green segment of a quarter of the track slides along it; with reduced motion it stays at the start and pulses instead, so the wait still shows without anything moving across. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-progress-bars.
import QtQuick
import QtQuick.Templates as T

T.ProgressBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The fill lies inside the border's 1px.
    padding: 1

    contentItem: Component {
        Item {
            id: track

            implicitWidth: 200
            implicitHeight: WindowsTheme.progressHeight - 2
            clip: control.indeterminate

            Rectangle {
                objectName: "fill"
                visible: !control.indeterminate
                x: control.mirrored ? track.width - width : 0
                width: control.position * track.width
                height: track.height
                color: WindowsTheme.progress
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
                width: WindowsTheme.reducedMotion ? track.width / 3 : track.width / 4
                height: track.height
                color: WindowsTheme.progress
                opacity: 1

                NumberAnimation on phase {
                    from: 0
                    to: 1
                    duration: 2000
                    loops: Animation.Infinite
                    running: control.indeterminate && control.visible && !WindowsTheme.reducedMotion
                    // A stopped sweep is put back at the start, where the
                    // pulse shows it.
                    onRunningChanged: if (!running) sweep.phase = Qt.binding(() => sweep.way > 0 ? sweep.width / sweep.way : 0)
                }
                SequentialAnimation on opacity {
                    running: control.indeterminate && control.visible && WindowsTheme.reducedMotion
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
            implicitHeight: WindowsTheme.progressHeight
            y: (control.height - height) / 2
            height: WindowsTheme.progressHeight
            color: WindowsTheme.progressTrack
            border.width: 1
            border.color: WindowsTheme.border
        }
    }
}
