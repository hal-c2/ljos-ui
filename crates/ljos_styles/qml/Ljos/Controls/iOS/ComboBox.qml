// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' ComboBox drawn after Apple's Human Interface Guidelines, "Pop-up buttons" and "Menus": the current choice in the tint with an up-down chevron, a tinted plate with `outline`; its list is a menu's Platter with a checkmark beside the current row.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls as L

T.ComboBox {
    id: control

    property bool outline: false
    // Rows that cannot be chosen; the keys still reach them, so a handler
    // of `activated` should refuse them too.
    property var disabledRows: []
    property bool markCurrent: true
    property string iconName: ""

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             Math.max(implicitContentHeight, implicitIndicatorHeight)
                             + topPadding + bottomPadding)

    readonly property real startSpace: IOSTheme.spacing + (iconName.length > 0 ? IOSTheme.iconSize + IOSTheme.spacing : 0)
    readonly property real endSpace: IOSTheme.spacing + 12 + IOSTheme.spacingSmall
    padding: 0
    leftPadding: mirrored ? endSpace : startSpace
    rightPadding: mirrored ? startSpace : endSpace
    hoverEnabled: true
    font.pixelSize: IOSTheme.fontSize
    opacity: enabled ? 1 : IOSTheme.disabledOpacity

    delegate: T.ItemDelegate {
        id: row
        objectName: "row" + index
        width: ListView.view ? ListView.view.width : control.width
        implicitHeight: IOSTheme.rowHeight
        text: control.textAt(index)
        readonly property bool chosen: control.markCurrent && index === control.currentIndex
        enabled: control.disabledRows.indexOf(index) < 0
        highlighted: control.highlightedIndex === index
        hoverEnabled: control.hoverEnabled
        leftPadding: IOSTheme.rowInset
        rightPadding: IOSTheme.rowInset
        font: control.font
        opacity: enabled ? 1 : IOSTheme.disabledOpacity

        Accessible.checkable: control.markCurrent
        Accessible.checked: chosen

        contentItem: Component {
            Item {
                implicitWidth: label.implicitWidth + IOSTheme.spacing + IOSTheme.iconSizeSmall
                implicitHeight: label.implicitHeight

                // The checkmark leads, as a menu's does.
                Checkmark {
                    objectName: "check"
                    x: control.mirrored ? parent.width - width : 0
                    y: (parent.height - height) / 2
                    width: IOSTheme.iconSizeSmall
                    height: IOSTheme.iconSizeSmall
                    visible: row.chosen
                    color: IOSTheme.tint
                }

                Text {
                    id: label
                    objectName: "rowLabel"
                    x: control.mirrored ? 0 : IOSTheme.iconSizeSmall + IOSTheme.spacing
                    width: parent.width - IOSTheme.spacing - IOSTheme.iconSizeSmall
                    height: parent.height
                    text: row.text
                    font: row.font
                    color: IOSTheme.label
                    elide: Text.ElideRight
                    verticalAlignment: Text.AlignVCenter
                    horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
                }
            }
        }

        background: Component {
            Item {
                Rectangle {
                    width: parent.width
                    height: parent.height
                    color: row.highlighted || row.down || row.hovered ? IOSTheme.systemFill : "transparent"
                }
                FocusRing {
                    gap: 0
                    shown: row.highlighted
                    tint: IOSTheme.tint
                }
            }
        }
    }

    indicator: Component {
        Chevron {
            x: control.mirrored ? IOSTheme.spacing : control.width - width - IOSTheme.spacing
            y: (control.height - height) / 2
            direction: "updown"
            color: IOSTheme.tint
        }
    }

    contentItem: Component {
        TextField {
            id: field
            implicitWidth: label.implicitWidth
            implicitHeight: label.implicitHeight
            padding: 0
            background: null
            opacity: 1

            text: control.editable ? control.editText : ""
            enabled: control.editable
            autoScroll: control.editable
            readOnly: control.down
            inputMethodHints: control.inputMethodHints
            validator: control.validator
            selectByMouse: control.selectTextByMouse
            font: control.font
            horizontalAlignment: control.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            Accessible.ignored: !control.editable
            Accessible.name: control.Accessible.name

            L.Icon {
                objectName: "glyph"
                visible: control.iconName.length > 0
                x: control.mirrored ? parent.width + IOSTheme.spacing : -(IOSTheme.iconSize + IOSTheme.spacing)
                y: (parent.height - height) / 2
                name: control.iconName
                size: IOSTheme.iconSize
                color: IOSTheme.tint
            }

            Text {
                id: label
                objectName: "label"
                visible: !control.editable
                width: parent.width
                height: parent.height
                text: control.displayText
                font: control.font
                color: IOSTheme.tint
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: 120
            implicitHeight: IOSTheme.controlHeight

            readonly property bool ring: control.visualFocus || control.editable && control.activeFocus
            readonly property bool framed: control.outline || control.editable

            Rectangle {
                width: parent.width
                height: parent.height
                radius: IOSTheme.radius
                color: control.down || control.popup.visible ? IOSTheme.pressed(IOSTheme.tintedFill)
                     : framed ? IOSTheme.tintedFill : "transparent"
            }
            FocusRing {
                cornerRadius: IOSTheme.radius
                tint: IOSTheme.tint
                shown: parent.ring
            }
        }
    }

    popup: Component {
        Popup {
            // The combo box flips it above where the window has no room
            // below; only where it was put can say which way it opened.
            readonly property bool upward: y < 0
            y: control.height + IOSTheme.spacingSmall
            width: Math.max(control.width, IOSTheme.menuWidth)
            implicitHeight: Math.min(320, contentItem.implicitHeight + topPadding + bottomPadding)
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent

            contentItem: Component {
                ListView {
                    clip: true
                    implicitHeight: contentHeight
                    model: control.delegateModel
                    currentIndex: control.highlightedIndex
                    highlightMoveDuration: 0
                    boundsBehavior: Flickable.StopAtBounds
                }
            }
        }
    }
}
