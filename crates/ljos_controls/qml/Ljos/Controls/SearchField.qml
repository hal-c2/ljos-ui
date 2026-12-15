// Ljós's own style (docs/DIALECT.md §4.16): a field with a lens at the
// start and, while there is text, a clear button at the end. Its
// suggestions are on the overlay surface, under the field.
import QtQuick
import QtQuick.Templates as T

T.SearchField {
    id: control

    // Shown while the field is empty.
    property string placeholderText: ""

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The lens has the start and the clear button the end, which mirroring
    // swaps.
    readonly property real buttonSpace: Theme.spacingSmall + Theme.iconSize + Theme.spacingSmall
    padding: 0
    leftPadding: buttonSpace
    rightPadding: buttonSpace
    hoverEnabled: true
    opacity: enabled ? 1 : 0.64

    delegate: T.ItemDelegate {
        id: row
        objectName: "row" + index
        width: ListView.view ? ListView.view.width : control.width
        implicitHeight: Theme.controlHeight
        text: control.textRole ? model[control.textRole] : modelData
        highlighted: control.highlightedIndex === index
        hoverEnabled: control.hoverEnabled
        leftPadding: Theme.spacing
        rightPadding: Theme.spacing
        font: control.font

        contentItem: Component {
            Text {
                text: row.text
                font: row.font
                color: Theme.text
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }

        background: Component {
            Rectangle {
                radius: Math.max(0, Theme.radiusLarge - Theme.spacingSmall)
                color: row.highlighted || row.hovered ? Theme.accentSurface : "transparent"
                // The row Return would pick.
                border.width: row.highlighted ? 2 : 0
                border.color: Theme.focus
            }
        }
    }

    searchIndicator.indicator: Component {
        Item {
            implicitWidth: Theme.iconSize + 2 * Theme.spacingSmall
            implicitHeight: Theme.iconSize + 2 * Theme.spacingSmall
            x: control.mirrored ? control.width - width : 0
            y: (control.height - height) / 2

            Icon {
                objectName: "lens"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                name: "search"
                color: control.searchIndicator.pressed ? Theme.focus : Theme.iconMuted
            }
        }
    }

    clearIndicator.indicator: Component {
        Item {
            implicitWidth: Theme.iconSize + 2 * Theme.spacingSmall
            implicitHeight: Theme.iconSize + 2 * Theme.spacingSmall
            x: control.mirrored ? 0 : control.width - width
            y: (control.height - height) / 2
            visible: control.text.length > 0

            Rectangle {
                anchors.fill: parent
                anchors.margins: Theme.spacingSmall / 2
                radius: width / 2
                color: control.clearIndicator.pressed || control.clearIndicator.hovered
                       ? Theme.accentSurface : "transparent"
            }

            Icon {
                objectName: "clear"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                name: "x"
                size: Theme.iconSizeSmall
                color: Theme.iconMuted
            }
        }
    }

    contentItem: Component {
        TextField {
            text: control.text
            placeholderText: control.placeholderText
            padding: 0
            background: null
            // The search field is dimmed when it is disabled.
            opacity: 1
            font: control.font
            horizontalAlignment: control.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            Accessible.searchEdit: true
            Accessible.name: control.Accessible.name
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 200
            implicitHeight: Theme.controlHeight
            radius: Theme.radius
            color: Theme.surface
            border.width: control.activeFocus ? 2 : 1
            border.color: control.activeFocus ? Theme.focus : Theme.input
        }
    }

    popup: Component {
        Popup {
            y: control.height + Theme.spacingSmall
            width: control.width
            implicitHeight: Math.min(320, contentItem.implicitHeight + topPadding + bottomPadding)
            // A press on the field is the field's to answer.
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
