// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// CheckDelegate page, and Microsoft's public WinUI 3 design documentation
// of check boxes and list views (learn.microsoft.com/windows/apps/design/
// controls/checkbox): the row is a list row's plate, the 20 px box sits at
// the end of it.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.CheckDelegate {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    leftInset: 4
    rightInset: 4
    leftPadding: 16
    rightPadding: 16
    topPadding: 6
    bottomPadding: 6
    spacing: 12

    // A row of a list takes no focus of its own (its view has the keyboard),
    // so it is not a stop for an assistive technology's focus either.
    Accessible.focusable: host.focusPolicy !== Qt.NoFocus

    // At the far end of the row: the right, or the left when mirrored.
    indicator: Component {
        CheckIndicator {
            x: host.mirrored ? host.leftPadding : host.width - width - host.rightPadding
            y: host.topPadding + (host.availableHeight - height) / 2
            control: host
            checkState: host.checkState
        }
    }

    contentItem: Component {
        Item {
            property alias text: label.text
            property alias font: label.font
            property alias color: label.color

            implicitWidth: label.implicitWidth + label.gap
            implicitHeight: label.implicitHeight

            Text {
                id: label
                readonly property var theme: Tokens.of(host.palette)
                readonly property real gap: host.indicator ? host.indicator.width + host.spacing : 0
                x: host.mirrored ? gap : 0
                width: parent.width - gap
                height: parent.height
                text: host.text
                font: host.font
                color: host.enabled ? theme.textPrimary : theme.textDisabled
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }

    background: Component {
        SubtleBackground {
            control: host
            highlighted: host.highlighted

            FocusFrame {
                control: host
                theme: parent.theme
                margin: 0
            }
        }
    }
}
