// The Windows style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html,
// https://doc.qt.io/qt-6/qtquickcontrols-windows.html (which lists
// SearchField among the controls the style draws) and Microsoft's text box
// and drop-down list guidelines
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-text-boxes,
// https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-drop-down-lists):
// the look Ljos/Controls/Windows/SearchField.ljos draws, in Qt's API.
//
// An edit box (the editable combo box's frame) with a search glyph at the
// start and, while there is text, a flat clear button at the end that takes
// a face under the pointer. The suggestions are a menu frame joined to the
// box's edge with 22-pixel rows, the highlighted one on the highlight.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.SearchField {
    // Not `control`: inside a part's component that names the part's own
    // property, which the Windows parts have.
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The glyph has the start and the clear button the end, which
    // mirroring swaps; each is a drop button wide.
    readonly property real buttonSpace: WindowsStyle.dropButtonWidth + WindowsStyle.spacingTiny
    padding: 0
    leftPadding: buttonSpace
    rightPadding: buttonSpace
    hoverEnabled: true
    // Segoe UI 9 pt at 96 dpi; the family is the platform's.
    font.pixelSize: WindowsStyle.fontSize

    readonly property color glyphColor: host.enabled ? WindowsStyle.glyph(host.palette) : WindowsStyle.grayText(host.palette)

    // A row of the list: 22 pixels, the keys' row on the highlight. Only
    // that row, the one Return takes, is on it: the pointer does not move
    // it, so the row under the pointer is only tinted.
    delegate: T.ItemDelegate {
        id: row
        width: ListView.view ? ListView.view.width : host.width
        implicitHeight: WindowsStyle.menuItemHeight
        text: host.textRole ? model[host.textRole] : modelData
        highlighted: host.highlightedIndex === index
        hoverEnabled: host.hoverEnabled
        leftPadding: WindowsStyle.spacingSmall - 1
        rightPadding: WindowsStyle.spacingSmall - 1
        font: host.font

        contentItem: Text {
            text: row.text
            font: row.font
            color: row.highlighted ? WindowsStyle.highlightedText(host.palette) : WindowsStyle.fieldText(host.palette)
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
        }

        background: Rectangle {
            color: row.highlighted ? WindowsStyle.highlight(host.palette)
                   : row.hovered ? WindowsStyle.hoverFill(host.palette) : "transparent"
        }
    }

    searchIndicator.indicator: Component {
        Item {
            implicitWidth: host.buttonSpace
            implicitHeight: WindowsStyle.controlHeight
            x: host.mirrored ? host.width - width : 0
            y: (host.height - height) / 2

            Shape {
                objectName: "lens"
                x: Math.round((parent.width - width) / 2)
                y: Math.round((parent.height - height) / 2)
                width: WindowsStyle.iconSizeSmall
                height: WindowsStyle.iconSizeSmall
                ShapePath {
                    strokeWidth: 1
                    strokeColor: host.glyphColor
                    fillColor: "transparent"
                    PathAngleArc { centerX: 5; centerY: 5; radiusX: 4; radiusY: 4; startAngle: 0; sweepAngle: 360 }
                }
                ShapePath {
                    strokeWidth: 1.5
                    strokeColor: host.glyphColor
                    fillColor: "transparent"
                    PathSvg { path: "M 8 8 L 11.5 11.5" }
                }
            }
        }
    }

    clearIndicator.indicator: Component {
        Item {
            implicitWidth: host.buttonSpace
            implicitHeight: WindowsStyle.controlHeight
            x: host.mirrored ? 0 : host.width - width
            y: (host.height - height) / 2
            visible: host.text.length > 0

            // Flat until the pointer is on it, sunken while pressed, as a
            // toolbar button is.
            ButtonFace {
                x: 1
                y: 1
                width: parent.width - 2
                height: parent.height - 2
                visible: host.clearIndicator.hovered || host.clearIndicator.pressed
                control: host
                pressed: host.clearIndicator.pressed
                hovered: host.clearIndicator.hovered
                // The field shows the focus, not its button.
                showsFocus: false
            }

            Shape {
                objectName: "clear"
                x: Math.round((parent.width - width) / 2)
                y: Math.round((parent.height - height) / 2)
                width: WindowsStyle.iconSizeSmall
                height: WindowsStyle.iconSizeSmall
                ShapePath {
                    strokeWidth: 1.25
                    strokeColor: host.glyphColor
                    fillColor: "transparent"
                    PathSvg { path: "M 3 3 L 9 9 M 9 3 L 3 9" }
                }
            }
        }
    }

    contentItem: Component {
        T.TextField {
            text: host.text
            padding: 0
            font: host.font
            color: host.enabled ? WindowsStyle.fieldText(host.palette) : WindowsStyle.grayText(host.palette)
            selectionColor: WindowsStyle.highlight(host.palette)
            selectedTextColor: WindowsStyle.highlightedText(host.palette)
            verticalAlignment: TextInput.AlignVCenter
            horizontalAlignment: host.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            Accessible.searchEdit: true
            Accessible.name: host.Accessible.name

            // The search field's own background is the frame.
            background: Item {}
        }
    }

    background: Component {
        FieldFrame {
            implicitWidth: 120
            implicitHeight: WindowsStyle.controlHeight
            control: host
        }
    }

    // Joined to the box's edge, as the Windows list is: one pixel up so the
    // two edges share a line, and no taller than the window has room for
    // between the margins.
    popup: Component {
        T.Popup {
            id: list
            y: host.height - 1
            width: host.width
            implicitHeight: contentItem.implicitHeight + topPadding + bottomPadding
            padding: 1
            topMargin: 6
            bottomMargin: 6
            // A press on the field is the field's to answer.
            closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent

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

            background: Component {
                MenuFrame {
                    control: list
                }
            }
        }
    }
}
