// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// WeekNumberColumn drawn after Apple's Human Interface Guidelines,
// "Pickers" (date; developer.apple.com/design/human-interface-guidelines/pickers)
// and "Typography": the weeks' numbers beside a month, in caption size in
// tertiaryLabel, as the days' letters over it are.
import QtQuick
import QtQuick.Templates as T

T.AbstractWeekNumberColumn {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: IOSTheme.spacingSmall
    leftPadding: IOSTheme.spacingSmall
    rightPadding: IOSTheme.spacingSmall

    delegate: Component {
        Text {
            required property int weekNumber

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: weekNumber
            font.family: control.font.family
            font.pixelSize: IOSTheme.caption1Size
            color: IOSTheme.tertiaryLabel
        }
    }

    // The template puts the numbers in it.
    contentItem: Component {
        Item {}
    }
}
