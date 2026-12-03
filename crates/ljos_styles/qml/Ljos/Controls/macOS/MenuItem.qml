// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a row of a menu, 22 points
// high, highlighted with an accent plate rounded 4 (the menu's padding
// insets it from the menu's edge) and its text then in the colour for the
// accent; a check at the leading side in its own 18-point column, an
// optional icon (`iconName`, one of the style's own, wins over
// `icon.source` and its action's), the shortcut that runs it secondary at
// the trailing end, and a chevron where it opens a submenu. The same API
// as Ljos.Controls' MenuItem (crates/ljos_controls/qml/Ljos/Controls/
// MenuItem.qml). CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Menus", "Color") and
// QtQuick/Controls/macOS/impl/README.md.
//
// DECISION: the check's column is kept by every row of a menu in which any
// row is checkable, as the icons' column is kept by `iconSpace`.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.MenuItem {
    id: control

    property bool destructive: false
    property string iconName: ""
    // The keys that run it, as a person reads them ("Ctrl+N").
    property string shortcut: ""
    // Keeps the icon's column when this row has none, so its label lines
    // up with the rows that do; on wherever another row of the menu has one.
    property bool iconSpace: menu !== null && menu.hasIcons === true
    readonly property color ink: destructive ? MacOSTheme.destructive : MacOSTheme.label

    // A picture larger than the icons' column is made no larger.
    icon.width: MacOSTheme.iconSize
    icon.height: MacOSTheme.iconSize
    font.pixelSize: MacOSTheme.fontSize

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             Aqua.menuItemHeight)

    padding: 0
    leftPadding: 6
    rightPadding: 8
    spacing: MacOSTheme.spacingSmall + 2
    hoverEnabled: true
    // The chevron is in the row; the template's arrow would lie on it.
    arrow: null

    // The check sits in the leading column the content leaves free.
    indicator: Component {
        Glyph {
            // Whether the row is drawn on the accent: the pointer or the keys.
            readonly property bool lit: control.enabled && (control.highlighted || control.hovered
                                                            || control.visualFocus)
            x: control.mirrored ? control.width - width - control.rightPadding + 2
                                : control.leftPadding + (18 - width) / 2
            y: (control.height - height) / 2
            visible: control.checked
            name: "check"
            size: 12
            color: !control.enabled ? MacOSTheme.disabledControlText
                 : lit ? MacOSTheme.accentText : MacOSTheme.label
        }
    }

    contentItem: Component {
        Item {
            id: row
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
            readonly property bool glyphShown: control.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: control.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            readonly property bool keysShown: control.shortcut.length > 0 && control.subMenu === null
            readonly property bool moreShown: control.subMenu !== null
            // Whether any row of the menu is checkable, so the labels line up.
            readonly property bool checks: {
                if (control.checkable)
                    return true
                const menu = control.menu
                if (!menu)
                    return false
                for (let i = 0; i < menu.count; i++) {
                    const item = menu.itemAt(i)
                    if (item && item.checkable === true)
                        return true
                }
                return false
            }
            readonly property real checkColumn: checks ? 18 : 0
            // The style's own icon, else the row's or its action's.
            readonly property Item mark: glyphShown ? glyph : pictureShown ? picture : null
            readonly property real gutter: checkColumn + (mark || control.iconSpace
                                                          ? iconSize + control.spacing : 0)
            readonly property real end: (keysShown ? keys.implicitWidth + control.spacing : 0)
                                        + (moreShown ? more.width + control.spacing : 0)
            readonly property real iconSize: MacOSTheme.iconSize
            readonly property bool lit: control.enabled && (control.highlighted || control.hovered
                                                            || control.visualFocus)
            // The ink of what is drawn on the row.
            readonly property color text: !control.enabled ? MacOSTheme.disabledControlText
                                        : lit ? MacOSTheme.accentText : control.ink
            readonly property color quiet: !control.enabled ? MacOSTheme.disabledControlText
                                         : lit ? Aqua.alpha(MacOSTheme.accentText, 0.8)
                                         : control.destructive ? MacOSTheme.destructive
                                         : MacOSTheme.secondaryLabel
            implicitWidth: gutter + (showsText ? label.implicitWidth : 0) + end
            // A hidden label is still measured: its text's height is not
            // the row's.
            implicitHeight: Math.max(showsText ? label.implicitHeight : 0, MacOSTheme.iconSize)

            // Mirroring moves anchors only: the check's and icons' columns
            // are at the start of the row, and the shortcut and the
            // chevron at its end, on either side.
            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: control.mirrored ? parent.width - parent.checkColumn - width
                                    : parent.checkColumn
                y: (parent.height - height) / 2
                name: control.iconName
                color: parent.quiet
            }

            // Text-less, it is the icon alone, centred in the icons' column.
            IconLabel {
                id: picture
                objectName: "picture"
                visible: parent.pictureShown
                x: control.mirrored ? parent.width - parent.checkColumn - parent.iconSize
                                      + (parent.iconSize - width) / 2
                                    : parent.checkColumn + (parent.iconSize - width) / 2
                y: (parent.height - height) / 2
                color: parent.quiet
            }

            // The text as its mnemonic says, a submenu's title too; the
            // keys read `control.text` as written. Its own icon is none:
            // the one in the icons' column is drawn beside it.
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
                color: parent.text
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
                font.pixelSize: MacOSTheme.fontSize
                color: parent.quiet
                verticalAlignment: Text.AlignVCenter
            }

            Glyph {
                id: more
                objectName: "more"
                visible: parent.moreShown
                x: control.mirrored ? 0 : parent.width - width
                y: (parent.height - height) / 2
                name: control.mirrored ? "chevron-left" : "chevron-right"
                size: 12
                color: parent.quiet
            }
        }
    }

    // Nested in the menu's corner, the menu's padding in.
    background: Component {
        Rectangle {
            implicitWidth: 170
            implicitHeight: Aqua.menuItemHeight
            radius: Aqua.menuItemRadius
            color: control.enabled && (control.highlighted || control.hovered || control.visualFocus)
                   ? MacOSTheme.accent : "transparent"
        }
    }
}
