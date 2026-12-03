// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the days' short names over a
// month, small and secondary, the same API as Ljos.Controls' DayOfWeekRow.
// CLEAN_ROOM.md: written from Apple's Human Interface Guidelines
// ("Date pickers", "Typography", "Color") and
// QtQuick/Controls/macOS/impl/README.md ("Calendar").
import QtQuick
import QtQuick.Templates as T

T.AbstractDayOfWeekRow {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: MacOSTheme.spacingSmall
    topPadding: MacOSTheme.spacingSmall
    bottomPadding: MacOSTheme.spacingSmall

    delegate: Component {
        Text {
            required property string shortName

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: shortName
            font.family: control.font.family
            font.pixelSize: MacOSTheme.fontSizeSmall
            font.weight: Font.DemiBold
            color: MacOSTheme.secondaryLabel
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
