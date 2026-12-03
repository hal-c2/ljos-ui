// Ljos.Controls.Windows (docs/research/native-styles.md): MenuItem with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a 22px row with a 28px gutter at its start for the check mark or icon, the text after it, the shortcut muted at the end and a right arrow where it opens a submenu; the row under the pointer or the keys is filled with the hover fill. A checked row shows its tick in place of its icon, as Win32 menus do (DECISION). Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.MenuItem {
    id: control

    property bool destructive: false
    property string iconName: ""
    // The keys that run it, as a person reads them ("Ctrl+N").
    property string shortcut: ""
    // Kept for the API: this style's rows always have the gutter, so the
    // labels line up whether or not any row has an icon.
    property bool iconSpace: menu !== null && menu.hasIcons === true
    readonly property color ink: !enabled ? WindowsTheme.grayText
                                 : destructive ? WindowsTheme.danger : WindowsTheme.windowText

    // A picture larger than the gutter's room is made no larger.
    icon.width: WindowsTheme.iconSize
    icon.height: WindowsTheme.iconSize

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             WindowsTheme.menuItemHeight)

    padding: 0
    leftPadding: 0
    rightPadding: WindowsTheme.spacing
    spacing: WindowsTheme.spacing
    hoverEnabled: true
    // The arrow is in the row; the template's arrow would lie on it.
    arrow: null

    // The tick in the gutter, centred in its 28px.
    indicator: Component {
        Icon {
            x: control.mirrored ? control.width - (menuGutter + width) / 2 : (menuGutter - width) / 2
            y: (control.height - height) / 2
            readonly property real menuGutter: 28
            visible: control.checked
            name: "check"
            size: WindowsTheme.iconSizeSmall
            color: control.ink
        }
    }

    contentItem: Component {
        Item {
            // The gutter's width is the same for every row (cmd-menus).
            readonly property real gutter: 28
            // A row with only one of the two shows it whatever the
            // display, as IconLabel does.
            readonly property bool hasIcon: control.iconName.length > 0 || picture.implicitWidth > 0
            // Text that draws something once its mnemonic markers are gone,
            // as a button's (Button.qml).
            readonly property bool hasLabel: control.text.indexOf("&&") >= 0
                                             || control.text.split("&").join("").length > 0
            readonly property bool showsIcon: hasIcon && (control.display !== T.AbstractButton.TextOnly || !hasLabel)
            readonly property bool showsText: hasLabel && (control.display !== T.AbstractButton.IconOnly || !hasIcon)
            // Which part is shown, from what it shows rather than from
            // `visible`: under a hidden parent nothing is visible, and the
            // row still asks for the room it takes once shown.
            readonly property bool glyphShown: control.iconName.length > 0 && showsIcon && !control.checked
            readonly property bool pictureShown: control.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
                                                 && !control.checked
            readonly property bool keysShown: control.shortcut.length > 0 && control.subMenu === null
            readonly property bool moreShown: control.subMenu !== null
            readonly property real end: (keysShown ? keys.implicitWidth + control.spacing : 0)
                                        + (moreShown ? more.width + control.spacing : 0)
            readonly property real iconSize: WindowsTheme.iconSize
            implicitWidth: gutter + (showsText ? label.implicitWidth : 0) + end
            // A hidden label is still measured: its text's height is not
            // the row's.
            implicitHeight: Math.max(showsText ? label.implicitHeight : 0, WindowsTheme.iconSize)

            // Mirroring moves anchors only: the gutter is at the start of
            // the row, and the shortcut and the arrow at its end, on either
            // side.
            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: control.mirrored ? parent.width - (parent.gutter + width) / 2 : (parent.gutter - width) / 2
                y: (parent.height - height) / 2
                name: control.iconName
                size: WindowsTheme.iconSize
                color: !control.enabled ? WindowsTheme.grayText
                       : control.destructive ? WindowsTheme.danger : WindowsTheme.textMuted
            }

            // Text-less, it is the icon alone, centred in the gutter.
            IconLabel {
                id: picture
                objectName: "picture"
                visible: parent.pictureShown
                x: control.mirrored ? parent.width - (parent.gutter + width) / 2 : (parent.gutter - width) / 2
                y: (parent.height - height) / 2
                color: !control.enabled ? WindowsTheme.grayText
                       : control.destructive ? WindowsTheme.danger : WindowsTheme.textMuted
            }

            // The text as its mnemonic says, a submenu's title too; the
            // keys read `control.text` as written. Its own icon is none:
            // the one in the gutter is drawn beside it.
            IconLabel {
                id: label
                objectName: "label"
                visible: parent.showsText
                x: control.mirrored ? parent.end : parent.gutter
                width: parent.width - parent.gutter - parent.end
                height: parent.height
                icon.name: ""
                icon.source: ""
                text: control.text
                font: control.font
                color: control.ink
                mirrored: control.mirrored
                // Left is the start: a mirrored label sets it at the right.
                alignment: Qt.AlignLeft | Qt.AlignVCenter
            }

            Text {
                id: keys
                objectName: "keys"
                visible: parent.keysShown
                x: control.mirrored ? 0 : parent.width - width
                height: parent.height
                text: control.shortcut
                font.family: control.font.family
                font.pixelSize: WindowsTheme.fontSize
                color: control.enabled ? WindowsTheme.textMuted : WindowsTheme.grayText
                verticalAlignment: Text.AlignVCenter
            }

            Arrow {
                id: more
                objectName: "more"
                visible: parent.moreShown
                x: control.mirrored ? 0 : parent.width - width
                y: (parent.height - height) / 2
                direction: control.mirrored ? Qt.LeftArrow : Qt.RightArrow
                color: control.ink
            }
        }
    }

    // Nested in the menu's padding.
    background: Component {
        Rectangle {
            implicitWidth: 150
            implicitHeight: WindowsTheme.menuItemHeight
            color: control.enabled && (control.highlighted || control.hovered || control.visualFocus)
                   ? WindowsTheme.hoverFill : "transparent"
        }
    }
}
