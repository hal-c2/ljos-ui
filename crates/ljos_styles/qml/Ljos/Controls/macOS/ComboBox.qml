// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS pop-up button and
// combo box, the API of Ljos.Controls' ComboBox. CLEAN_ROOM.md: written
// from https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Pop-up buttons", "Pull-down buttons", "Combo
// boxes", "Menus", "Focus and selection").
//
// DECISION: not editable, it is a pop-up button: a plate with the text and
// the accent square of up and down chevrons at its end; without `outline`
// the plate is borderless (a toolbar picker) and the chevrons grey. Editable,
// it is a combo box: a field with the accent pull-down square joined at its
// end. The list is a menu: rows 22 high, the highlighted one on the accent
// with `accentText`, a check before the current row, it fades in and out.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl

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

    // The icon's room is at the start and the arrows' at the end, which
    // mirroring swaps.
    readonly property real startSpace: MacOSTheme.spacing + (iconName.length > 0 ? MacOSTheme.iconSize + MacOSTheme.spacingSmall : 0)
    readonly property real endSpace: MacOSTheme.spacing + 16 + MacOSTheme.spacingSmall
    padding: 0
    leftPadding: mirrored ? endSpace : startSpace
    rightPadding: mirrored ? startSpace : endSpace
    hoverEnabled: true
    font.pixelSize: MacOSTheme.fontSize

    delegate: T.ItemDelegate {
        id: row
        objectName: "row" + index
        width: ListView.view ? ListView.view.width : control.width
        implicitHeight: MacOSTheme.metrics.buttonHeight + 1
        text: control.textAt(index)
        readonly property bool chosen: control.markCurrent && index === control.currentIndex
        enabled: control.disabledRows.indexOf(index) < 0
        highlighted: control.highlightedIndex === index
        hoverEnabled: control.hoverEnabled
        padding: 0
        leftPadding: MacOSTheme.spacingSmall
        rightPadding: MacOSTheme.spacing
        font: control.font
        readonly property color ink: !enabled ? MacOSTheme.disabledControlText
                                     : highlighted ? MacOSTheme.accentText : MacOSTheme.label

        Accessible.checkable: control.markCurrent
        Accessible.checked: chosen

        contentItem: Component {
            Item {
                implicitWidth: label.implicitWidth + 18
                implicitHeight: label.implicitHeight

                // The check in its own 18-wide column at the start.
                Glyph {
                    objectName: "check"
                    x: control.mirrored ? parent.width - width : 0
                    y: (parent.height - height) / 2
                    visible: row.chosen
                    name: "check"
                    size: 12
                    color: row.ink
                }

                Text {
                    id: label
                    objectName: "rowLabel"
                    x: control.mirrored ? 0 : 18
                    width: parent.width - 18
                    height: parent.height
                    text: row.text
                    font: row.font
                    color: row.ink
                    elide: Text.ElideRight
                    verticalAlignment: Text.AlignVCenter
                    horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
                }
            }
        }

        background: Component {
            Rectangle {
                radius: MacOSTheme.metrics.buttonRadius - 2
                color: row.highlighted ? MacOSTheme.accent : "transparent"
            }
        }
    }

    indicator: Component {
        PopUpArrows {
            x: control.mirrored ? 3 : control.width - width - 3
            y: (control.height - height) / 2
            look: MacOSTheme
            pullDown: control.editable
            down: control.down
            // A pop-up button without `outline` is borderless: its chevrons
            // show without the square.
            filled: control.outline || control.editable
            radius: 4
            opacity: control.enabled ? 1 : 0.5
        }
    }

    // A field, as every style's combo box has, so an editable one is typed
    // in with the field's keys. One that is not editable shows its row in a
    // label instead, which can be cut short where it does not fit.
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
            // The keys move through the rows while the popup is open.
            readOnly: control.down
            inputMethodHints: control.inputMethodHints
            validator: control.validator
            selectByMouse: control.selectTextByMouse
            font: control.font
            horizontalAlignment: control.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            // The combo box speaks for its text.
            Accessible.ignored: !control.editable
            Accessible.name: control.Accessible.name

            Icon {
                objectName: "glyph"
                visible: control.iconName.length > 0
                x: control.mirrored ? parent.width + MacOSTheme.spacingSmall : -(MacOSTheme.iconSize + MacOSTheme.spacingSmall)
                y: (parent.height - height) / 2
                name: control.iconName
                color: control.enabled ? MacOSTheme.secondaryLabel : MacOSTheme.disabledControlText
            }

            Text {
                id: label
                objectName: "label"
                visible: !control.editable
                width: parent.width
                height: parent.height
                text: control.displayText
                font: control.font
                color: control.enabled ? MacOSTheme.controlText : MacOSTheme.disabledControlText
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: 120
            implicitHeight: control.editable ? MacOSTheme.metrics.fieldHeight : MacOSTheme.metrics.buttonHeight
            opacity: control.enabled ? 1 : 0.5
            // A field has the keyboard however it got it, so an editable one
            // shows the ring whenever it has it.
            readonly property bool ring: control.visualFocus || control.editable && control.activeFocus

            Bezel {
                anchors.fill: parent
                visible: !control.editable
                look: MacOSTheme
                radius: MacOSTheme.metrics.buttonRadius
                down: control.down || control.popup.visible
                borderless: !control.outline
                hovered: control.hovered
                focusShown: parent.ring
            }
            // Borderless: the plate shows under the pointer.
            Rectangle {
                anchors.fill: parent
                visible: !control.editable && !control.outline && control.hovered && !control.down
                radius: MacOSTheme.metrics.buttonRadius
                color: MacOSTheme.quaternaryLabel
            }
            FieldBezel {
                anchors.fill: parent
                visible: control.editable
                look: MacOSTheme
                radius: MacOSTheme.metrics.fieldRadius
                focusShown: parent.ring
            }
        }
    }

    popup: Component {
        T.Popup {
            // The combo box flips it above where the window has no room
            // below; its rows are not made yet as it says it is about to
            // show, so only where it was put can say which way it opened.
            readonly property bool upward: y < 0
            y: control.height + MacOSTheme.spacingSmall
            width: Math.max(control.width, 160)
            implicitHeight: Math.min(320, contentItem.implicitHeight + topPadding + bottomPadding)
            padding: Aqua.menuInset
            closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent

            enter: PopupEnter {}
            exit: PopupExit {}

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

            background: Component {
                MenuSurface {
                    look: MacOSTheme
                    menu: true
                }
            }
        }
    }
}
