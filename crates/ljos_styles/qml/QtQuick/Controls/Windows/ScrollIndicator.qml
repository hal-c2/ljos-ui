// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the ScrollIndicator page on doc.qt.io and Microsoft's scroll bar
// guidelines (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-scroll-bars).
// A thin square thumb, 4 pixels across, that only shows where the view is:
// no track, no arrows, nothing to press.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.ScrollIndicator {
    // Not `control`: inside a part's component that names the part's
    // own property, which the Windows parts have.
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 1

    // Shows while the content moves and fades a while after.
    contentItem: Component {
        Rectangle {
            id: handle

            readonly property bool shown: host.active && host.size < 1.0

            implicitWidth: 4
            implicitHeight: 4
            color: WindowsStyle.scrollThumbHover(host.palette)
            opacity: 0.0

            onShownChanged: {
                if (shown) {
                    fade.stop()
                    opacity = 0.75
                } else {
                    fade.restart()
                }
            }
            Component.onCompleted: if (shown) opacity = 0.75

            SequentialAnimation {
                id: fade
                PauseAnimation { duration: 450 }
                NumberAnimation { target: handle; property: "opacity"; to: 0.0; duration: WindowsStyle.fade }
            }
        }
    }
}
