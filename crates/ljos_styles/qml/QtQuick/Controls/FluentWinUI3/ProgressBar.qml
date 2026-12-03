// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// ProgressBar page, and Microsoft's public WinUI 3 design documentation of
// progress bars (learn.microsoft.com/windows/apps/design/controls/
// progress-controls): a 1 px track in ControlStrongFillColorDefault under
// a 3 px accent indicator with round ends.
//
// DECISION: the indeterminate segment keeps sliding with reduced motion,
// like BusyIndicator's ring: it is the only sign that something is
// happening. It slides only while the bar is shown and indeterminate.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.ProgressBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    contentItem: Component {
        Item {
            id: track

            readonly property var theme: Tokens.of(host.palette)

            implicitWidth: 200
            implicitHeight: theme.progressIndicator
            clip: host.indeterminate

            Rectangle {
                visible: !host.indeterminate
                x: host.mirrored ? track.width - width : 0
                width: host.position * track.width
                height: track.theme.progressIndicator
                y: (track.height - height) / 2
                radius: height / 2
                color: host.enabled ? track.theme.accentDefault : track.theme.accentDisabled
            }

            Rectangle {
                id: sweep

                visible: host.indeterminate
                width: track.width / 3
                height: track.theme.progressIndicator
                y: (track.height - height) / 2
                radius: height / 2
                color: host.enabled ? track.theme.accentDefault : track.theme.accentDisabled

                NumberAnimation on x {
                    from: -sweep.width
                    to: track.width
                    duration: 1500
                    loops: Animation.Infinite
                    running: host.indeterminate && host.visible
                }
            }
        }
    }

    background: Component {
        Item {
            readonly property var theme: Tokens.of(host.palette)

            implicitWidth: 200
            implicitHeight: theme.progressIndicator

            Rectangle {
                width: parent.width
                height: parent.theme.progressTrack
                y: (parent.height - height) / 2
                radius: height / 2
                color: host.enabled ? parent.theme.controlStrongFill : parent.theme.controlStrongFillDisabled
            }
        }
    }
}
