// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the weeks' numbers beside a
// month, small and secondary as the days' names over it, the same API as
// Ljos.Controls' WeekNumberColumn. CLEAN_ROOM.md: written from Apple's
// Human Interface Guidelines ("Date pickers", "Typography", "Color") and
// QtQuick/Controls/macOS/impl/README.md ("Calendar").
import QtQuick
import QtQuick.Templates as T

T.AbstractWeekNumberColumn {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: MacOSTheme.spacingSmall
    leftPadding: MacOSTheme.spacingSmall
    rightPadding: MacOSTheme.spacingSmall

    delegate: Component {
        Text {
            required property int weekNumber

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: weekNumber
            font.family: control.font.family
            font.pixelSize: MacOSTheme.fontSizeSmall
            color: MacOSTheme.secondaryLabel
        }
    }

    // The template puts the numbers in it.
    contentItem: Component {
        Item {}
    }
}
