// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' ToolButton drawn after Apple's Human Interface Guidelines, "Toolbars" and "Buttons" (developer.apple.com/design/human-interface-guidelines/toolbars).
//
// A plain button: tint text and glyph on the bar, no plate, fading to 0.3
// while held. Checked, it is on the tint's faint wash.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.LiquidGlass
import Ljos.Controls.iOS.impl

T.ToolButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    topInset: (control.IOSLook.scheme.minimumTarget - control.IOSLook.scheme.controlHeight) / 2
    bottomInset: topInset
    padding: control.IOSLook.scheme.spacingSmall
    leftPadding: control.IOSLook.scheme.spacing
    rightPadding: control.IOSLook.scheme.spacing
    spacing: control.IOSLook.scheme.spacingSmall + 2
    hoverEnabled: true
    opacity: enabled ? 1 : control.IOSLook.scheme.disabledOpacity
    font.pixelSize: control.IOSLook.scheme.fontSize

    icon.width: control.IOSLook.scheme.iconSize
    icon.height: control.IOSLook.scheme.iconSize
    icon.color: control.IOSLook.scheme.tint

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
                NumberAnimation { duration: control.IOSLook.scheme.quick; easing.type: Easing.OutCubic }
            }

            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.textShown && !parent.under ? (control.mirrored ? parent.width - width : 0)
                                                     : (parent.width - width) / 2
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: control.iconName
                size: control.IOSLook.scheme.iconSize
                color: control.IOSLook.scheme.tint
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
                color: control.IOSLook.scheme.tint
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: control.IOSLook.scheme.controlHeight
            implicitHeight: control.IOSLook.scheme.controlHeight

            Rectangle {
                width: parent.width
                height: parent.height
                radius: control.IOSLook.scheme.radius
                visible: !control.IOSLook.scheme.glass
                color: control.checked || control.highlighted ? control.IOSLook.scheme.tintedFill : "transparent"
                Behavior on color {
                    ColorAnimation { duration: control.IOSLook.scheme.quick; easing.type: Easing.OutCubic }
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
                visible: control.IOSLook.scheme.glass
                size: LiquidGlass.small
                schemeDark: control.IOSLook.scheme.dark
                highContrast: control.IOSLook.scheme.highContrast
                borders: IOSStyle.glassBorders
                reducedMotion: control.IOSLook.scheme.reducedMotion
                glassLook: control.IOSLook.scheme.glassLook
                prominent: control.highlighted
                tint: control.highlighted ? control.IOSLook.scheme.tint
                    : control.checked ? control.IOSLook.scheme.tintedFill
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
                cornerRadius: control.IOSLook.scheme.glass ? height / 2 : control.IOSLook.scheme.radius
                tint: control.IOSLook.scheme.tint
                shown: control.visualFocus
            }
        }
    }
}
