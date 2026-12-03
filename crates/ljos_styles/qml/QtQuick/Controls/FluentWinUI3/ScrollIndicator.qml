// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// ScrollIndicator page, and Microsoft's public WinUI 3 design
// documentation of scroll bars (learn.microsoft.com/windows/apps/design/
// controls/scroll-controls): only the thin 2 px form of the scroll bar's
// indicator, which no pointer widens.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.ScrollIndicator {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 2

    // Shows while the content moves and fades a while after.
    contentItem: Component {
        Rectangle {
            id: handle

            readonly property var theme: Tokens.of(host.palette)
            readonly property bool shown: host.active && host.size < 1.0

            implicitWidth: 2
            implicitHeight: 2
            radius: 1
            color: host.enabled ? theme.controlStrongFill : theme.controlStrongFillDisabled
            opacity: 0.0

            onShownChanged: {
                if (shown) {
                    fade.stop()
                    opacity = 1
                } else {
                    fade.restart()
                }
            }
            Component.onCompleted: if (shown) opacity = 1

            SequentialAnimation {
                id: fade
                PauseAnimation { duration: 450 }
                NumberAnimation { target: handle; property: "opacity"; to: 0.0; duration: 200 }
            }
        }
    }
}
