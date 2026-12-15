// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' SearchField, with the same members, drawn as WinUI 3's
// auto-suggest box. Sources: Microsoft's public WinUI 3 auto-suggest box
// page (learn.microsoft.com/windows/apps/design/controls/auto-suggest-box)
// and Ljos.Controls' own SearchField.qml: a 32 px text box with the query
// glyph and, while there is text, a delete button; its suggestions on the
// flyout surface (8 px radius, 4 px of padding) as the combo box's list.
// DECISION: the query glyph sits at the start, where Ljos.Controls' search
// indicator is, not at WinUI's end, so mirroring and the clear button keep
// the same places in every look.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.SearchField {
    id: host

    // Shown while the field is empty.
    property string placeholderText: ""

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    readonly property real buttonSpace: host.FluentLook.scheme.spacing + host.FluentLook.scheme.iconSize + host.FluentLook.scheme.spacing
    padding: 0
    leftPadding: buttonSpace
    rightPadding: buttonSpace
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    delegate: T.ItemDelegate {
        id: row
        objectName: "row" + index
        width: ListView.view ? ListView.view.width : host.width
        topInset: 2
        bottomInset: 2
        implicitHeight: host.FluentLook.scheme.controlHeight + 4
        text: host.textRole ? model[host.textRole] : modelData
        highlighted: host.highlightedIndex === index
        hoverEnabled: host.hoverEnabled
        leftPadding: host.FluentLook.scheme.spacingLarge
        rightPadding: host.FluentLook.scheme.spacingLarge
        font: host.font

        contentItem: Component {
            Text {
                objectName: "rowLabel"
                text: row.text
                font: row.font
                color: host.FluentLook.scheme.textPrimary
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }

        background: Component {
            SubtleBackground {
                implicitHeight: host.FluentLook.scheme.controlHeight
                control: row
                theme: host.FluentLook.scheme.tokens
                highlighted: row.highlighted
            }
        }
    }

    searchIndicator.indicator: Component {
        Item {
            implicitWidth: host.buttonSpace
            implicitHeight: host.FluentLook.scheme.controlHeight
            x: host.mirrored ? host.width - width : 0
            y: (host.height - height) / 2

            Icon {
                objectName: "lens"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                name: "search"
                color: host.enabled ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textDisabled
            }
        }
    }

    clearIndicator.indicator: Component {
        Item {
            implicitWidth: host.buttonSpace
            implicitHeight: host.FluentLook.scheme.controlHeight
            x: host.mirrored ? 0 : host.width - width
            y: (host.height - height) / 2
            visible: host.text.length > 0

            Icon {
                objectName: "clear"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                name: "x"
                color: host.clearIndicator.pressed ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textSecondary
            }
        }
    }

    contentItem: Component {
        TextField {
            text: host.text
            placeholderText: host.placeholderText
            padding: 0
            background: null
            opacity: 1
            font: host.font
            horizontalAlignment: host.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            Accessible.searchEdit: true
            Accessible.name: host.Accessible.name
        }
    }

    background: Component {
        Item {
            implicitWidth: 200
            implicitHeight: host.FluentLook.scheme.controlHeight

            TextFieldBackground {
                anchors.fill: parent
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
            y: host.height + host.FluentLook.scheme.spacingSmall
            width: Math.max(host.width, 160)
            padding: host.FluentLook.scheme.spacingSmall
            implicitHeight: Math.min(320, contentItem.implicitHeight + topPadding + bottomPadding)
            // A press on the field is the field's to answer.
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
