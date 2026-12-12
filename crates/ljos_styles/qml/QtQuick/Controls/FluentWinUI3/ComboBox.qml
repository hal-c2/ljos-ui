// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// ComboBox page, and Microsoft's public WinUI 3 design documentation of
// combo boxes (learn.microsoft.com/windows/apps/design/controls/combo-box):
// a 32 px plate like a button's (a text box's when editable), a 12 px
// chevron 11 px from the end, and a list in the 8 px overlay radius with
// 4 px of padding, its rows 32 px tall and the current one marked with the
// accent pill.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.ComboBox {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             Math.max(implicitContentHeight, implicitIndicatorHeight)
                             + topPadding + bottomPadding)

    spacing: 8
    topPadding: 5
    bottomPadding: 6
    // 12 px before the text; on the chevron's side, its 11 px, its width
    // and a gap, so the text keeps clear of it.
    leftPadding: mirrored ? 11 + 12 + spacing : 12
    rightPadding: mirrored ? 12 : 11 + 12 + spacing

    // A row of the popup, a list row 32 px tall. DECISION: the current row
    // is marked by the pill, not by a heavier face as Qt's other styles do.
    delegate: T.ItemDelegate {
        id: row

        width: host.width - 8
        implicitHeight: 32
        text: host.textAt(index)
        highlighted: host.highlightedIndex === index
        hoverEnabled: host.hoverEnabled

        leftPadding: 12
        rightPadding: 12
        topPadding: 5
        bottomPadding: 6
        spacing: 8

        contentItem: Component {
            IconLabel {
                readonly property var theme: Tokens.of(host.palette)
                spacing: row.spacing
                mirrored: row.mirrored
                display: row.display
                alignment: Qt.AlignLeft
                text: row.text
                font: row.font
                color: row.enabled ? theme.textPrimary : theme.textDisabled
            }
        }

        background: Component {
            SubtleBackground {
                implicitHeight: 32
                control: row
                highlighted: row.highlighted
                selected: host.currentIndex === index
                // The pill is for the current row, not for the one the
                // pointer or a key is on.
                showPill: selected
            }
        }
    }

    indicator: Component {
        Chevron {
            readonly property var theme: Tokens.of(host.palette)
            x: host.mirrored ? 11 : host.width - width - 11
            y: host.topPadding + (host.availableHeight - height) / 2
            size: 12
            direction: Qt.DownArrow
            color: host.enabled ? theme.textSecondary : theme.textDisabled
        }
    }

    // A field in either case: one that cannot be typed in shows the text
    // of the current row and leaves a press to the combo box. It has no
    // plate; the combo box's is behind it.
    contentItem: Component {
        T.TextField {
            readonly property var theme: Tokens.of(host.palette)

            leftPadding: 0
            rightPadding: 0
            topPadding: 0
            bottomPadding: 0

            text: host.editable ? host.editText : host.displayText

            enabled: host.editable
            autoScroll: host.editable
            // The keys move through the rows while the popup is open.
            readOnly: host.down
            inputMethodHints: host.inputMethodHints
            validator: host.validator
            selectByMouse: host.selectTextByMouse

            font: host.font
            color: host.enabled ? theme.textPrimary : theme.textDisabled
            selectionColor: host.palette.highlight
            selectedTextColor: host.palette.highlightedText
            verticalAlignment: Text.AlignVCenter

            // The combo box speaks for its text.
            Accessible.ignored: !host.editable
            Accessible.name: host.Accessible.name
        }
    }

    background: Component {
        Item {
            readonly property var theme: Tokens.of(host.palette)
            implicitWidth: 120
            implicitHeight: 32

            ControlBackground {
                anchors.fill: parent
                control: host
                visible: !host.editable
                pressed: host.down
            }

            TextFieldBackground {
                anchors.fill: parent
                control: host
                visible: host.editable
            }

            FocusFrame {
                control: host
                theme: parent.theme
            }
        }
    }

    // The rows, under the combo box and as wide as it is, and no taller
    // than the window has room for between the margins: more rows than
    // that scroll.
    popup: Component {
        T.Popup {
            readonly property var theme: Tokens.of(host.palette)

            y: host.height + 4
            width: host.width
            implicitHeight: contentItem.implicitHeight + topPadding + bottomPadding
            padding: 4
            topMargin: 6
            bottomMargin: 6
            // Not on any press outside it: a press on the combo box is the
            // combo box's to answer.
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent

            // A fade only: nothing in the list moves, so reduced motion
            // changes nothing here.
            enter: Transition {
                NumberAnimation {
                    property: "opacity"
                    from: 0
                    to: 1
                    duration: theme.fastDuration
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: theme.decelerate
                }
            }
            exit: Transition {
                NumberAnimation {
                    property: "opacity"
                    from: 1
                    to: 0
                    duration: theme.fasterDuration
                }
            }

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
                PopupBackground {
                    acrylic: true
                    theme: Tokens.of(host.palette)
                    depth: 16
                }
            }
        }
    }
}
