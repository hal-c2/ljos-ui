// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the ScrollBar page on doc.qt.io and Microsoft's scroll bar guidelines
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-scroll-bars).
// The classic bar: 17 pixels thick, an arrow button at each end that
// steps the view while it is held, and between them the track with the
// thumb. It is there as long as the content overflows (or the policy
// says always); it does not fade.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.ScrollBar {
    // Not `control`: inside a part's component that names the part's
    // own property, which the Windows parts have.
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The thumb runs between the arrows (17 at each end of the length)
    // and keeps 2 pixels from the track's edges across.
    leftPadding: horizontal ? WindowsStyle.scrollBarSize : 2
    rightPadding: horizontal ? WindowsStyle.scrollBarSize : 2
    topPadding: vertical ? WindowsStyle.scrollBarSize : 2
    bottomPadding: vertical ? WindowsStyle.scrollBarSize : 2

    visible: host.policy !== T.ScrollBar.AlwaysOff
             && (host.policy === T.ScrollBar.AlwaysOn || host.size < 1.0)
    // A thumb is never shorter than the bar is thick.
    minimumSize: orientation === Qt.Horizontal ? height / width : width / height

    // The arrow at the start of the bar steps back, as a left-to-right
    // bar is read; a mirrored horizontal bar has them the other way.
    function stepBefore() {
        if (host.horizontal && host.mirrored)
            host.increase()
        else
            host.decrease()
    }
    function stepAfter() {
        if (host.horizontal && host.mirrored)
            host.decrease()
        else
            host.increase()
    }

    contentItem: Component {
        Rectangle {
            implicitWidth: WindowsStyle.scrollBarSize - 4
            implicitHeight: WindowsStyle.scrollBarSize - 4
            color: !host.enabled ? WindowsStyle.scrollThumb(host.palette)
                   : host.pressed ? WindowsStyle.scrollThumbPressed(host.palette)
                   : host.hovered ? WindowsStyle.scrollThumbHover(host.palette)
                   : WindowsStyle.scrollThumb(host.palette)
            opacity: host.enabled ? 1 : 0.5
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: WindowsStyle.scrollBarSize
            implicitHeight: WindowsStyle.scrollBarSize
            color: WindowsStyle.scrollTrack(host.palette)

            // DECISION: the arrows are in the background, over the ends of
            // the track the padding leaves free, and answer their own
            // presses; holding one steps again after a pause, as
            // Windows' arrows do.
            ArrowButton {
                x: 0
                y: 0
                control: host
                direction: host.horizontal ? Qt.LeftArrow : Qt.UpArrow
                hovered: beforeArea.containsMouse
                pressed: beforeArea.pressed
                live: host.enabled

                MouseArea {
                    id: beforeArea
                    anchors.fill: parent
                    hoverEnabled: true
                    onPressed: host.stepBefore()
                }

                Timer {
                    interval: 400
                    repeat: true
                    running: beforeArea.pressed
                    onTriggered: {
                        interval = 50
                        host.stepBefore()
                    }
                    onRunningChanged: if (!running) interval = 400
                }
            }

            ArrowButton {
                x: host.horizontal ? parent.width - width : 0
                y: host.horizontal ? 0 : parent.height - height
                control: host
                direction: host.horizontal ? Qt.RightArrow : Qt.DownArrow
                hovered: afterArea.containsMouse
                pressed: afterArea.pressed
                live: host.enabled

                MouseArea {
                    id: afterArea
                    anchors.fill: parent
                    hoverEnabled: true
                    onPressed: host.stepAfter()
                }

                Timer {
                    interval: 400
                    repeat: true
                    running: afterArea.pressed
                    onTriggered: {
                        interval = 50
                        host.stepAfter()
                    }
                    onRunningChanged: if (!running) interval = 400
                }
            }
        }
    }
}
