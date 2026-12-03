// Ljos.Controls.Windows (docs/research/native-styles.md): ComboBox with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a command-button face with a down arrow in a 17px drop area, or, where it is `editable`, an edit box with a 17px drop button; the list is a menu frame with 22px rows, the highlighted one filled with the highlight colour. `outline` is kept for the API: this style always frames it, as every Windows combo box is. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-drop-down-lists.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.ComboBox {
    id: host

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

    // The icon's room is at the start and the drop area's at the end,
    // which mirroring swaps. The text starts 4px in, as an edit box's does
    // (ctrl-text-boxes).
    readonly property real startSpace: WindowsTheme.spacingSmall - 1
                                       + (iconName.length > 0 ? WindowsTheme.iconSize + WindowsTheme.spacingSmall : 0)
    readonly property real endSpace: WindowsTheme.dropButtonWidth + WindowsTheme.spacingTiny
    padding: 0
    leftPadding: mirrored ? endSpace : startSpace
    rightPadding: mirrored ? startSpace : endSpace
    hoverEnabled: true

    // A row of the list: 22px, the one under the pointer or the keys on the
    // highlight (ctrl-drop-down-lists, cmd-menus).
    delegate: T.ItemDelegate {
        id: row
        objectName: "row" + index
        width: ListView.view ? ListView.view.width : host.width
        implicitHeight: WindowsTheme.menuItemHeight
        text: host.textAt(index)
        readonly property bool chosen: host.markCurrent && index === host.currentIndex
        readonly property bool lit: highlighted || hovered
        enabled: host.disabledRows.indexOf(index) < 0
        highlighted: host.highlightedIndex === index
        hoverEnabled: host.hoverEnabled
        leftPadding: WindowsTheme.spacingSmall - 1
        rightPadding: WindowsTheme.spacingSmall - 1
        font: host.font

        Accessible.checkable: host.markCurrent
        Accessible.checked: chosen

        contentItem: Component {
            Item {
                implicitWidth: label.implicitWidth + WindowsTheme.spacing + WindowsTheme.iconSizeSmall
                implicitHeight: label.implicitHeight

                Text {
                    id: label
                    objectName: "rowLabel"
                    x: host.mirrored ? WindowsTheme.spacing + WindowsTheme.iconSizeSmall : 0
                    width: parent.width - WindowsTheme.spacing - WindowsTheme.iconSizeSmall
                    height: parent.height
                    text: row.text
                    font: row.font
                    color: !row.enabled ? WindowsTheme.grayText
                           : row.lit ? WindowsTheme.highlightedText : WindowsTheme.fieldText
                    elide: Text.ElideRight
                    verticalAlignment: Text.AlignVCenter
                    horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
                }

                Icon {
                    objectName: "check"
                    x: host.mirrored ? 0 : parent.width - width
                    y: (parent.height - height) / 2
                    visible: row.chosen
                    name: "check"
                    size: WindowsTheme.iconSizeSmall
                    color: !row.enabled ? WindowsTheme.grayText
                           : row.lit ? WindowsTheme.highlightedText : WindowsTheme.fieldText
                }
            }
        }

        background: Component {
            Rectangle {
                color: row.enabled && row.lit ? WindowsTheme.highlight : "transparent"
            }
        }
    }

    indicator: Component {
        Item {
            x: host.mirrored ? 0 : host.width - width
            y: 0
            implicitWidth: WindowsTheme.dropButtonWidth
            implicitHeight: WindowsTheme.controlHeight
            width: WindowsTheme.dropButtonWidth
            height: host.height

            // An editable box has a button of its own, inside its edge.
            ArrowButton {
                visible: host.editable
                x: host.mirrored ? 1 : 0
                y: 1
                width: parent.width - 1
                height: parent.height - 2
                direction: Qt.DownArrow
                raised: false
                hovered: host.hovered
                pressed: host.down || host.popup.visible
                live: host.enabled
            }

            Arrow {
                visible: !host.editable
                x: Math.round((parent.width - width) / 2)
                y: Math.round((parent.height - height) / 2)
                direction: Qt.DownArrow
                color: host.enabled ? WindowsTheme.glyph : WindowsTheme.grayText
            }
        }
    }

    // A field, as every style's combo box has, so an editable one is typed
    // in with the field's keys, validator and edit menu (the style's own
    // TextField gives the style's own menu). One that is not editable shows
    // its row in a label instead, which can be cut short where it does not
    // fit, as a field's text cannot.
    contentItem: Component {
        TextField {
            id: field
            implicitWidth: label.implicitWidth
            implicitHeight: label.implicitHeight
            padding: 0
            background: null
            opacity: 1

            text: host.editable ? host.editText : ""
            enabled: host.editable
            autoScroll: host.editable
            // The keys move through the rows while the popup is open.
            readOnly: host.down
            inputMethodHints: host.inputMethodHints
            validator: host.validator
            selectByMouse: host.selectTextByMouse
            font: host.font
            horizontalAlignment: host.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            // The combo box speaks for its text.
            Accessible.ignored: !host.editable
            Accessible.name: host.Accessible.name

            Icon {
                objectName: "glyph"
                visible: host.iconName.length > 0
                x: host.mirrored ? parent.width + WindowsTheme.spacingSmall : -(WindowsTheme.iconSize + WindowsTheme.spacingSmall)
                y: (parent.height - height) / 2
                name: host.iconName
                size: WindowsTheme.iconSize
                color: WindowsTheme.textMuted
            }

            Text {
                id: label
                objectName: "label"
                visible: !host.editable
                width: parent.width
                height: parent.height
                text: host.displayText
                font: host.font
                color: host.enabled ? WindowsTheme.buttonText : WindowsTheme.grayText
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: 120
            implicitHeight: WindowsTheme.controlHeight

            // Pressed while its list is open, as a command button is while
            // its menu is.
            ButtonFace {
                anchors.fill: parent
                visible: !host.editable
                control: host
                pressed: host.down || host.popup.visible
            }

            FieldFrame {
                anchors.fill: parent
                visible: host.editable
                control: host
            }
        }
    }

    popup: Component {
        Popup {
            // The combo box flips it above where the window has no room
            // below; its rows are not made yet as it says it is about to
            // show, so only where it was put can say which way it opened.
            readonly property bool upward: y < 0
            // Joined to the box's edge, as the Windows list is.
            y: host.height - 1
            width: host.width
            padding: 1
            implicitHeight: Math.min(320, contentItem.implicitHeight + topPadding + bottomPadding)
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent

            contentItem: Component {
                ListView {
                    clip: true
                    implicitHeight: contentHeight
                    model: host.delegateModel
                    currentIndex: host.highlightedIndex
                    highlightMoveDuration: 0
                    boundsBehavior: Flickable.StopAtBounds
                }
            }
        }
    }
}
