// Ljós's dialect in Material 3 (docs/research/native-styles.md): a row of a
// menu. Sources: m3.material.io/components/menus/specs (height 48, 12
// padding, leading icon 24 on surface variant, label body large on surface,
// trailing text and the sub-menu arrow on surface variant, a check leading
// where it is selected), foundations/interaction/states/state-layers; the
// API is crates/ljos_controls/qml/Ljos/Controls/MenuItem.qml's.
//
// DECISION: no focus ring on a row: the menu clips its rows, so a ring
// outside the shape would be cut; the row's state layer at the focus level
// (0.10) shows the keys' row, as M3's menu does.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl

T.MenuItem {
    id: control

    property bool destructive: false
    property string iconName: ""
    // The keys that run it, as a person reads them ("Ctrl+N").
    property string shortcut: ""
    // Keeps the icon's column when this row has none, so its label lines
    // up with the rows that do; on wherever another row of the menu has one.
    property bool iconSpace: menu !== null && menu.hasIcons === true
    readonly property color ink: destructive ? MaterialTheme.error : MaterialTheme.onSurface
    readonly property color iconInk: destructive ? MaterialTheme.error : MaterialTheme.onSurfaceVariant
    // The leading check's column, only on a row that can be checked.
    readonly property real checkSpace: checkable ? MaterialTheme.iconSize + spacing : 0

    // A picture larger than the icons' column is made no larger.
    icon.width: MaterialTheme.iconSize
    icon.height: MaterialTheme.iconSize

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             MaterialTheme.menuItemHeight)

    padding: 0
    // The check's column is part of the start padding, so the content
    // lines up whether or not a row is checkable.
    leftPadding: MaterialTheme.spacing + 4 + (mirrored ? 0 : checkSpace)
    rightPadding: MaterialTheme.spacing + 4 + (mirrored ? checkSpace : 0)
    spacing: MaterialTheme.spacing + 4
    font.pixelSize: MaterialTheme.bodyLarge
    hoverEnabled: true
    opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity
    // The arrow is in the row; the template's would lie on it.
    arrow: null

    indicator: Component {
        Icon {
            x: control.mirrored ? control.width - width - MaterialTheme.spacing - 4
                                : MaterialTheme.spacing + 4
            y: (control.height - height) / 2
            visible: control.checked
            name: "check"
            color: control.iconInk
        }
    }

    contentItem: Component {
        Item {
            // A row with only one of the two shows it whatever the
            // display, as IconLabel does.
            readonly property bool hasIcon: control.iconName.length > 0 || picture.implicitWidth > 0
            // Text that draws something once its mnemonic markers are gone.
            readonly property bool hasLabel: control.text.indexOf("&&") >= 0
                                             || control.text.split("&").join("").length > 0
            readonly property bool showsIcon: hasIcon && (control.display !== T.AbstractButton.TextOnly || !hasLabel)
            readonly property bool showsText: hasLabel && (control.display !== T.AbstractButton.IconOnly || !hasIcon)
            readonly property bool glyphShown: control.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: control.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            readonly property bool keysShown: control.shortcut.length > 0 && control.subMenu === null
            readonly property bool moreShown: control.subMenu !== null
            readonly property Item mark: glyphShown ? glyph : pictureShown ? picture : null
            readonly property real iconSize: MaterialTheme.iconSize
            readonly property real gutter: mark || control.iconSpace ? iconSize + control.spacing : 0
            readonly property real end: (keysShown ? keys.implicitWidth + control.spacing : 0)
                                        + (moreShown ? more.width + control.spacing : 0)
            implicitWidth: gutter + (showsText ? label.implicitWidth : 0) + end
            implicitHeight: Math.max(showsText ? label.implicitHeight : 0, MaterialTheme.iconSize)

            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: control.mirrored ? parent.width - width : 0
                y: (parent.height - height) / 2
                name: control.iconName
                color: control.iconInk
            }

            IconLabel {
                id: picture
                objectName: "picture"
                visible: parent.pictureShown
                x: control.mirrored ? parent.width - parent.iconSize + (parent.iconSize - width) / 2
                                    : (parent.iconSize - width) / 2
                y: (parent.height - height) / 2
                color: control.iconInk
            }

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
                font.pixelSize: MaterialTheme.labelLarge
                font.weight: MaterialTheme.weightMedium
                color: MaterialTheme.onSurfaceVariant
                verticalAlignment: Text.AlignVCenter
            }

            Icon {
                id: more
                objectName: "more"
                visible: parent.moreShown
                x: control.mirrored ? 0 : parent.width - width
                y: (parent.height - height) / 2
                name: control.mirrored ? "chevron-left" : "chevron-right"
                color: MaterialTheme.onSurfaceVariant
            }
        }
    }

    // Nested in the menu, edge to edge: no shape of its own.
    background: Component {
        Item {
            implicitWidth: 112
            implicitHeight: MaterialTheme.menuItemHeight

            StateLayer {
                anchors.fill: parent
                ink: MaterialTheme.onSurface
                hovered: control.hovered
                focused: control.highlighted || control.visualFocus
                pressed: control.pressed
            }
            Ripple {
                anchors.fill: parent
                ink: MaterialTheme.onSurface
                pressed: control.pressed
                pressX: control.pressX
                pressY: control.pressY
            }
        }
    }
}
