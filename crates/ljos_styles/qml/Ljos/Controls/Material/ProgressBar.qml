// The Material 3 look of Ljós's ProgressBar (CLEAN_ROOM.md), written from
// https://m3.material.io/components/progress-indicators/specs and the API of
// crates/ljos_controls/qml/Ljos/Controls/ProgressBar.qml, which it keeps.
//
// M3 linear: 4 px high, the active part primary, the track
// secondaryContainer with a 4 px gap between them and a 4 px primary stop
// dot at the track's end. Indeterminate: two primary bars cross the track
// at different speeds; under reduced motion nothing crosses, a short bar
// at the start pulses in opacity instead.
// DECISION: both parts are drawn by the contentItem (the gap has to cut the
// track), so there is no background.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Design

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
            implicitHeight: 4
            clip: control.indeterminate
            scale: control.mirrored ? -1 : 1

            // How far each indeterminate bar has crossed, 0 to 1.
            property real crossOne: 0
            property real crossTwo: 0
            readonly property real edge: control.position * width

            // The track: the whole length while it is not known how far,
            // otherwise what is left after the active part and a 4 px gap.
            Rectangle {
                objectName: "track"
                readonly property real start: control.indeterminate ? 0
                                              : control.position >= 1 ? width : track.edge + 2
                x: start
                y: (track.height - height) / 2
                width: track.width - start
                height: 4
                radius: 2
                visible: width > 0
                color: MaterialTheme.secondaryContainer
            }

            // The stop dot at the track's end.
            Rectangle {
                visible: !control.indeterminate && control.position < 1
                         && track.edge + 2 < track.width - 8
                x: track.width - width - 2
                y: (track.height - height) / 2
                width: 4
                height: 4
                radius: 2
                color: MaterialTheme.primary
            }

            // The active part.
            Rectangle {
                objectName: "fill"
                visible: !control.indeterminate && width > 0
                y: (track.height - height) / 2
                width: control.position <= 0 ? 0
                       : control.position >= 1 ? track.width : Math.max(0, track.edge - 2)
                height: 4
                radius: 2
                color: MaterialTheme.primary
            }

            Rectangle {
                id: barOne
                objectName: "sweep"
                visible: control.indeterminate
                width: Motion.reduced ? track.width / 3 : track.width * 0.45
                x: Motion.reduced ? 0 : -width + track.crossOne * (track.width + width)
                y: (track.height - height) / 2
                height: 4
                radius: 2
                color: MaterialTheme.primary

                SequentialAnimation on opacity {
                    running: control.indeterminate && control.visible && Motion.reduced
                    loops: Animation.Infinite
                    onRunningChanged: if (!running) barOne.opacity = 1
                    NumberAnimation { to: 0.4; duration: 800; easing.type: Easing.InOutSine }
                    NumberAnimation { to: 1; duration: 800; easing.type: Easing.InOutSine }
                }
            }
            Rectangle {
                id: barTwo
                visible: control.indeterminate && !Motion.reduced
                width: track.width * 0.3
                x: -width + track.crossTwo * (track.width + width)
                y: (track.height - height) / 2
                height: 4
                radius: 2
                color: MaterialTheme.primary
            }

            // The second bar starts a little after the first and is quicker.
            ParallelAnimation {
                running: control.indeterminate && control.visible && !Motion.reduced
                loops: Animation.Infinite
                onRunningChanged: if (!running) { track.crossOne = 0; track.crossTwo = 0 }
                NumberAnimation {
                    target: track
                    property: "crossOne"
                    from: 0
                    to: 1
                    duration: 1800
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: M3.standard
                }
                SequentialAnimation {
                    PauseAnimation { duration: 500 }
                    NumberAnimation {
                        target: track
                        property: "crossTwo"
                        from: 0
                        to: 1
                        duration: 1300
                        easing.type: Easing.BezierSpline
                        easing.bezierCurve: M3.standard
                    }
                }
            }
        }
    }
}
