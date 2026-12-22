// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Progress
// indicators": an indeterminate activity indicator is a ring of spokes
// whose brightness turns round, UIActivityIndicatorView's shape). Eight
// spokes, the lead one darkest; it steps a spoke an eighth of a second.
// With Reduce Motion the spokes stay put and the whole ring pulses.
import QtQuick
import QtQuick.Controls.iOS.impl

Item {
    id: spokes

    property color color: IOSStyle.systemGray
    property bool running: true

    implicitWidth: IOSStyle.activitySize
    implicitHeight: IOSStyle.activitySize

    // An item's, so that the step asks for no frames while nobody can see
    // the spokes.
    Item {
        id: turning
        property int step: 0
    }

    NumberAnimation {
        target: turning
        property: "step"
        from: 0
        to: 8
        duration: 1000
        loops: Animation.Infinite
        running: spokes.running && spokes.visible && !IOSStyle.reducedMotion
    }
    SequentialAnimation on opacity {
        running: spokes.running && spokes.visible && IOSStyle.reducedMotion
        loops: Animation.Infinite
        onRunningChanged: if (!running) spokes.opacity = 1
        NumberAnimation { to: 0.4; duration: 800; easing.type: Easing.InOutSine }
        NumberAnimation { to: 1; duration: 800; easing.type: Easing.InOutSine }
    }

    Repeater {
        model: 8

        Rectangle {
            required property int index
            readonly property real size: Math.min(spokes.width, spokes.height)
            // How far behind the lead spoke this one is, 0 to 7.
            readonly property int behind: (Math.floor(turning.step) - index + 16) % 8
            x: (spokes.width - width) / 2
            y: (spokes.height - size) / 2
            width: Math.max(2, size * 0.1)
            height: size * 0.28
            radius: width / 2
            color: spokes.color
            opacity: 1 - behind * 0.1
            // Turned about the ring's centre: a spoke at the top, moved
            // round by its turn.
            transform: Rotation {
                origin.x: width / 2
                origin.y: size / 2
                angle: index * 45
            }
        }
    }
}
