// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' select, with the same members, drawn as WinUI 3's combo
// box. Sources: Microsoft's public WinUI 3 combo box page
// (learn.microsoft.com/windows/apps/design/controls/combo-box), colour and
// elevation documentation and Ljos.Controls' own ComboBox.qml: a 32 px
// plate with a small chevron at its end, its list on the flyout surface
// (8 px radius, depth 16, 4 px of padding) with the chosen row marked by
// the accent's pill, opening upward where the window has no room below. An
// `editable` one is a text box, with a text field's edit menu.
// DECISION: `outline` keeps its meaning: without it the plate is the subtle
// one, flat until the pointer is over it, as a picker in a toolbar is; with
// it, or when `editable`, the standard plate (a text box's, when editable).
// DECISION: the chosen row keeps its check, beside the pill, so what marks
// it does not rest on the pill's 3 px alone.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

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

    // The icon's room is at the start and the chevron's at the end, which
    // mirroring swaps.
    readonly property real startSpace: host.FluentLook.scheme.spacingLarge
                                       + (iconName.length > 0 ? host.FluentLook.scheme.iconSize + host.FluentLook.scheme.spacing : 0)
    readonly property real endSpace: host.FluentLook.scheme.spacingLarge + 12 + host.FluentLook.scheme.spacing
    padding: 0
    leftPadding: mirrored ? endSpace : startSpace
    rightPadding: mirrored ? startSpace : endSpace
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    delegate: T.ItemDelegate {
        id: row
        objectName: "row" + index
        width: ListView.view ? ListView.view.width : host.width
        // The plate is inset 4 px at its sides and 2 above and below.
        leftInset: 0
        rightInset: 0
        topInset: 2
        bottomInset: 2
        implicitHeight: host.FluentLook.scheme.controlHeight + 4
        text: host.textAt(index)
        readonly property bool chosen: host.markCurrent && index === host.currentIndex
        enabled: host.disabledRows.indexOf(index) < 0
        highlighted: host.highlightedIndex === index
        hoverEnabled: host.hoverEnabled
        leftPadding: host.FluentLook.scheme.spacingLarge
        rightPadding: host.FluentLook.scheme.spacingLarge
        font: host.font

        Accessible.checkable: host.markCurrent
        Accessible.checked: chosen

        contentItem: Component {
            Item {
                implicitWidth: label.implicitWidth + host.FluentLook.scheme.spacing + host.FluentLook.scheme.iconSize
                implicitHeight: label.implicitHeight

                Text {
                    id: label
                    objectName: "rowLabel"
                    x: host.mirrored ? host.FluentLook.scheme.spacing + host.FluentLook.scheme.iconSize : 0
                    width: parent.width - host.FluentLook.scheme.spacing - host.FluentLook.scheme.iconSize
                    height: parent.height
                    text: row.text
                    font: row.font
                    color: row.enabled ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textDisabled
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
                    color: row.enabled ? host.FluentLook.scheme.accentTextPrimary : host.FluentLook.scheme.textDisabled
                }
            }
        }

        background: Component {
            SubtleBackground {
                implicitHeight: host.FluentLook.scheme.controlHeight
                control: row
                theme: host.FluentLook.scheme.tokens
                highlighted: row.highlighted
                selected: row.chosen
            }
        }
    }

    indicator: Component {
        Chevron {
            x: host.mirrored ? host.FluentLook.scheme.spacingLarge : host.width - width - host.FluentLook.scheme.spacingLarge
            y: (host.height - height) / 2
            direction: Qt.DownArrow
            size: 12
            color: host.enabled ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textDisabled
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
            // The combo box is dimmed when it is disabled; the field is
            // disabled whenever the combo box is not editable.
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
                x: host.mirrored ? parent.width + host.FluentLook.scheme.spacing : -(host.FluentLook.scheme.iconSize + host.FluentLook.scheme.spacing)
                y: (parent.height - height) / 2
                name: host.iconName
                color: host.enabled ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textDisabled
            }

            Text {
                id: label
                objectName: "label"
                visible: !host.editable
                width: parent.width
                height: parent.height
                text: host.displayText
                font: host.font
                color: host.enabled ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textDisabled
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: 120
            implicitHeight: host.FluentLook.scheme.controlHeight

            // A field has the keyboard however it got it, so an editable one
            // shows it whenever it has it, as a text field does.
            ControlBackground {
                anchors.fill: parent
                visible: !host.editable
                control: host
                theme: host.FluentLook.scheme.tokens
                subtle: !host.outline
            }
            TextFieldBackground {
                anchors.fill: parent
                visible: host.editable
                control: host
                theme: host.FluentLook.scheme.tokens
            }

            FocusFrame {
                objectName: "focusRing"
                control: host
                theme: host.FluentLook.scheme.tokens
            }
        }
    }

    popup: Component {
        Popup {
            // The combo box flips it above where the window has no room
            // below; its rows are not made yet as it says it is about to
            // show, so only where it was put can say which way it opened.
            readonly property bool upward: y < 0
            y: host.height + host.FluentLook.scheme.spacingSmall
            width: Math.max(host.width, 160)
            padding: host.FluentLook.scheme.spacingSmall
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
