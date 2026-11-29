// Ljós's own style (docs/DIALECT.md §4.16): a month's days in the theme's
// text, the days of the months beside it muted, and today in the accent
// a link is drawn in, so it stands out on every surface the grid is on.
import QtQuick
import QtQuick.Templates as T

T.AbstractMonthGrid {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: Theme.spacingSmall
    font.pixelSize: Theme.fontSize

    delegate: Component {
        Text {
            required property var model

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: model.day
            font.pixelSize: control.font.pixelSize
            font.bold: model.today
            color: model.today ? Theme.link
                 : model.month === control.month ? Theme.text : Theme.textMuted
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
