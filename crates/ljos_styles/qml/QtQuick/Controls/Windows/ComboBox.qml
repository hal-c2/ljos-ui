// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the ComboBox page on doc.qt.io and Microsoft's drop-down list guidelines
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-drop-down-lists).
// One that cannot be typed in is a button face with a down arrow in a
// 17-pixel strip at its right; an editable one is a text box with a flat
// arrow button that takes a face under the pointer. The list is a menu
// frame of 22-pixel rows.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.ComboBox {
    // Not `control`: inside a part's component that names the part's
    // own property, which the Windows parts have.
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             Math.max(implicitContentHeight, implicitIndicatorHeight)
                             + topPadding + bottomPadding)

    // Segoe UI 9 pt at 96 dpi, from Microsoft's font guidelines; the family
    // is the platform's.
    font.pixelSize: WindowsStyle.fontSize

    // The 1-pixel edge is inside the padding; the text keeps clear of the
    // arrow's strip, whichever side it is on.
    padding: 1
    leftPadding: padding + (host.mirrored ? WindowsStyle.dropButtonWidth : 0)
    rightPadding: padding + (host.mirrored ? 0 : WindowsStyle.dropButtonWidth)

    // DECISION: the rows are this style's ItemDelegate (hover fill,
    // highlight plate) instead of one drawn here, so a list row looks
    // the same in a combo box and in a list. Windows does not set the
    // current row in a heavier face, so the weight is left alone.
    delegate: ItemDelegate {
        width: host.width - 2
        text: host.textAt(index)
        highlighted: host.highlightedIndex === index
        hoverEnabled: host.hoverEnabled
    }

    // The drop area, 17 pixels, inside the edge.
    indicator: Component {
        Item {
            implicitWidth: WindowsStyle.dropButtonWidth
            implicitHeight: WindowsStyle.controlHeight - 2
            x: host.mirrored ? 1 : host.width - width - 1
            y: 1
            width: WindowsStyle.dropButtonWidth
            height: host.height - 2

            // A text box's arrow button: flat until the pointer is on it.
            ArrowButton {
                anchors.fill: parent
                visible: host.editable
                control: host
                direction: Qt.DownArrow
                raised: false
                hovered: host.hovered
                pressed: host.down
                live: host.enabled
            }

            // A drop-down button's arrow is part of its face.
            Arrow {
                visible: !host.editable
                control: host
                x: Math.round((parent.width - width) / 2)
                y: Math.round((parent.height - height) / 2)
                direction: Qt.DownArrow
                color: host.enabled ? WindowsStyle.buttonText(host.palette) : WindowsStyle.grayText(host.palette)
            }
        }
    }

    // A field in either case, as on Qt: one that cannot be typed in shows
    // the text of the current row and leaves a press to the combo box.
    contentItem: Component {
        TextField {
            id: field

            leftPadding: host.mirrored ? 1 : 3
            rightPadding: host.mirrored ? 3 : 1
            topPadding: 2 - host.padding
            bottomPadding: 2 - host.padding

            text: host.editable ? host.editText : host.displayText

            enabled: host.editable
            autoScroll: host.editable
            // The keys move through the rows while the popup is open.
            readOnly: host.down
            inputMethodHints: host.inputMethodHints
            validator: host.validator
            selectByMouse: host.selectTextByMouse

            font: host.font
            color: !host.enabled ? WindowsStyle.grayText(host.palette)
                   : host.editable ? WindowsStyle.fieldText(host.palette) : WindowsStyle.buttonText(host.palette)
            selectionColor: WindowsStyle.highlight(host.palette)
            selectedTextColor: WindowsStyle.highlightedText(host.palette)
            verticalAlignment: Text.AlignVCenter

            // The combo box speaks for its text.
            Accessible.ignored: !host.editable
            Accessible.name: host.Accessible.name

            // The combo box's own background is the frame.
            background: Component {
                Item {}
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: WindowsStyle.buttonWidth
            implicitHeight: WindowsStyle.controlHeight
            visible: !host.flat || host.down || host.editable

            ButtonFace {
                anchors.fill: parent
                visible: !host.editable
                control: host
            }

            FieldFrame {
                anchors.fill: parent
                visible: host.editable
                control: host
            }
        }
    }

    // The rows, under the combo box and as wide as it is, one pixel up so
    // the two edges share a line, and no taller than the window has room
    // for between the margins: more rows than that scroll.
    popup: Component {
        T.Popup {
            id: list

            y: host.height - 1
            width: host.width
            implicitHeight: contentItem.implicitHeight + topPadding + bottomPadding
            padding: 1
            topMargin: 6
            bottomMargin: 6
            // Not on any press outside it: a press on the combo box is the
            // combo box's to answer.
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent

            // The rows are those of `delegateModel`, and the view's
            // current one is the one the keys or the pointer are on.
            contentItem: Component {
                ListView {
                    clip: true
                    implicitHeight: contentHeight
                    model: host.delegateModel
                    currentIndex: host.highlightedIndex
                    highlightMoveDuration: 0

                    ScrollIndicator.vertical: ScrollIndicator {}
                }
            }

            background: Component {
                MenuFrame {
                    control: list
                }
            }
        }
    }
}
