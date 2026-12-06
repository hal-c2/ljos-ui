// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's ToolTip
// page, and Microsoft's public WinUI 3 design documentation of tool tips
// (learn.microsoft.com/windows/apps/design/controls/tooltips, …/design/
// style/rounded-corner, …/design/layout/depth-shadow): the flyout's fill
// and 1 px edge on a 4 px radius, padding 8, 6, 8, 8, 12 px text, a shadow
// of depth 8. The delay and the time it stays are the template's, as
// Basic's.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.ToolTip {
    id: host

    readonly property var fluentTokens: Tokens.of(host.palette)

    // Above the middle of what it is about.
    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 3

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 6
    leftPadding: 8
    topPadding: 6
    rightPadding: 8
    bottomPadding: 8

    enter: Transition {
        NumberAnimation {
            property: "opacity"
            from: 0
            to: 1
            duration: host.fluentTokens.fasterDuration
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

    contentItem: Component {
        Text {
            text: host.text
            font.family: host.font.family
            font.pixelSize: host.fluentTokens.captionSize
            wrapMode: Text.Wrap
            color: host.fluentTokens.textPrimary
        }
    }

    background: Component {
        PopupBackground {
            acrylic: true
            theme: host.fluentTokens
            radius: host.fluentTokens.controlCornerRadius
            depth: 8
        }
    }
}
