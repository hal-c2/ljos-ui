// The Material 3 look of Ljós's ItemDelegate (CLEAN_ROOM.md), written from
// https://m3.material.io/components/lists/specs and the API of
// crates/ljos_controls/qml/Ljos/Controls/ItemDelegate.qml, which it keeps.
//
// An M3 list item: 56 px high, 16 px at the sides, the label in bodyLarge
// onSurface, an optional leading icon in onSurfaceVariant. The highlighted
// row is filled with secondaryContainer; hover, focus and press lay onSurface
// state layers over it and a ripple spreads on a press. Disabled: the whole
// row at .38.
// DECISION: the Ljós ItemDelegate has no subtitle, so there is no second line.
// DECISION: the focus ring is drawn inside the row (a row is usually clipped
// by its list), 2 px in from its edge.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl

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

    padding: MaterialTheme.spacingLarge
    leftPadding: MaterialTheme.spacingLarge
    rightPadding: MaterialTheme.spacingLarge
    spacing: MaterialTheme.spacingLarge
    hoverEnabled: true
    opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity
    font.pixelSize: MaterialTheme.bodyLarge

    icon.width: MaterialTheme.iconSize
    icon.height: MaterialTheme.iconSize
    icon.color: MaterialTheme.onSurfaceVariant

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
                color: MaterialTheme.onSurfaceVariant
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
                color: MaterialTheme.onSurface
            }
        }
    }

    background: Component {
        Item {
            id: row

            implicitWidth: 120
            implicitHeight: MaterialTheme.listItemHeight

            Rectangle {
                width: parent.width
                height: parent.height
                color: control.highlighted ? MaterialTheme.secondaryContainer : "transparent"
                Behavior on color { ColorAnimation { duration: M3.short3 } }
            }
            StateLayer {
                width: parent.width
                height: parent.height
                ink: MaterialTheme.onSurface
                hovered: control.hovered
                focused: control.visualFocus
                pressed: control.down
            }
            Ripple {
                width: parent.width
                height: parent.height
                ink: MaterialTheme.onSurface
                pressed: control.down
                pressX: control.pressX
                pressY: control.pressY
            }

            // FocusRing sits outside its target, so its target is the row
            // less the ring's room: the ring lands on the row's edge.
            Item {
                id: inner
                x: MaterialTheme.focusRingOffset + MaterialTheme.focusRingWidth
                y: x
                width: parent.width - 2 * x
                height: parent.height - 2 * x
            }
            FocusRing {
                target: inner
                shown: control.visualFocus
            }
        }
    }
}
