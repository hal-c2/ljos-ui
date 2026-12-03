// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' MenuItem drawn after Apple's Human Interface Guidelines, "Menus": a 44pt row, a 17pt label, its icon at the trailing end, destructive rows in the system red, a checkmark in the tint at the leading end of a checked row, the shortcut as a secondary footnote, a systemFill wash where highlighted.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls as L

T.MenuItem {
    id: control

    property bool destructive: false
    property string iconName: ""
    // The keys that run it, as a person reads them ("Ctrl+N").
    property string shortcut: ""
    // Kept for the API's sake: an iOS row's icon is at its trailing end, so
    // no column at the start is kept for it (DECISION).
    property bool iconSpace: menu !== null && menu.hasIcons === true
    readonly property color ink: destructive ? IOSTheme.destructive : IOSTheme.label

    icon.width: IOSTheme.iconSize
    icon.height: IOSTheme.iconSize

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             IOSTheme.rowHeight)

    padding: 0
    leftPadding: IOSTheme.rowInset
    rightPadding: IOSTheme.rowInset
    spacing: IOSTheme.spacing
    hoverEnabled: true
    font.pixelSize: IOSTheme.fontSize
    opacity: enabled ? 1 : IOSTheme.disabledOpacity
    // The chevron is in the row; the template's arrow would lie on it.
    arrow: null

    indicator: Component {
        Checkmark {
            x: control.mirrored ? control.width - width - control.rightPadding : control.leftPadding
            y: (control.height - height) / 2
            width: IOSTheme.iconSizeSmall
            height: IOSTheme.iconSizeSmall
            visible: control.checked
            color: IOSTheme.tint
        }
    }

    contentItem: Component {
        Item {
            readonly property bool hasIcon: control.iconName.length > 0 || picture.implicitWidth > 0
            readonly property bool hasLabel: control.text.indexOf("&&") >= 0
                                             || control.text.split("&").join("").length > 0
            readonly property bool showsIcon: hasIcon && (control.display !== T.AbstractButton.TextOnly || !hasLabel)
            readonly property bool showsText: hasLabel && (control.display !== T.AbstractButton.IconOnly || !hasIcon)
            readonly property bool glyphShown: control.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: control.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            readonly property bool keysShown: control.shortcut.length > 0 && control.subMenu === null
            readonly property bool moreShown: control.subMenu !== null
            readonly property real iconSize: IOSTheme.iconSize
            // The checkmark's room at the start, kept while the row can be checked.
            readonly property real lead: control.checkable ? IOSTheme.iconSizeSmall + control.spacing : 0
            readonly property real trail: (glyphShown || pictureShown ? iconSize + control.spacing : 0)
                                          + (moreShown ? more.width + control.spacing : 0)
            readonly property real end: trail + (keysShown ? keys.implicitWidth + control.spacing : 0)
            implicitWidth: lead + (showsText ? label.implicitWidth : 0) + end
            implicitHeight: Math.max(showsText ? label.implicitHeight : 0, IOSTheme.iconSize)

            IconLabel {
                id: label
                objectName: "label"
                visible: parent.showsText
                x: control.mirrored ? parent.end : parent.lead
                width: parent.width - parent.lead - parent.end
                height: parent.height
                icon.name: ""
                icon.source: ""
                text: control.text
                font: control.font
                color: control.ink
                mirrored: control.mirrored
                alignment: Qt.AlignLeft | Qt.AlignVCenter
            }

            Text {
                id: keys
                objectName: "keys"
                visible: parent.keysShown
                x: control.mirrored ? parent.trail : parent.width - width - parent.trail
                height: parent.height
                text: control.shortcut
                font.family: control.font.family
                font.pixelSize: IOSTheme.footnoteSize
                color: IOSTheme.secondaryLabel
                verticalAlignment: Text.AlignVCenter
            }

            L.Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: control.mirrored ? 0 : parent.width - width - (parent.moreShown ? more.width + control.spacing : 0)
                y: (parent.height - height) / 2
                name: control.iconName
                size: IOSTheme.iconSize
                color: control.destructive ? IOSTheme.destructive : IOSTheme.label
            }

            IconLabel {
                id: picture
                objectName: "picture"
                visible: parent.pictureShown
                x: control.mirrored ? 0 : parent.width - width - (parent.moreShown ? more.width + control.spacing : 0)
                y: (parent.height - height) / 2
                color: control.destructive ? IOSTheme.destructive : IOSTheme.label
            }

            Chevron {
                id: more
                objectName: "more"
                visible: parent.moreShown
                x: control.mirrored ? 0 : parent.width - width
                y: (parent.height - height) / 2
                direction: control.mirrored ? "left" : "right"
                color: IOSTheme.tertiaryLabel
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: IOSTheme.menuWidth
            implicitHeight: IOSTheme.rowHeight

            Rectangle {
                width: parent.width
                height: parent.height
                color: control.highlighted || control.down || control.hovered
                       ? IOSTheme.systemFill : "transparent"
            }
            FocusRing {
                gap: 0
                shown: control.visualFocus
                tint: IOSTheme.tint
            }
        }
    }
}
