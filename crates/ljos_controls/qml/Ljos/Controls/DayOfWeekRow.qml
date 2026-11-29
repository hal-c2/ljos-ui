// Ljós's own style (docs/DIALECT.md §4.16): the days' short names over a
// month, muted beside the days themselves.
import QtQuick
import QtQuick.Templates as T

T.AbstractDayOfWeekRow {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: Theme.spacingSmall
    topPadding: Theme.spacingSmall
    bottomPadding: Theme.spacingSmall
    font.pixelSize: Theme.fontSizeSmall

    delegate: Component {
        Text {
            required property string shortName

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: shortName
            font.pixelSize: control.font.pixelSize
            color: Theme.textMuted
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
