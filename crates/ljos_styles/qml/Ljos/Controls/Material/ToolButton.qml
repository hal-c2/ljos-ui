// Ljós's dialect in Material 3: the API of crates/ljos_controls/qml/Ljos/
// Controls/ToolButton.qml, drawn as M3's standard icon button.
// Sources: m3.material.io/components/icon-buttons/specs (40 round, no
// container, onSurfaceVariant icon 24, selected: primary icon),
// foundations/interaction/states/state-layers.
//
// DECISION: a checked or highlighted tool button only changes its ink to
// primary, as M3's standard toggle icon button does; it draws no container.
// Disabled has no container, so the whole button is drawn at opacity .38.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Controls.Material.impl

T.ToolButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property color ink: checked || highlighted ? MaterialTheme.primary
                                 : MaterialTheme.onSurfaceVariant

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // 8 round an icon in the 40 circle; 12 at the sides of one with text.
    readonly property bool textShown: contentItem && contentItem.textShown === true
    leftPadding: textShown ? 12 : (MaterialTheme.iconButtonSize - MaterialTheme.iconSize) / 2
    rightPadding: leftPadding
    topPadding: 0
    bottomPadding: 0
    spacing: MaterialTheme.spacing
    hoverEnabled: true
    opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity
    font.pixelSize: MaterialTheme.labelLarge
    font.weight: MaterialTheme.weightMedium

    icon.width: MaterialTheme.iconSize
    icon.height: MaterialTheme.iconSize
    icon.color: ink

    contentItem: Component {
        Item {
            readonly property bool glyphShown: control.iconName.length > 0
                                               && control.display !== T.AbstractButton.TextOnly
            readonly property bool textShown: control.text.length > 0
                                              && (control.display !== T.AbstractButton.IconOnly || !glyphShown)
            // The glyph over the text, both shown: one block in the middle.
            readonly property bool under: glyphShown && textShown
                                          && control.display === T.AbstractButton.TextUnderIcon
            readonly property real start: glyphShown && !under ? glyph.width + (textShown ? control.spacing : 0) : 0
            readonly property real textTop: under ? glyph.height + control.spacing : 0
            readonly property real stacked: textTop + label.implicitHeight
            implicitWidth: under ? Math.max(glyph.width, label.implicitWidth)
                                 : start + (textShown ? label.implicitWidth : 0)
            implicitHeight: under ? stacked
                                  : Math.max(textShown ? label.implicitHeight : 0, glyphShown ? glyph.height : 0)

            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.textShown && !parent.under ? (control.mirrored ? parent.width - width : 0)
                                                     : (parent.width - width) / 2
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: control.iconName
                size: MaterialTheme.iconSize
                color: control.ink
            }

            // The button's own icon, or its action's, as IconLabel draws
            // it, where the style's own icon is not given.
            IconLabel {
                id: label
                objectName: "label"
                visible: parent.textShown || !parent.glyphShown
                x: control.mirrored ? 0 : parent.start
                y: parent.under ? (parent.height - parent.stacked) / 2 + parent.textTop : 0
                width: parent.width - parent.start
                height: parent.under ? implicitHeight : parent.height
                spacing: control.spacing
                mirrored: control.mirrored
                display: parent.glyphShown ? T.AbstractButton.TextOnly : control.display
                text: control.text
                font: control.font
                color: control.ink
            }
        }
    }

    background: Component {
        Item {
            id: bg
            implicitWidth: MaterialTheme.iconButtonSize
            implicitHeight: MaterialTheme.iconButtonSize

            // No container: the shape is only what the layers fill.
            Rectangle {
                id: shape
                width: bg.width
                height: bg.height
                radius: MaterialTheme.full(height)
                color: "transparent"
            }
            StateLayer {
                width: bg.width
                height: bg.height
                radius: shape.radius
                ink: control.ink
                hovered: control.hovered && control.enabled
                focused: control.visualFocus
                pressed: control.down
            }
            Ripple {
                width: bg.width
                height: bg.height
                clipRadius: shape.radius
                ink: control.ink
                pressed: control.down
                pressX: control.pressX
                pressY: control.pressY
            }
            FocusRing {
                target: shape
                targetRadius: shape.radius
                shown: control.visualFocus
            }
        }
    }
}
