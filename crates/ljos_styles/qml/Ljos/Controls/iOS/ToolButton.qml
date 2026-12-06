// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' ToolButton drawn after Apple's Human Interface Guidelines, "Toolbars" and "Buttons" (developer.apple.com/design/human-interface-guidelines/toolbars).
//
// A plain button: tint text and glyph on the bar, no plate, fading to 0.3
// while held. Checked, it is on the tint's faint wash.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.LiquidGlass

T.ToolButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    topInset: (IOSTheme.minimumTarget - IOSTheme.controlHeight) / 2
    bottomInset: topInset
    padding: IOSTheme.spacingSmall
    leftPadding: IOSTheme.spacing
    rightPadding: IOSTheme.spacing
    spacing: IOSTheme.spacingSmall + 2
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
            opacity: control.down ? 0.3 : 1
            Behavior on opacity {
                NumberAnimation { duration: IOSTheme.quick; easing.type: Easing.OutCubic }
            }

            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.textShown && !parent.under ? (control.mirrored ? parent.width - width : 0)
                                                     : (parent.width - width) / 2
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: control.iconName
                size: IOSTheme.iconSize
                color: IOSTheme.tint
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
                color: IOSTheme.tint
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: IOSTheme.controlHeight
            implicitHeight: IOSTheme.controlHeight

            Rectangle {
                width: parent.width
                height: parent.height
                radius: IOSTheme.radius
                visible: !IOSTheme.glass
                color: control.checked || control.highlighted ? IOSTheme.tintedFill : "transparent"
                Behavior on color {
                    ColorAnimation { duration: IOSTheme.quick; easing.type: Easing.OutCubic }
                }
            }
            // DECISION: with Liquid Glass on, a toolbar item is always on
            // glass (docs/research/liquid-glass.md §6): icon items share
            // their toolbar's, an item with text or a highlighted one has
            // its own. Checked, it takes a wash of the tint; highlighted,
            // it is filled with it, as a Done button is.
            Glass {
                width: parent.width
                height: parent.height
                visible: IOSTheme.glass
                size: LiquidGlass.small
                schemeDark: IOSTheme.dark
                highContrast: IOSTheme.highContrast
                borders: IOSStyle.glassBorders
                reducedMotion: IOSTheme.reducedMotion
                glassLook: IOSTheme.glassLook
                prominent: control.highlighted
                tint: control.highlighted ? IOSTheme.tint
                    : control.checked ? IOSTheme.tintedFill
                    : "transparent"
                interactive: true
                pressed: control.down
                pressX: control.pressX - parent.x
                pressY: control.pressY - parent.y
                own: control.highlighted
                     || (control.text.length > 0
                         && (control.display !== T.AbstractButton.IconOnly
                             || control.iconName.length === 0))
            }
            FocusRing {
                objectName: "focusRing"
                cornerRadius: IOSTheme.glass ? height / 2 : IOSTheme.radius
                tint: IOSTheme.tint
                shown: control.visualFocus
            }
        }
    }
}
