// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-progressbar.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// linear progress indicator specs
// (https://m3.material.io/components/progress-indicators/specs).
//
// A 4 px track, radius 2, the accent at 24 % with the accent filling it from
// the start. While the amount is not known two bars of the accent run
// through it, the second a beat behind the first.
// DECISION: under reduced motion (Ljos.Design's Motion.reduced) nothing
// travels: one bar fills the middle half of the track and its opacity
// pulses slowly.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Design

T.ProgressBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    readonly property bool __dark: control.Material.theme === Material.Dark

    contentItem: Component {
        Item {
            id: track

            implicitWidth: 200
            implicitHeight: 4
            clip: control.indeterminate
            opacity: control.enabled ? 1 : M3.disabledContentOpacity

            // The share done, from the start.
            Rectangle {
                visible: !control.indeterminate
                x: control.mirrored ? track.width - width : 0
                width: control.position * track.width
                height: track.height
                radius: 2
                color: control.Material.accent
                Behavior on width {
                    enabled: !Motion.reduced
                    NumberAnimation { duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                }
            }

            // How much is not known: two bars through the track.
            Rectangle {
                id: first
                visible: control.indeterminate && !Motion.reduced
                width: track.width * 0.4
                height: track.height
                radius: 2
                color: control.Material.accent

                SequentialAnimation on x {
                    running: control.indeterminate && !Motion.reduced && control.visible
                    loops: Animation.Infinite
                    NumberAnimation { from: -first.width; to: track.width; duration: 1400; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedAccelerate }
                }
            }
            Rectangle {
                id: second
                visible: control.indeterminate && !Motion.reduced
                width: track.width * 0.2
                height: track.height
                radius: 2
                color: control.Material.accent

                SequentialAnimation on x {
                    running: control.indeterminate && !Motion.reduced && control.visible
                    loops: Animation.Infinite
                    PauseAnimation { duration: 400 }
                    NumberAnimation { from: -second.width; to: track.width; duration: 1000; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate }
                }
            }

            // Reduced motion: one still bar, its opacity pulsing.
            Rectangle {
                id: still
                visible: control.indeterminate && Motion.reduced
                x: track.width / 4
                width: track.width / 2
                height: track.height
                radius: 2
                color: control.Material.accent

                SequentialAnimation on opacity {
                    running: control.indeterminate && Motion.reduced && control.visible
                    loops: Animation.Infinite
                    NumberAnimation { from: 1; to: 0.4; duration: 900 }
                    NumberAnimation { from: 0.4; to: 1; duration: 900 }
                }
            }
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 200
            implicitHeight: 4
            y: (control.height - height) / 2
            height: 4
            radius: 2
            color: M3.alpha(control.Material.accent, 0.24)
            opacity: control.enabled ? 1 : M3.disabledContentOpacity
        }
    }
}
