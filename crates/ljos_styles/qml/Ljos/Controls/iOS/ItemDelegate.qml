// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' ItemDelegate drawn after Apple's Human Interface Guidelines, "Lists and tables" (developer.apple.com/design/human-interface-guidelines/lists-and-tables).
//
// A 44-point row of an inset grouped list on the secondary grouped
// background, greyer while held, with a hairline under it that starts
// where its text does. `iconName`, one of the style's own icons, wins
// over `icon.source`, and leads the text in the tint. DECISION: the row
// does not know whether it is first or last in its section, so it is
// square; a list that rounds its ends does so itself.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.ItemDelegate {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: IOSTheme.spacing
    leftPadding: IOSTheme.rowInset
    rightPadding: IOSTheme.rowInset
    spacing: IOSTheme.spacing
    hoverEnabled: true
    opacity: enabled ? 1 : IOSTheme.disabledOpacity
    font.pixelSize: IOSTheme.fontSize

    icon.width: IOSTheme.iconSize
    icon.height: IOSTheme.iconSize
    icon.color: IOSTheme.tint

    contentItem: Component {
        Item {
            readonly property bool glyphShown: control.iconName.length > 0
                                               && control.display !== T.AbstractButton.TextOnly
            // The glyph over the text, both shown: one block in the middle.
            readonly property bool under: glyphShown && control.text.length > 0
                                          && control.display === T.AbstractButton.TextUnderIcon
            readonly property real start: glyphShown && !under ? glyph.width + control.spacing : 0
            readonly property real textTop: under ? glyph.height + control.spacing : 0
            readonly property real stacked: textTop + label.implicitHeight
            implicitWidth: under ? Math.max(glyph.width, label.implicitWidth) : start + label.implicitWidth
            implicitHeight: under ? stacked : Math.max(label.implicitHeight, glyphShown ? glyph.height : 0)

            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.under ? (parent.width - width) / 2 : control.mirrored ? parent.width - width : 0
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: control.iconName
                size: IOSTheme.iconSize
                color: IOSTheme.tint
            }

            // The row's own icon, or its action's, as IconLabel draws it,
            // where the style's own icon is not given.
            IconLabel {
                id: label
                objectName: "label"
                x: control.mirrored ? 0 : parent.start
                y: parent.under ? (parent.height - parent.stacked) / 2 + parent.textTop : 0
                width: parent.width - parent.start
                height: parent.under ? implicitHeight : parent.height
                spacing: control.spacing
                mirrored: control.mirrored
                display: parent.glyphShown && (control.display === T.AbstractButton.TextBesideIcon || parent.under)
                         ? T.AbstractButton.TextOnly : control.display
                alignment: control.display === T.AbstractButton.IconOnly
                           || control.display === T.AbstractButton.TextUnderIcon
                           ? Qt.AlignCenter : Qt.AlignLeft | Qt.AlignVCenter
                text: control.text
                font: control.font
                color: IOSTheme.label
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: 120
            implicitHeight: IOSTheme.rowHeight

            RowBackground {
                width: parent.width
                height: parent.height
                down: control.down
                highlighted: control.highlighted
                mirrored: control.mirrored
                fill: IOSTheme.secondarySystemGroupedBackground
                // Under the text: after the inset and the icon's room.
                separatorInset: control.leftPadding
                                + (control.iconName.length > 0 && control.display !== T.AbstractButton.TextOnly
                                   ? IOSTheme.iconSize + control.spacing : 0)
            }
            // Inside the row, so it is not cut off by the next one.
            Rectangle {
                objectName: "focusRing"
                x: 2
                y: 2
                width: parent.width - 4
                height: parent.height - 4
                radius: IOSTheme.radius
                color: "transparent"
                border.width: 2
                border.color: IOSTheme.alpha(IOSTheme.tint, 0.6)
                visible: control.visualFocus
            }
        }
    }
}
