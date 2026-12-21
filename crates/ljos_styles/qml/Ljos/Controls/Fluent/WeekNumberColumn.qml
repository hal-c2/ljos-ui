// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' week number column, with the same members, the weeks'
// numbers beside a month in the secondary text colour, as a WinUI 3
// calendar draws its day names. Sources: Microsoft's public calendar-view
// page (learn.microsoft.com/windows/apps/design/controls/calendar-view:
// 12 px caption text in 40 px cells) and this repository's Ljos.Controls
// WeekNumberColumn.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.AbstractWeekNumberColumn {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: host.FluentLook.scheme.spacingSmall
    leftPadding: host.FluentLook.scheme.spacingSmall
    rightPadding: host.FluentLook.scheme.spacingSmall
    font: host.FluentLook.scheme.captionFont

    // A cell around the number: a text keeps its implicit size to itself,
    // and the cell is 40 px square whatever the number measures.
    delegate: Component {
        Item {
            id: cell
            required property int weekNumber

            implicitWidth: 40
            implicitHeight: 40

            Text {
                anchors.fill: parent
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                text: cell.weekNumber
                font: host.font
                color: host.FluentLook.scheme.textSecondary
            }
        }
    }

    // The template puts the numbers in it.
    contentItem: Component {
        Item {}
    }
}
