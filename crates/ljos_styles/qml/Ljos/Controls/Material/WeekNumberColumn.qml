// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/WeekNumberColumn.qml; m3.material.io
// colour roles and type scale: week numbers are body small in
// onSurfaceVariant, so they sit behind the days.
import QtQuick
import QtQuick.Templates as T

T.AbstractWeekNumberColumn {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 0
    leftPadding: MaterialTheme.spacing
    rightPadding: MaterialTheme.spacing
    font.pixelSize: MaterialTheme.bodySmall

    delegate: Component {
        Text {
            required property int weekNumber

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: weekNumber
            font.pixelSize: MaterialTheme.bodySmall
            color: MaterialTheme.onSurfaceVariant
        }
    }

    // The template puts the numbers in it.
    contentItem: Component {
        Item {}
    }
}
