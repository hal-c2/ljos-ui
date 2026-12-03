// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots
// and the Dial page on doc.qt.io. Windows has no dial of its own, so this
// is the style's other drawings joined: a circle in a 1-pixel edge on the
// button face, a short pointer in the highlight, and notches around it
// where the dial snaps to a step.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.Dial {
    // Not `control`: inside a part's component that names the part's
    // own property, which the Windows parts have.
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The dial's square side, which its parts are measured by.
    readonly property real side: Math.min(width, height)
    // A notch for each step, unless there would be too many to tell apart.
    readonly property int tickCount: {
        if (!(stepSize > 0))
            return 0
        const n = Math.round(Math.abs(to - from) / stepSize) + 1
        return n <= 50 ? n : 0
    }

    background: Component {
        Item {
            implicitWidth: 64
            implicitHeight: 64
            x: (host.width - width) / 2
            y: (host.height - height) / 2
            width: host.side
            height: host.side

            // The room the notches take, so they stay inside the side.
            readonly property real gap: host.tickCount > 1 ? WindowsStyle.tickLength + 2 : 0

            Repeater {
                model: host.tickCount > 1 ? host.tickCount : 0
                delegate: Rectangle {
                    required property int index
                    readonly property real turn: (host.startAngle + (host.endAngle - host.startAngle)
                                                  * index / (host.tickCount - 1)) * Math.PI / 180
                    readonly property real reach: parent.width / 2 - WindowsStyle.tickLength / 2
                    width: 1
                    height: WindowsStyle.tickLength
                    x: parent.width / 2 + Math.sin(turn) * reach - width / 2
                    y: parent.height / 2 - Math.cos(turn) * reach - height / 2
                    rotation: turn * 180 / Math.PI
                    color: host.enabled ? WindowsStyle.borderStrong(host.palette) : WindowsStyle.disabledBorder(host.palette)
                }
            }

            Rectangle {
                anchors.centerIn: parent
                width: parent.width - 2 * parent.gap
                height: width
                radius: width / 2
                color: host.enabled ? WindowsStyle.buttonFace(host.palette) : WindowsStyle.disabledFace(host.palette)
                border.width: 1
                border.color: !host.enabled ? WindowsStyle.disabledBorder(host.palette)
                              : host.hovered ? WindowsStyle.highlight(host.palette)
                              : WindowsStyle.border(host.palette)
            }

            // Windows' dotted focus rectangle, round the square the dial
            // is in.
            FocusFrame {
                control: host
                inset: 0
                visible: host.visualFocus
            }
        }
    }

    // A line from near the rim toward the middle, in the highlight.
    handle: Component {
        Rectangle {
            readonly property real gap: host.tickCount > 1 ? WindowsStyle.tickLength + 2 : 0
            readonly property real reach: host.side / 2 - gap - 3 - height / 2
            readonly property real turn: host.angle * Math.PI / 180

            implicitWidth: 3
            implicitHeight: Math.max(6, host.side / 5)
            x: host.width / 2 + Math.sin(turn) * reach - width / 2
            y: host.height / 2 - Math.cos(turn) * reach - height / 2
            rotation: host.angle
            color: host.enabled ? WindowsStyle.highlight(host.palette) : WindowsStyle.grayText(host.palette)
        }
    }
}
