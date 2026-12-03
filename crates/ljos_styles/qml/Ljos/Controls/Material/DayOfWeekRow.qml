// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/DayOfWeekRow.qml; m3.material.io/
// components/date-pickers/specs: the weekday labels are body large in
// onSurface, over 40 wide cells.
import QtQuick
import QtQuick.Templates as T

T.AbstractDayOfWeekRow {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 0
    topPadding: MaterialTheme.spacing
    bottomPadding: MaterialTheme.spacing
    font.pixelSize: MaterialTheme.bodyLarge

    delegate: Component {
        Text {
            required property string shortName

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: shortName
            font.pixelSize: MaterialTheme.bodyLarge
            color: MaterialTheme.onSurface
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
