// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a month's days in the label
// colour, those of the months beside it secondary, and today in the accent,
// the same API as Ljos.Controls' MonthGrid. CLEAN_ROOM.md: written from
// Apple's Human Interface Guidelines ("Date pickers", "Typography",
// "Color") and QtQuick/Controls/macOS/impl/README.md ("Calendar").
import QtQuick
import QtQuick.Templates as T

T.AbstractMonthGrid {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: MacOSTheme.spacingSmall

    delegate: Component {
        Text {
            required property var model

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: model.day
            font.family: control.font.family
            font.pixelSize: MacOSTheme.fontSize
            font.bold: model.today
            color: model.today ? MacOSTheme.accent
                 : model.month === control.month ? MacOSTheme.label : MacOSTheme.secondaryLabel
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
