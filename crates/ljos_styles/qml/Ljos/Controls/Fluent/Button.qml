// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' button, with the same members, drawn as WinUI 3 draws its
// buttons. Sources: Microsoft's public WinUI 3 button page
// (learn.microsoft.com/windows/apps/design/controls/buttons), Fluent 2's
// button guidance (fluent2.design/components/web/react/button) and its
// colour tokens; the content's layout is Ljos.Controls' own Button.qml.
// 32 px tall, padding 11, 5, 11, 6, the 4 px control radius.
//
// `primary` is WinUI's accent button; `subtle` its subtle button, with no
// plate until the pointer is over it. DECISION: Fluent has no destructive
// button, so `destructive` fills it with the critical colour as `primary`
// fills it with the accent. A checked button is an accent button, as
// WinUI's toggle button is when on. DECISION: Fluent's buttons do not
// shrink under a press; the fill and the text's colour say it.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.Button {
    id: host
    // Not `control`: the style's parts have a `control` property, and
    // inside one that name is the part's own.
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property bool primary: false
    property bool destructive: false
    property bool subtle: false
    property bool chevron: false
    property string iconName: ""
    property real iconSize: host.FluentLook.scheme.iconSize
    readonly property bool filled: primary || destructive
    // Rest, hover and press are the fill at full, 90 % and 80 % strength
    // (AccentFillColorDefault, Secondary, Tertiary).
    readonly property color fill: destructive
                                  ? Qt.alpha(host.FluentLook.scheme.danger, down ? 0.8 : hovered ? 0.9 : 1)
                                  : down ? host.FluentLook.scheme.accentTertiary
                                  : hovered ? host.FluentLook.scheme.accentSecondary : host.FluentLook.scheme.accentDefault
    readonly property color ink: !enabled ? (filled || checked ? host.FluentLook.scheme.textOnAccentDisabled : host.FluentLook.scheme.textDisabled)
                                 : destructive ? host.FluentLook.scheme.dangerForeground
                                 : filled || checked ? host.FluentLook.scheme.textOnAccentPrimary
                                 : down ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textPrimary

    icon.width: iconSize
    icon.height: iconSize

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    leftPadding: 11
    rightPadding: 11
    // The icon over the text is taller than a line: half a spacing above
    // and below it, as Ljos.Controls' button keeps.
    topPadding: (contentItem && contentItem.iconOverText !== undefined
                 ? contentItem.iconOverText === true
                 : display === T.AbstractButton.TextUnderIcon) ? host.FluentLook.scheme.spacingSmall : 5
    bottomPadding: (contentItem && contentItem.iconOverText !== undefined
                    ? contentItem.iconOverText === true
                    : display === T.AbstractButton.TextUnderIcon) ? host.FluentLook.scheme.spacingSmall : 6
    spacing: host.FluentLook.scheme.spacing
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    contentItem: Component {
        Item {
            id: content
            // What `display` lets it show: the icon alone, the text alone,
            // or both, the icon over the text or, by default, before it. A
            // button with only one of the two shows it whatever the display,
            // as IconLabel does.
            readonly property bool hasIcon: host.iconName.length > 0 || picture.implicitWidth > 0
            // Text that draws something once its mnemonic markers are gone:
            // a lone "&" goes and "&&" is one "&", so "&" alone is no text.
            readonly property bool hasLabel: host.text.indexOf("&&") >= 0
                                             || host.text.split("&").join("").length > 0
            readonly property bool showsIcon: hasIcon && (host.display !== T.AbstractButton.TextOnly || !hasLabel)
            readonly property bool showsText: hasLabel && (host.display !== T.AbstractButton.IconOnly || !hasIcon)
            readonly property bool under: host.display === T.AbstractButton.TextUnderIcon
            // The icon over the text, both shown: taller than one line.
            readonly property bool iconOverText: under && showsIcon && showsText
            // Which part is shown, from what it shows rather than from
            // `visible`: under a hidden parent nothing is visible, and the
            // button still asks for the room it takes once shown.
            readonly property bool glyphShown: host.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: host.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            // What is drawn at the start, or over the text: the style's own
            // icon, else the button's or its action's.
            readonly property Item mark: glyphShown ? glyph : pictureShown ? picture : null
            readonly property real textWidth: showsText ? label.implicitWidth : 0
            readonly property real textHeight: showsText ? label.implicitHeight : 0
            readonly property real start: mark && !under ? mark.width + (showsText ? host.spacing : 0) : 0
            readonly property real end: host.chevron ? host.spacing + more.width : 0
            // Under, the mark and the text are one block in the middle.
            readonly property real textTop: mark && under ? mark.height + (showsText ? host.spacing : 0) : 0
            readonly property real stacked: textTop + textHeight
            implicitWidth: (under ? Math.max(mark ? mark.width : 0, textWidth) : start + textWidth) + end
            // The mark as it is drawn: `iconSize` is only a limit to a
            // smaller picture.
            implicitHeight: under ? stacked
                                  : Math.max(textHeight, mark ? mark.height : 0)

            // Mirroring moves anchors only, so each part is placed for
            // either direction. Over the text or with no text beside it,
            // the mark is in the middle of what the chevron leaves.
            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.under || !parent.showsText
                   ? (host.mirrored ? parent.end : 0) + (parent.width - parent.end - width) / 2
                   : host.mirrored ? parent.width - width : 0
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: host.iconName
                size: host.iconSize
                color: host.ink
            }

            // Text-less, it is the icon alone, taken from the button or the
            // action it follows, and drawn in the ink unless `icon.color`
            // says otherwise.
            IconLabel {
                id: picture
                objectName: "picture"
                visible: parent.pictureShown
                x: parent.under || !parent.showsText
                   ? (host.mirrored ? parent.end : 0) + (parent.width - parent.end - width) / 2
                   : host.mirrored ? parent.width - width : 0
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                color: host.ink
            }
            // Where the picture would not be shown it loads nothing. Not by
            // writing its own `icon.source`: that would stand for the
            // button's or the action's and be read from this file, so a
            // relative source would be looked for beside it. While `when`
            // does not hold, the picture is told no source of its own again.
            Binding {
                target: picture
                property: "icon.source"
                value: ""
                when: host.iconName.length > 0
                      || host.display === T.AbstractButton.TextOnly && content.hasLabel
            }

            // The text as its mnemonic says: the letter after a lone "&"
            // underlined, "&&" one "&". The keys read `host.text` as
            // written. Its own icon is none; the one at the start is drawn
            // beside it.
            IconLabel {
                id: label
                objectName: "label"
                visible: parent.showsText
                x: host.mirrored ? parent.end : parent.start
                y: parent.under ? (parent.height - parent.stacked) / 2 + parent.textTop : 0
                width: parent.width - parent.start - parent.end
                height: parent.under ? parent.textHeight : parent.height
                icon.name: ""
                icon.source: ""
                text: host.text
                font: host.font
                color: host.ink
                mirrored: host.mirrored
                // Left is the start: a mirrored label sets it at the right.
                // Under its mark, or with nothing beside it, it is centred.
                alignment: (parent.under || !parent.mark && !host.chevron ? Qt.AlignHCenter : Qt.AlignLeft)
                           | Qt.AlignVCenter
            }

            Icon {
                id: more
                objectName: "more"
                visible: host.chevron
                x: host.mirrored ? 0 : parent.width - width
                y: (parent.height - height) / 2
                name: "chevron-down"
                size: 12
                color: host.filled ? host.ink : host.FluentLook.scheme.textSecondary
            }
        }
    }

    background: Component {
        ControlBackground {
            implicitWidth: host.FluentLook.scheme.controlHeight
            implicitHeight: host.FluentLook.scheme.controlHeight
            control: host
            theme: host.FluentLook.scheme.tokens
            accent: host.filled || host.checked
            subtle: host.subtle && !host.filled && !host.checked
            // Destructive: the accent plate in the critical colour.
            tint: host.destructive ? host.FluentLook.scheme.danger : "transparent"

            FocusFrame {
                objectName: "focusRing"
                control: host
                theme: host.FluentLook.scheme.tokens
            }
        }
    }
}
