// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Button drawn after Apple's Human Interface Guidelines, "Buttons" (developer.apple.com/design/human-interface-guidelines/buttons).
//
// `primary` is a filled button (tint plate, white semibold text); the
// default is tinted (the tint's faint wash, tint text); `subtle` is plain
// (no plate, tint text); `destructive` makes each of them red. The plate
// is 34 points tall inside a 44-point target. Pressed, a plate darkens
// and a plain label fades to 0.3.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.LiquidGlass
import Ljos.Controls.iOS.impl

T.Button {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property bool primary: false
    property bool destructive: false
    property bool subtle: false
    property bool chevron: false
    property string iconName: ""
    property real iconSize: control.IOSLook.scheme.iconSize
    // DECISION: `filled` is what HIG calls a filled button, `primary`; a
    // destructive button that is not primary is tinted red, not filled.
    readonly property bool filled: primary
    readonly property color accent: destructive ? control.IOSLook.scheme.destructive : control.IOSLook.scheme.tint
    // The tinted look: a light wash of the accent.
    readonly property color wash: destructive ? control.IOSLook.scheme.destructiveTintedFill : control.IOSLook.scheme.tintedFill
    // The plate's colour; transparent for a plain button.
    readonly property color fill: {
        const base = filled ? accent : wash
        if (subtle && !filled)
            return checked ? base : "transparent"
        return down ? control.IOSLook.scheme.pressed(base) : base
    }
    // The label's colour.
    readonly property color ink: filled ? control.IOSLook.scheme.onTint : accent

    icon.width: iconSize
    icon.height: iconSize

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The plate is 34 points in a 44-point target.
    topInset: (control.IOSLook.scheme.minimumTarget - control.IOSLook.scheme.controlHeight) / 2
    bottomInset: topInset
    // A checkable one keeps room for the ring a check draws inside its
    // edge, whether checked or not, so checking it does not resize it.
    padding: 0
    leftPadding: control.IOSLook.scheme.spacingLarge - 2 + (control.checkable ? 2 : 0)
    rightPadding: leftPadding
    // The icon over the text is taller than one line, so the button grows
    // to it and keeps half a spacing above and below. Content says whether
    // it draws the icon over the text with `iconOverText`, as the style's
    // own does; for content a caller gives that does not say, the display
    // decides.
    topPadding: (contentItem && contentItem.iconOverText !== undefined
                 ? contentItem.iconOverText === true
                 : display === T.AbstractButton.TextUnderIcon) ? control.IOSLook.scheme.spacing / 2 : 0
    bottomPadding: (contentItem && contentItem.iconOverText !== undefined
                    ? contentItem.iconOverText === true
                    : display === T.AbstractButton.TextUnderIcon) ? control.IOSLook.scheme.spacing / 2 : 0
    spacing: control.IOSLook.scheme.spacingSmall + 2
    hoverEnabled: true
    opacity: enabled ? 1 : control.IOSLook.scheme.disabledOpacity
    font.pixelSize: control.IOSLook.scheme.fontSize
    font.weight: filled ? Font.DemiBold : Font.Normal

    contentItem: Component {
        Item {
            id: content
            // A plain button's label fades while it is held, as UIKit's.
            opacity: control.subtle && !control.filled && control.down ? 0.3 : 1
            Behavior on opacity {
                NumberAnimation { duration: control.IOSLook.scheme.quick; easing.type: Easing.OutCubic }
            }

            readonly property bool hasIcon: control.iconName.length > 0 || picture.implicitWidth > 0
            // Text that draws something once its mnemonic markers are gone:
            // a lone "&" goes and "&&" is one "&", so "&" alone is no text.
            readonly property bool hasLabel: control.text.indexOf("&&") >= 0
                                             || control.text.split("&").join("").length > 0
            readonly property bool showsIcon: hasIcon && (control.display !== T.AbstractButton.TextOnly || !hasLabel)
            readonly property bool showsText: hasLabel && (control.display !== T.AbstractButton.IconOnly || !hasIcon)
            readonly property bool under: control.display === T.AbstractButton.TextUnderIcon
            // The icon over the text, both shown: taller than one line.
            readonly property bool iconOverText: under && showsIcon && showsText
            readonly property bool glyphShown: control.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: control.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            readonly property Item mark: glyphShown ? glyph : pictureShown ? picture : null
            readonly property real textWidth: showsText ? label.implicitWidth : 0
            readonly property real textHeight: showsText ? label.implicitHeight : 0
            readonly property real start: mark && !under ? mark.width + (showsText ? control.spacing : 0) : 0
            readonly property real end: control.chevron ? control.spacing + more.width : 0
            readonly property real textTop: mark && under ? mark.height + (showsText ? control.spacing : 0) : 0
            readonly property real stacked: textTop + textHeight
            implicitWidth: (under ? Math.max(mark ? mark.width : 0, textWidth) : start + textWidth) + end
            implicitHeight: under ? stacked
                                  : Math.max(textHeight, mark ? mark.height : 0)

            // Mirroring moves anchors only, so each part is placed for
            // either direction.
            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.under || !parent.showsText
                   ? (control.mirrored ? parent.end : 0) + (parent.width - parent.end - width) / 2
                   : control.mirrored ? parent.width - width : 0
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: control.iconName
                size: control.iconSize
                color: control.ink
            }

            IconLabel {
                id: picture
                objectName: "picture"
                visible: parent.pictureShown
                x: parent.under || !parent.showsText
                   ? (control.mirrored ? parent.end : 0) + (parent.width - parent.end - width) / 2
                   : control.mirrored ? parent.width - width : 0
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                color: control.ink
            }
            // Where the picture would not be shown it loads nothing.
            Binding {
                target: picture
                property: "icon.source"
                value: ""
                when: control.iconName.length > 0
                      || control.display === T.AbstractButton.TextOnly && content.hasLabel
            }

            IconLabel {
                id: label
                objectName: "label"
                visible: parent.showsText
                x: control.mirrored ? parent.end : parent.start
                y: parent.under ? (parent.height - parent.stacked) / 2 + parent.textTop : 0
                width: parent.width - parent.start - parent.end
                height: parent.under ? parent.textHeight : parent.height
                icon.name: ""
                icon.source: ""
                text: control.text
                font: control.font
                color: control.ink
                mirrored: control.mirrored
                alignment: (parent.under || !parent.mark && !control.chevron ? Qt.AlignHCenter : Qt.AlignLeft)
                           | Qt.AlignVCenter
            }

            Chevron {
                id: more
                objectName: "more"
                visible: control.chevron
                x: control.mirrored ? 0 : parent.width - width
                y: (parent.height - height) / 2
                direction: "down"
                color: control.ink
                lineWidth: 2
            }
        }
    }

    background: Component {
        Item {
            id: face
            implicitWidth: control.IOSLook.scheme.controlHeight
            implicitHeight: control.IOSLook.scheme.controlHeight
            // Liquid Glass (iOS 26; docs/research/liquid-glass.md §5): a
            // button with a plate is a capsule of glass, tinted, or filled
            // with the accent when it is the filled one; a plain one stays
            // plain. It brightens where it is pressed.
            readonly property bool glassy: control.IOSLook.scheme.glass && (control.filled || !control.subtle)

            Glass {
                width: parent.width
                height: parent.height
                visible: face.glassy
                size: LiquidGlass.small
                schemeDark: control.IOSLook.scheme.dark
                highContrast: control.IOSLook.scheme.highContrast
                borders: IOSStyle.glassBorders
                reducedMotion: control.IOSLook.scheme.reducedMotion
                glassLook: control.IOSLook.scheme.glassLook
                prominent: control.filled
                // The filled button is the accent; the default, tinted
                // one is a wash of it over the glass, never its plate.
                tint: control.filled ? control.accent : control.wash
                interactive: true
                pressed: control.down
                pressX: control.pressX - face.x
                pressY: control.pressY - face.y
            }
            Rectangle {
                id: plate
                width: parent.width
                height: parent.height
                radius: face.glassy ? height / 2 : control.IOSLook.scheme.radius
                color: face.glassy ? "transparent" : control.fill
                Behavior on color {
                    ColorAnimation { duration: control.IOSLook.scheme.quick; easing.type: Easing.OutCubic }
                }

                // Checked: a ring in the ink, inside the edge, so the
                // state is not the fill alone.
                Rectangle {
                    objectName: "checkedMark"
                    x: 2
                    y: 2
                    width: parent.width - 4
                    height: parent.height - 4
                    radius: Math.max(0, parent.radius - 2)
                    color: "transparent"
                    border.width: 1.5
                    border.color: control.ink
                    visible: control.checked
                }
            }
            // Outside the plate, in the tint, where a key brought the focus.
            FocusRing {
                objectName: "focusRing"
                cornerRadius: face.glassy ? height / 2 : control.IOSLook.scheme.radius
                tint: control.accent
                shown: control.visualFocus
            }
        }
    }
}
