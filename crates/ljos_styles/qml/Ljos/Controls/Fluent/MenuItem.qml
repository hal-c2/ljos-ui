// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' menu row, with the same members, drawn as a row of a
// WinUI 3 menu flyout. Sources: Microsoft's public WinUI 3 menus page
// (learn.microsoft.com/windows/apps/design/controls/menus), Fluent 2's
// colour tokens and this repository's Ljos.Controls MenuItem.qml: a row
// 32 px tall in a 4 px inset plate with the 4 px radius, none at rest,
// SubtleFillColorSecondary under the pointer or on the keys, 12 px of
// padding at its sides, the shortcut in the secondary text colour at the
// end and a chevron where it opens a submenu. The icon (`iconName`, one of
// the style's own, wins over `icon.source` and its action's) is in the
// icons' column, which a row keeps when another has one; `display` shows
// the icon alone or the text alone (AbstractButton.IconOnly, TextOnly), and
// TextUnderIcon draws it beside the text, as by default.
// DECISION: a destructive row's text is in the critical colour; Fluent has
// no destructive menu row. A row the keys are on has the plate, not a ring,
// as a ring would be cut by the flyout's edge.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.MenuItem {
    id: host

    property bool destructive: false
    property string iconName: ""
    // The keys that run it, as a person reads them ("Ctrl+N").
    property string shortcut: ""
    // Keeps the icon's column when this row has none, so its label lines
    // up with the rows that do; on wherever another row of the menu has one.
    property bool iconSpace: menu !== null && menu.hasIcons === true
    readonly property color ink: !enabled ? host.FluentLook.scheme.textDisabled
                                 : destructive ? host.FluentLook.scheme.danger : host.FluentLook.scheme.textPrimary

    // A picture larger than the icons' column is made no larger.
    icon.width: host.FluentLook.scheme.iconSize
    icon.height: host.FluentLook.scheme.iconSize

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             host.FluentLook.scheme.controlHeight + topInset + bottomInset)

    // The plate is inset 4 px at its sides and 2 above and below; the text
    // is 12 px in from the plate.
    leftInset: 4
    rightInset: 4
    topInset: 2
    bottomInset: 2
    padding: 0
    leftPadding: 4 + host.FluentLook.scheme.spacingLarge
    rightPadding: 4 + host.FluentLook.scheme.spacingLarge
    spacing: host.FluentLook.scheme.spacing
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont
    // The chevron is in the row; the template's arrow would lie on it.
    arrow: null

    indicator: Component {
        Icon {
            x: host.mirrored ? host.leftPadding : host.width - width - host.rightPadding
            y: (host.height - height) / 2
            visible: host.checked
            name: "check"
            color: host.ink
        }
    }

    contentItem: Component {
        Item {
            // A row with only one of the two shows it whatever the
            // display, as IconLabel does.
            readonly property bool hasIcon: host.iconName.length > 0 || picture.implicitWidth > 0
            // Text that draws something once its mnemonic markers are gone,
            // as a button's (Button.qml).
            readonly property bool hasLabel: host.text.indexOf("&&") >= 0
                                             || host.text.split("&").join("").length > 0
            readonly property bool showsIcon: hasIcon && (host.display !== T.AbstractButton.TextOnly || !hasLabel)
            readonly property bool showsText: hasLabel && (host.display !== T.AbstractButton.IconOnly || !hasIcon)
            // Which part is shown, from what it shows rather than from
            // `visible`: under a hidden parent nothing is visible, and the
            // row still asks for the room it takes once shown.
            readonly property bool glyphShown: host.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: host.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            readonly property bool keysShown: host.shortcut.length > 0 && host.subMenu === null
            readonly property bool moreShown: host.subMenu !== null
            // The style's own icon, else the row's or its action's.
            readonly property Item mark: glyphShown ? glyph : pictureShown ? picture : null
            readonly property real gutter: mark || host.iconSpace
                                           ? iconSize + host.spacing : 0
            readonly property real end: (keysShown ? keys.implicitWidth + host.spacing : 0)
                                        + (moreShown ? more.width + host.spacing : 0)
                                        + (host.checkable ? host.FluentLook.scheme.iconSize + host.spacing : 0)
            readonly property real iconSize: host.FluentLook.scheme.iconSize
            implicitWidth: gutter + (showsText ? label.implicitWidth : 0) + end
            // A hidden label is still measured: its text's height is not
            // the row's.
            implicitHeight: Math.max(showsText ? label.implicitHeight : 0, host.FluentLook.scheme.iconSize)

            // Mirroring moves anchors only: the icon's column is at the
            // start of the row, and the shortcut, the check's room and the
            // chevron at its end, on either side.
            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: host.mirrored ? parent.width - width : 0
                y: (parent.height - height) / 2
                name: host.iconName
                color: host.ink
            }

            // Text-less, it is the icon alone, centred in the icons' column.
            IconLabel {
                id: picture
                objectName: "picture"
                visible: parent.pictureShown
                x: host.mirrored ? parent.width - parent.iconSize + (parent.iconSize - width) / 2
                                 : (parent.iconSize - width) / 2
                y: (parent.height - height) / 2
                color: host.ink
            }

            // The text as its mnemonic says, a submenu's title too; the
            // keys read `host.text` as written. Its own icon is none:
            // the one in the icons' column is drawn beside it.
            IconLabel {
                id: label
                objectName: "label"
                visible: parent.showsText
                x: host.mirrored ? parent.end : parent.gutter
                width: parent.width - parent.gutter - parent.end
                height: parent.height
                icon.name: ""
                icon.source: ""
                text: host.text
                font: host.font
                color: host.ink
                mirrored: host.mirrored
                // Left is the start: a mirrored label sets it at the right.
                alignment: Qt.AlignLeft | Qt.AlignVCenter
            }

            Text {
                id: keys
                objectName: "keys"
                visible: parent.keysShown
                readonly property real checkSpace: host.checkable ? host.FluentLook.scheme.iconSize + host.spacing : 0
                x: host.mirrored ? checkSpace : parent.width - width - checkSpace
                height: parent.height
                text: host.shortcut
                font: host.FluentLook.scheme.captionFont
                color: host.enabled ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textDisabled
                verticalAlignment: Text.AlignVCenter
            }

            Icon {
                id: more
                objectName: "more"
                visible: parent.moreShown
                // Past the check's room, as the shortcut is: the menu's
                // delegate draws its submenus' rows too, checked or not.
                readonly property real checkSpace: host.checkable ? host.FluentLook.scheme.iconSize + host.spacing : 0
                x: host.mirrored ? checkSpace : parent.width - width - checkSpace
                y: (parent.height - height) / 2
                name: host.mirrored ? "chevron-left" : "chevron-right"
                size: 12
                color: host.enabled ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textDisabled
            }
        }
    }

    // Nested in the menu's corner, its padding in.
    background: Component {
        SubtleBackground {
            implicitWidth: 200
            implicitHeight: host.FluentLook.scheme.controlHeight
            control: host
            theme: host.FluentLook.scheme.tokens
            highlighted: host.highlighted || host.visualFocus
            showPill: false
        }
    }
}
