// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' GroupBox drawn after Apple's Human Interface Guidelines, "Lists and tables": an inset-grouped card with its title above it as an uppercase footnote in the secondary label colour, inset 16.
import QtQuick
import QtQuick.Templates as T

T.GroupBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitLabelWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: IOSTheme.spacing
    padding: IOSTheme.spacing + IOSTheme.spacingSmall
    topPadding: padding + ((label && label.ownTitle === true ? title.length > 0
                                                             : implicitLabelHeight > 0)
                           ? implicitLabelHeight + spacing : 0)

    label: Component {
        Text {
            readonly property bool ownTitle: true
            x: IOSTheme.rowInset
            width: control.availableWidth - (x - control.leftPadding)
            text: control.title.toUpperCase()
            font.family: control.font.family
            font.pixelSize: IOSTheme.footnoteSize
            color: IOSTheme.secondaryLabel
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
            radius: IOSTheme.groupRadius
            color: IOSTheme.secondarySystemGroupedBackground
        }
    }
}
