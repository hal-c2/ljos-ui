// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' row of the days' short names over a month, as WinUI 3's
// calendar view heads its days: caption type in the secondary text colour,
// over cells as wide as the days' own, 40 px. Sources: Microsoft's public
// WinUI 3 calendar view page (learn.microsoft.com/windows/apps/design/
// controls/calendar-view) and typography documentation.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.AbstractDayOfWeekRow {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    font: control.FluentLook.scheme.captionFont
    // The cells touch, as the days under them do.
    spacing: 0
    topPadding: control.FluentLook.scheme.spacingSmall
    bottomPadding: control.FluentLook.scheme.spacingSmall

    // A cell around the name: a text keeps its implicit size to itself,
    // and the cell is 40 px whatever the name measures.
    delegate: Component {
        Item {
            id: cell
            required property string shortName

            implicitWidth: 40
            implicitHeight: control.FluentLook.scheme.controlHeight

            Text {
                anchors.fill: parent
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                text: cell.shortName
                font: control.FluentLook.scheme.captionFont
                color: control.FluentLook.scheme.textSecondary
            }
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
