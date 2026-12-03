// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/GroupBox.qml; m3.material.io outlined
// card (components/cards/specs) with a title in title small
// (styles/typography/type-scale-tokens) in `onSurfaceVariant`.
import QtQuick
import QtQuick.Templates as T

T.GroupBox {
    id: control

    font.pixelSize: MaterialTheme.bodyMedium

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitLabelWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: MaterialTheme.spacing
    padding: MaterialTheme.spacingLarge
    // As Ljos.Controls's: the title asks for room only when there is one.
    topPadding: padding + ((label && label.ownTitle === true ? title.length > 0
                                                             : implicitLabelHeight > 0)
                           ? implicitLabelHeight + spacing : 0)

    label: Component {
        Text {
            readonly property bool ownTitle: true
            x: control.leftPadding
            width: control.availableWidth
            text: control.title
            font.pixelSize: MaterialTheme.titleSmall
            font.family: control.font.family
            font.weight: MaterialTheme.weightMedium
            color: MaterialTheme.onSurfaceVariant
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
        }
    }

    background: Component {
        Rectangle {
            y: control.topPadding - control.padding
            width: control.width
            height: control.height - y
            radius: MaterialTheme.shapeMedium
            color: MaterialTheme.surface
            border.width: 1
            border.color: MaterialTheme.outlineVariant
        }
    }
}
