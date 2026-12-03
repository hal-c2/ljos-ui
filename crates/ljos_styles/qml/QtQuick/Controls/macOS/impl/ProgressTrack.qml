// The macOS style of Ljós (CLEAN_ROOM.md): a progress bar, after Apple's
// Human Interface Guidelines ("Progress indicators": bars) and the
// screenshots of https://doc.qt.io/qt-6/qtquickcontrols-macos.html.
//
// A thin rounded well, filled with the accent from its start to the
// progress. Indeterminate, a short accent segment sweeps along it, end to
// end and back; with reduced motion it pulses in place instead.
import QtQuick
import QtQuick.Controls.macOS.impl

Item {
    id: bar

    property var look
    property real position: 0
    property bool indeterminate: false
    property bool mirrored: false
    property real thickness: 6
    property bool running: visible
    property bool dimmed: false

    implicitWidth: 160
    implicitHeight: thickness
    opacity: dimmed ? 0.5 : 1

    Rectangle {
        id: well
        y: (parent.height - height) / 2
        width: parent.width
        height: bar.thickness
        radius: height / 2
        color: bar.look ? bar.look.well : "transparent"
        border.width: 0.5
        border.color: bar.look ? bar.look.fieldStroke : "transparent"
        clip: bar.indeterminate

        Rectangle {
            visible: !bar.indeterminate && bar.position > 0
            x: bar.mirrored ? parent.width - width : 0
            width: Math.max(height, Math.min(1, bar.position) * parent.width)
            height: parent.height
            radius: parent.radius
            color: bar.look ? bar.look.accent : "transparent"
        }

        Rectangle {
            id: sweep
            visible: bar.indeterminate
            width: Math.max(height, parent.width * 0.3)
            height: parent.height
            radius: parent.radius
            color: bar.look ? bar.look.accent : "transparent"
            x: Aqua.reducedMotion ? (parent.width - width) / 2 : 0

            SequentialAnimation on x {
                running: bar.indeterminate && bar.running && !Aqua.reducedMotion
                loops: Animation.Infinite
                NumberAnimation { from: 0; to: well.width - sweep.width; duration: 900; easing.type: Easing.InOutSine }
                NumberAnimation { from: well.width - sweep.width; to: 0; duration: 900; easing.type: Easing.InOutSine }
            }
            SequentialAnimation on opacity {
                running: bar.indeterminate && bar.running && Aqua.reducedMotion
                loops: Animation.Infinite
                onRunningChanged: if (!running) sweep.opacity = 1
                NumberAnimation { to: 0.4; duration: 800; easing.type: Easing.InOutSine }
                NumberAnimation { to: 1; duration: 800; easing.type: Easing.InOutSine }
            }
        }
    }
}
