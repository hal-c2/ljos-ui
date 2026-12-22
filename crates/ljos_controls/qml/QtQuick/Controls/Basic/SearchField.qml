// The Basic style of Ljós, written from the Qt Quick Controls documentation
// and from the sizes and colours a running Qt reports (CLEAN_ROOM.md).
import QtQuick
import QtQuick.Templates as T

T.SearchField {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             Math.max(implicitContentHeight,
                                      searchIndicator.implicitIndicatorHeight,
                                      clearIndicator.implicitIndicatorHeight)
                             + topPadding + bottomPadding)

    // The text keeps clear of the buttons: the search button is always
    // there, the clear button only while there is text to clear.
    leftPadding: padding + (control.mirrored ? clearWidth : searchWidth)
    rightPadding: padding + (control.mirrored ? searchWidth : clearWidth)

    readonly property real searchWidth: searchIndicator.indicator?.visible
                                        ? searchIndicator.indicator.width : 0
    readonly property real clearWidth: clearIndicator.indicator?.visible
                                       ? clearIndicator.indicator.width : 0

    // A row of the popup: its text is the row's role named by `textRole`,
    // or the row itself in a list of strings.
    delegate: ItemDelegate {
        width: control.width
        text: control.textRole ? model[control.textRole] : modelData
        highlighted: control.highlightedIndex === index
        hoverEnabled: control.hoverEnabled
    }

    // A lens: a ring and a handle, a drawing of our own.
    searchIndicator.indicator: Component {
        Item {
            implicitWidth: 28
            implicitHeight: 28
            x: control.mirrored ? control.width - width - 3 : 3
            y: (control.height - height) / 2
            opacity: control.enabled ? 1 : 0.3

            Rectangle {
                x: 7
                y: 7
                width: 11
                height: 11
                radius: 6
                color: "transparent"
                border.width: 2
                border.color: control.searchIndicator.pressed ? control.palette.highlight
                                                              : control.palette.dark
            }

            Rectangle {
                x: 15
                y: 18
                width: 7
                height: 2
                rotation: 45
                color: control.searchIndicator.pressed ? control.palette.highlight
                                                       : control.palette.dark
            }
        }
    }

    // Two crossed strokes, shown while there is text to clear.
    clearIndicator.indicator: Component {
        Item {
            implicitWidth: 28
            implicitHeight: 28
            x: control.mirrored ? 3 : control.width - width - 3
            y: (control.height - height) / 2
            visible: control.text.length > 0
            opacity: control.enabled ? 1 : 0.3

            Rectangle {
                x: 7
                y: 13
                width: 14
                height: 2
                rotation: 45
                color: control.clearIndicator.pressed ? control.palette.highlight
                                                      : control.palette.dark
            }

            Rectangle {
                x: 7
                y: 13
                width: 14
                height: 2
                rotation: -45
                color: control.clearIndicator.pressed ? control.palette.highlight
                                                      : control.palette.dark
            }
        }
    }

    // The field the search is typed in. It says it is a search field to
    // assistive technology.
    contentItem: Component {
        TextField {
            // The field scrolls its text: what is typed never widens it.
            implicitWidth: 0
            text: control.text
            leftPadding: 6
            rightPadding: 6
            topPadding: 6 - control.padding
            bottomPadding: 6 - control.padding

            font: control.font
            color: control.palette.text
            selectionColor: control.palette.highlight
            selectedTextColor: control.palette.highlightedText
            verticalAlignment: Text.AlignVCenter

            Accessible.searchEdit: true
            Accessible.name: control.Accessible.name

            background: null
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 200
            implicitHeight: 40
            color: control.palette.base
            // Where the keyboard is.
            border.color: control.activeFocus ? control.palette.highlight : control.palette.mid
            border.width: control.activeFocus ? 2 : 1
        }
    }

    // The suggestions, under the field and as wide as it is, and no
    // taller than the window has room for between the margins.
    popup: Component {
        T.Popup {
            y: control.height
            width: control.width
            implicitHeight: contentItem.implicitHeight
            topMargin: 6
            bottomMargin: 6
            // Not on any press outside it: a press on the field is the
            // field's to answer.
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent

            contentItem: Component {
                ListView {
                    clip: true
                    implicitHeight: contentHeight
                    model: control.delegateModel
                    currentIndex: control.highlightedIndex
                    highlightMoveDuration: 0

                    ScrollIndicator.vertical: ScrollIndicator {}
                }
            }

            background: Component {
                Rectangle {
                    color: control.palette.window
                    border.color: control.palette.mid
                }
            }
        }
    }
}
