// Ljos.Controls.Windows (docs/research/native-styles.md): Button with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a square 1px push button on the button face, tinted toward the highlight under the pointer, with a dotted focus rectangle. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-command-buttons.
// `primary` is the default button (a doubled highlight edge), `destructive`
// fills with the danger colour, `subtle` is the flat toolbar button, and
// `chevron` ends in a down arrow. A checked button is drawn as a hovered
// one, as Windows does.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import Ljos.Design
import Ljos.Controls.Windows.impl

T.Button {
    id: host
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property bool primary: false
    property bool destructive: false
    property bool subtle: false
    property bool chevron: false
    property string iconName: ""
    property real iconSize: WindowsTheme.iconSize
    readonly property bool filled: primary || destructive
    // Ljos.Controls' API names the face's colour; here it is the face a
    // Windows push button has in each state (only a destructive one is
    // filled with a colour of its own).
    readonly property color fill: destructive
                                  ? (down ? WindowsTheme.dangerPressed
                                     : hovered ? WindowsTheme.dangerHover : WindowsTheme.danger)
                                  : (down ? WindowsTheme.buttonPressed
                                     : hovered || checked ? WindowsTheme.buttonHover : WindowsTheme.buttonFace)
    // Only the danger fill changes the ink; the other faces are light
    // enough for the button text colour, and a disabled one is gray.
    readonly property color ink: !enabled ? WindowsTheme.grayText
                                 : destructive ? WindowsTheme.textOnDanger : WindowsTheme.buttonText

    // A picture larger than the style's icons is made no larger.
    icon.width: iconSize
    icon.height: iconSize

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // Windows' push button pads 8 across and 2 down (its 23px height
    // comes from the face's minimum, ctrl-command-buttons / vis-layout).
    padding: WindowsTheme.spacing + 1
    // The icon over the text is taller than one line, so the button grows
    // to it and keeps a little air above and below.
    topPadding: (contentItem && contentItem.iconOverText !== undefined
                 ? contentItem.iconOverText === true
                 : display === T.AbstractButton.TextUnderIcon) ? WindowsTheme.spacingSmall : 2
    bottomPadding: (contentItem && contentItem.iconOverText !== undefined
                    ? contentItem.iconOverText === true
                    : display === T.AbstractButton.TextUnderIcon) ? WindowsTheme.spacingSmall : 2
    spacing: WindowsTheme.spacingSmall
    hoverEnabled: true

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
            // underlined, "&&" one "&". The keys read `control.text` as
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

            // The down arrow Windows draws on a button that opens something.
            Arrow {
                id: more
                objectName: "more"
                visible: host.chevron
                direction: Qt.DownArrow
                x: host.mirrored ? 0 : parent.width - width
                y: (parent.height - height) / 2
                color: !host.enabled ? WindowsTheme.grayText
                       : host.destructive ? host.ink : WindowsTheme.glyph
            }
        }
    }

    background: Component {
        ButtonFace {
            control: host
            isDefault: host.primary
            destructive: host.destructive
            flat: host.subtle
            // The face draws a checked state as a hovered one and the
            // focus rectangle itself; these two keep the names the
            // observer and the scenarios find them by.
            Item {
                objectName: "checkedMark"
                visible: host.checked
            }
            Item {
                objectName: "focusRing"
                visible: host.visualFocus
            }
        }
    }
}
