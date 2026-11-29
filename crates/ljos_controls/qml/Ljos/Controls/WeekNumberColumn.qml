// Ljós's own style (docs/DIALECT.md §4.16): the weeks' numbers beside a
// month, muted as the days' names over it are.
import QtQuick
import QtQuick.Templates as T

T.AbstractWeekNumberColumn {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: Theme.spacingSmall
    leftPadding: Theme.spacingSmall
    rightPadding: Theme.spacingSmall
    font.pixelSize: Theme.fontSizeSmall

    delegate: Component {
        Text {
            required property int weekNumber

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: weekNumber
            font.pixelSize: control.font.pixelSize
            color: Theme.textMuted
        }
    }

    // The template puts the numbers in it.
    contentItem: Component {
        Item {}
    }
}
