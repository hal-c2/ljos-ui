// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' RoundButton drawn after Apple's Human Interface Guidelines, "Buttons" (developer.apple.com/design/human-interface-guidelines/buttons).
//
// A circle, tinted by default: the tint's faint wash with the tint's
// glyph; highlighted, it is filled with the tint and its glyph is white.
// The circle is 34 points in a 44-point target.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.RoundButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property color ink: highlighted ? IOSTheme.onTint : IOSTheme.tint
    readonly property color fill: {
        const base = highlighted ? IOSTheme.tint : IOSTheme.tintedFill
        return down ? IOSTheme.pressed(base) : base
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    topInset: (IOSTheme.minimumTarget - IOSTheme.controlHeight) / 2
    bottomInset: topInset
    leftInset: topInset
    rightInset: topInset
    padding: IOSTheme.spacing
    spacing: IOSTheme.spacingSmall + 2
    hoverEnabled: true
    opacity: enabled ? 1 : IOSTheme.disabledOpacity
    font.pixelSize: IOSTheme.fontSize

    icon.width: IOSTheme.iconSize
    icon.height: IOSTheme.iconSize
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
            opacity: control.down ? 0.7 : 1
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
                color: control.ink
            }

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
            implicitWidth: IOSTheme.controlHeight
            implicitHeight: IOSTheme.controlHeight

            Rectangle {
                width: parent.width
                height: parent.height
                // DECISION: a radius the template leaves at 0 means a
                // circle, as L's doc comment says ("half its height
                // unless told").
                radius: control.radius > 0 ? Math.min(control.radius, Math.min(width, height) / 2)
                                           : Math.min(width, height) / 2
                color: control.fill
                Behavior on color {
                    ColorAnimation { duration: IOSTheme.quick; easing.type: Easing.OutCubic }
                }
                Rectangle {
                    objectName: "checkedMark"
                    x: 2
                    y: 2
                    width: parent.width - 4
                    height: parent.height - 4
                    radius: width / 2
                    color: "transparent"
                    border.width: 1.5
                    border.color: control.ink
                    visible: control.checked
                }
            }
            FocusRing {
                objectName: "focusRing"
                cornerRadius: Math.min(parent.width, parent.height) / 2
                tint: IOSTheme.tint
                shown: control.visualFocus
            }
        }
    }
}
