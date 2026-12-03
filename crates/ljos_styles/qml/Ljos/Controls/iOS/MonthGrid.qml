// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// MonthGrid drawn after Apple's Human Interface Guidelines, "Pickers"
// (date; developer.apple.com/design/human-interface-guidelines/pickers):
// a month's days as 20-point numbers in the label colour, the days of the
// months beside it in tertiaryLabel, and today in the tint, semibold.
import QtQuick
import QtQuick.Templates as T

T.AbstractMonthGrid {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: IOSTheme.spacingSmall

    delegate: Component {
        Text {
            required property var model

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: model.day
            font.family: control.font.family
            font.pixelSize: IOSTheme.title3Size
            font.weight: model.today ? Font.DemiBold : Font.Normal
            color: model.today ? IOSTheme.tint
                 : model.month === control.month ? IOSTheme.label : IOSTheme.tertiaryLabel
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
