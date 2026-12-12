// The macOS style of Ljós (CLEAN_ROOM.md): the spinning progress
// indicator, after Apple's Human Interface Guidelines ("Progress
// indicators": spinners). Qt's macOS style has no BusyIndicator
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html says it falls back to
// Fusion); Ljós's macOS BusyIndicator draws this, in both modules.
//
// Twelve short spokes round a centre, fading from the leading one, the
// lead stepping round once a second. With reduced motion the spokes
// stand still and the whole pulses, so the wait still shows.
import QtQuick
import QtQuick.Controls.macOS.impl

Item {
    id: spinner

    property var look
    property bool running: true
    property real size: 32

    implicitWidth: size
    implicitHeight: size
    // The spoke that leads, 0 to 11.
    property int lead: 0
    opacity: running ? 1 : 0

    Repeater {
        model: 12
        Rectangle {
            id: spoke
            // How many steps behind the lead it is, 0 to 11.
            readonly property int behind: (spinner.lead - index + 12) % 12
            x: (spinner.width - width) / 2
            y: 0
            width: Math.max(1.5, spinner.width / 12)
            height: spinner.height * 0.28
            radius: width / 2
            color: spinner.look ? spinner.look.secondaryLabel : "gray"
            opacity: 0.25 + 0.75 * Math.max(0, 1 - behind / 8)
            transform: Rotation {
                origin.x: spoke.width / 2
                origin.y: spinner.height / 2
                angle: index * 30
            }
        }
    }

    NumberAnimation on lead {
        running: spinner.running && spinner.visible && !Aqua.reducedMotion
        from: 0
        to: 12
        duration: 1000
        loops: Animation.Infinite
    }

    SequentialAnimation on opacity {
        running: spinner.running && spinner.visible && Aqua.reducedMotion
        loops: Animation.Infinite
        onRunningChanged: if (!running) spinner.opacity = spinner.running ? 1 : 0
        NumberAnimation { to: 0.4; duration: 800; easing.type: Easing.InOutSine }
        NumberAnimation { to: 1; duration: 800; easing.type: Easing.InOutSine }
    }
}
