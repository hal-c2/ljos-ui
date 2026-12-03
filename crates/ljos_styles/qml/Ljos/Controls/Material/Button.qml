// Ljós's dialect in Material 3 (docs/research/native-styles.md): the API
// of crates/ljos_controls/qml/Ljos/Controls/Button.qml, drawn as M3's
// buttons. Sources: m3.material.io/components/buttons/specs (filled,
// filled tonal, text; height 40, full shape, 24 px sides, 16 on an icon's
// side, icon 18, label large), foundations/interaction/states/state-layers;
// the style spec in QtQuick/Controls/Material/impl/README.md.
//
// DECISION (roles, from the spec): `primary` → filled (primary/onPrimary);
// `destructive` → filled in error/onError; `subtle` → text button (no
// container, primary label); none → filled tonal (secondaryContainer).
// A checked button takes the tonal container (M3 toggle button); a filled
// one stays filled, its state says it by the container of the tonal rest.
// `fill` is the container without a state layer: the layers are drawn over
// it by StateLayer and Ripple.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Controls.Material.impl

T.Button {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property bool primary: false
    property bool destructive: false
    property bool subtle: false
    property bool chevron: false
    property string iconName: ""
    property real iconSize: MaterialTheme.iconSizeSmall
    readonly property bool filled: primary || destructive
    // A container is drawn: all but an unchecked text button. Without one a
    // disabled button is drawn at opacity .38 instead of on a .12 container.
    readonly property bool hasContainer: filled || !subtle || checked
    readonly property color fill: destructive ? MaterialTheme.error
                                  : primary ? MaterialTheme.primary
                                  : hasContainer ? MaterialTheme.secondaryContainer
                                  : "transparent"
    // The content colour of the role, enabled.
    readonly property color roleInk: destructive ? MaterialTheme.onError
                                     : primary ? MaterialTheme.onPrimary
                                     : subtle && !checked ? MaterialTheme.primary
                                     : MaterialTheme.onSecondaryContainer
    readonly property color ink: hasContainer && !enabled
                                 ? MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContentOpacity)
                                 : roleInk

    // A picture larger than the style's icons is made no larger.
    icon.width: iconSize
    icon.height: iconSize

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // M3's padding: 24 at the sides, 16 on the icon's side (text button:
    // 12, 16 beside an icon), 16 round an icon alone. Start and end, then
    // each side by the mirroring.
    readonly property bool iconStart: contentItem && contentItem.showsIcon === true && !(contentItem.under === true)
    readonly property bool textShown: contentItem && contentItem.showsText === true
    readonly property real startPad: iconStart ? (subtle && !filled ? 12 : 16) : (subtle && !filled ? 12 : 24)
    readonly property real endPad: chevron ? (subtle && !filled ? 12 : 16)
                                   : !textShown ? startPad
                                   : subtle && !filled ? (iconStart ? 16 : 12) : 24
    leftPadding: mirrored ? endPad : startPad
    rightPadding: mirrored ? startPad : endPad
    // One line is centred in the background's height. The icon over the
    // text is taller, so the button grows to it and keeps half a spacing
    // above and below. Content says whether it stacks with `iconOverText`.
    topPadding: (contentItem && contentItem.iconOverText !== undefined
                 ? contentItem.iconOverText === true
                 : display === T.AbstractButton.TextUnderIcon) ? MaterialTheme.spacing / 2 : 0
    bottomPadding: topPadding
    spacing: MaterialTheme.spacing
    hoverEnabled: true
    // A text button has no container to dim: the whole control fades.
    opacity: enabled || hasContainer ? 1 : MaterialTheme.disabledContentOpacity
    font.pixelSize: MaterialTheme.labelLarge
    font.weight: MaterialTheme.weightMedium

    contentItem: Component {
        Item {
            id: content
            // What `display` lets it show: the icon alone, the text alone,
            // or both, the icon over the text or, by default, before it. A
            // button with only one of the two shows it whatever the display,
            // as IconLabel does.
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
            // Which part is shown, from what it shows rather than from
            // `visible`: under a hidden parent nothing is visible, and the
            // button still asks for the room it takes once shown.
            readonly property bool glyphShown: control.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: control.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            // What is drawn at the start, or over the text.
            readonly property Item mark: glyphShown ? glyph : pictureShown ? picture : null
            readonly property real textWidth: showsText ? label.implicitWidth : 0
            readonly property real textHeight: showsText ? label.implicitHeight : 0
            readonly property real start: mark && !under ? mark.width + (showsText ? control.spacing : 0) : 0
            readonly property real end: control.chevron ? control.spacing + more.width : 0
            // Under, the mark and the text are one block in the middle.
            readonly property real textTop: mark && under ? mark.height + (showsText ? control.spacing : 0) : 0
            readonly property real stacked: textTop + textHeight
            implicitWidth: (under ? Math.max(mark ? mark.width : 0, textWidth) : start + textWidth) + end
            implicitHeight: under ? stacked
                                  : Math.max(textHeight, mark ? mark.height : 0)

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

            // The button's own icon or its action's, in the ink.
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

            Icon {
                id: more
                objectName: "more"
                visible: control.chevron
                x: control.mirrored ? 0 : parent.width - width
                y: (parent.height - height) / 2
                name: "chevron-down"
                size: MaterialTheme.iconSizeSmall
                color: control.ink
            }
        }
    }

    background: Component {
        Item {
            id: bg
            implicitWidth: MaterialTheme.buttonHeight
            implicitHeight: MaterialTheme.buttonHeight

            // Filled and tonal lift a level while hovered (m3 buttons/specs).
            ElevationShadow {
                width: bg.width
                height: bg.height
                elevation: control.hasContainer && !control.subtle && control.enabled
                           && control.hovered && !control.down ? 1 : 0
                radius: surface.radius
                dark: MaterialTheme.dark
            }
            Rectangle {
                id: surface
                width: bg.width
                height: bg.height
                radius: MaterialTheme.full(height)
                color: control.enabled ? control.fill
                       : control.hasContainer ? MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContainerOpacity)
                       : "transparent"
                Behavior on color {
                    ColorAnimation { duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                }
            }
            StateLayer {
                width: bg.width
                height: bg.height
                radius: surface.radius
                ink: control.roleInk
                hovered: control.hovered && control.enabled
                focused: control.visualFocus
                pressed: control.down
            }
            Ripple {
                width: bg.width
                height: bg.height
                clipRadius: surface.radius
                ink: control.roleInk
                pressed: control.down
                pressX: control.pressX
                pressY: control.pressY
            }
            FocusRing {
                target: surface
                targetRadius: surface.radius
                shown: control.visualFocus
            }
        }
    }
}
