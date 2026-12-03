// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the ProgressBar page on doc.qt.io and Microsoft's progress bar
// guidelines (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-progress-bars).
// 15 pixels high, a track in a 1-pixel edge filled green from the start
// to the share done. While how much is not known a green segment a
// quarter of the width runs along the track, and only while it is shown.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.ProgressBar {
    // Not `control`: inside a part's component that names the part's
    // own property, which the Windows parts have.
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The fill is inside the edge.
    padding: 1

    contentItem: Component {
        Item {
            id: track

            implicitWidth: 160
            implicitHeight: WindowsStyle.progressHeight - 2
            clip: host.indeterminate

            Rectangle {
                visible: !host.indeterminate
                x: host.mirrored ? track.width - width : 0
                width: host.position * track.width
                height: track.height
                color: host.enabled ? WindowsStyle.progress(host.palette) : WindowsStyle.grayText(host.palette)
            }

            // DECISION: compat has no reduced-motion switch (the dialect
            // reads WindowsTheme.reducedMotion), so the segment always
            // moves here.
            Rectangle {
                id: sweep

                visible: host.indeterminate
                width: track.width / 4
                height: track.height
                color: host.enabled ? WindowsStyle.progress(host.palette) : WindowsStyle.grayText(host.palette)

                NumberAnimation on x {
                    from: host.mirrored ? track.width : -sweep.width
                    to: host.mirrored ? -sweep.width : track.width
                    duration: 2000
                    loops: Animation.Infinite
                    running: host.indeterminate && host.visible
                }
            }
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 160
            implicitHeight: WindowsStyle.progressHeight
            y: (host.height - height) / 2
            height: WindowsStyle.progressHeight
            color: WindowsStyle.progressTrack(host.palette)
            border.width: 1
            border.color: host.enabled ? WindowsStyle.border(host.palette) : WindowsStyle.disabledBorder(host.palette)
        }
    }
}
