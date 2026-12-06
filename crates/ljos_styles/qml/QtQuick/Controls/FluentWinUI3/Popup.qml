// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's Popup
// page, and Microsoft's public WinUI 3 design documentation of flyouts
// (learn.microsoft.com/windows/apps/design/controls/dialogs-and-flyouts/
// flyouts, …/design/layout/depth-shadow): the 8 px overlay radius, the
// flyout's fill and a shadow of depth 16.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.Popup {
    id: host

    readonly property var fluentTokens: Tokens.of(host.palette)

    // Behind a modal popup, WinUI's smoke; a modeless one dims nothing.
    T.Overlay.modal: Rectangle {
        color: host.fluentTokens.smokeFill
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: 12

    // A fade is not movement, so it keeps its time with reduced motion.
    enter: Transition {
        NumberAnimation {
            property: "opacity"
            from: 0
            to: 1
            duration: host.fluentTokens.fastDuration
        }
    }
    exit: Transition {
        NumberAnimation {
            property: "opacity"
            from: 1
            to: 0
            duration: host.fluentTokens.fasterDuration
        }
    }

    background: Component {
        PopupBackground {
            acrylic: true
            theme: host.fluentTokens
            depth: 16
        }
    }
}
