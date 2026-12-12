// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' MenuItem drawn after Apple's Human Interface Guidelines, "Menus": a 44pt row, a 17pt label, its icon at the trailing end, destructive rows in the system red, a checkmark in the tint at the leading end of a checked row, the shortcut as a secondary footnote, a systemFill wash where highlighted.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls as L
import Ljos.Controls.iOS.impl

T.MenuItem {
    id: control

    property bool destructive: false
    property string iconName: ""
    // The keys that run it, as a person reads them ("Ctrl+N").
    property string shortcut: ""
    // Kept for the API's sake: an iOS row's icon is at its trailing end, so
    // no column at the start is kept for it (DECISION).
    property bool iconSpace: menu !== null && menu.hasIcons === true
    readonly property color ink: destructive ? control.IOSLook.scheme.destructive : control.IOSLook.scheme.label

    icon.width: control.IOSLook.scheme.iconSize
    icon.height: control.IOSLook.scheme.iconSize

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             control.IOSLook.scheme.rowHeight)

    padding: 0
    leftPadding: control.IOSLook.scheme.rowInset
    rightPadding: control.IOSLook.scheme.rowInset
    spacing: control.IOSLook.scheme.spacing
    hoverEnabled: true
    font.pixelSize: control.IOSLook.scheme.fontSize
    opacity: enabled ? 1 : control.IOSLook.scheme.disabledOpacity
    // The chevron is in the row; the template's arrow would lie on it.
    arrow: null

    indicator: Component {
        Checkmark {
            x: control.mirrored ? control.width - width - control.rightPadding : control.leftPadding
            y: (control.height - height) / 2
            width: control.IOSLook.scheme.iconSizeSmall
            height: control.IOSLook.scheme.iconSizeSmall
            visible: control.checked
            color: control.IOSLook.scheme.tint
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
            readonly property real iconSize: control.IOSLook.scheme.iconSize
            // The checkmark's room at the start, kept while the row can be checked.
            readonly property real lead: control.checkable ? control.IOSLook.scheme.iconSizeSmall + control.spacing : 0
            readonly property real trail: (glyphShown || pictureShown ? iconSize + control.spacing : 0)
                                          + (moreShown ? more.width + control.spacing : 0)
            readonly property real end: trail + (keysShown ? keys.implicitWidth + control.spacing : 0)
            implicitWidth: lead + (showsText ? label.implicitWidth : 0) + end
            implicitHeight: Math.max(showsText ? label.implicitHeight : 0, control.IOSLook.scheme.iconSize)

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
                font.pixelSize: control.IOSLook.scheme.footnoteSize
                color: control.IOSLook.scheme.secondaryLabel
                verticalAlignment: Text.AlignVCenter
            }

            L.Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: control.mirrored ? 0 : parent.width - width - (parent.moreShown ? more.width + control.spacing : 0)
                y: (parent.height - height) / 2
                name: control.iconName
                size: control.IOSLook.scheme.iconSize
                color: control.destructive ? control.IOSLook.scheme.destructive : control.IOSLook.scheme.label
            }

            IconLabel {
                id: picture
                objectName: "picture"
                visible: parent.pictureShown
                x: control.mirrored ? 0 : parent.width - width - (parent.moreShown ? more.width + control.spacing : 0)
                y: (parent.height - height) / 2
                color: control.destructive ? control.IOSLook.scheme.destructive : control.IOSLook.scheme.label
            }

            Chevron {
                id: more
                objectName: "more"
                visible: parent.moreShown
                x: control.mirrored ? 0 : parent.width - width
                y: (parent.height - height) / 2
                direction: control.mirrored ? "left" : "right"
                color: control.IOSLook.scheme.tertiaryLabel
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: control.IOSLook.scheme.menuWidth
            implicitHeight: control.IOSLook.scheme.rowHeight

            Rectangle {
                width: parent.width
                height: parent.height
                color: control.highlighted || control.down || control.hovered
                       ? control.IOSLook.scheme.systemFill : "transparent"
            }
            FocusRing {
                gap: 0
                shown: control.visualFocus
                tint: control.IOSLook.scheme.tint
            }
        }
    }
}
