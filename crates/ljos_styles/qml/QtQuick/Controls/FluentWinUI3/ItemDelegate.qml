// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// ItemDelegate page, and Microsoft's public WinUI 3 design documentation
// of list views (learn.microsoft.com/windows/apps/design/controls/
// list-view): a row is a plate inset 4 px from the list's sides, with the
// 4 px control radius, a subtle fill under the pointer and, for the
// current row, the accent pill at its start edge.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.ItemDelegate {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    // The plate is inset 4 px; the text is 12 px inside the plate.
    leftInset: 4
    rightInset: 4
    leftPadding: 16
    rightPadding: 16
    topPadding: 6
    bottomPadding: 6
    spacing: 8

    icon.width: 16
    icon.height: 16

    contentItem: Component {
        IconLabel {
            readonly property var theme: Tokens.of(host.palette)
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            alignment: host.display === IconLabel.IconOnly
                       || host.display === IconLabel.TextUnderIcon ? Qt.AlignCenter : Qt.AlignLeft
            text: host.text
            font: host.font
            color: host.enabled ? theme.textPrimary : theme.textDisabled
        }
    }

    // DECISION: a highlighted delegate is the list's current row, so it
    // gets the pill as well as the plate.
    background: Component {
        SubtleBackground {
            control: host
            highlighted: host.highlighted
            selected: host.highlighted

            FocusFrame {
                control: host
                theme: parent.theme
                margin: 0
            }
        }
    }
}
