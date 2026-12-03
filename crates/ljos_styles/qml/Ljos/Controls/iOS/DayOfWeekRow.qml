// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// DayOfWeekRow drawn after Apple's Human Interface Guidelines, "Pickers"
// (date; developer.apple.com/design/human-interface-guidelines/pickers)
// and "Typography": the days' letters over a month, 13-point semibold
// in tertiaryLabel.
import QtQuick
import QtQuick.Templates as T

T.AbstractDayOfWeekRow {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: IOSTheme.spacingSmall
    topPadding: IOSTheme.spacingSmall
    bottomPadding: IOSTheme.spacingSmall

    delegate: Component {
        Text {
            required property string shortName

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: shortName
            font.family: control.font.family
            font.pixelSize: IOSTheme.footnoteSize
            font.weight: Font.DemiBold
            color: IOSTheme.tertiaryLabel
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
