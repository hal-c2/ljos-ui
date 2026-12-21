// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html, which lists
// SearchField among the controls the style draws), Qt's SearchField page
// (https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html) and
// Microsoft's public WinUI 3 auto-suggest box page
// (learn.microsoft.com/windows/apps/design/controls/auto-suggest-box): the
// look Ljos/Controls/Fluent/SearchField.qml draws, in Qt's API. A 32 px
// text box with the query glyph and, while there is text, a delete button;
// the suggestions on the flyout surface (8 px radius, 4 px of padding) as
// the combo box's list, rows 32 px tall.
// DECISION: the query glyph sits at the start, where Qt's search indicator
// is, not at WinUI's end, so mirroring and the clear button keep the same
// places in every look.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.SearchField {
    id: host

    readonly property var fluentTokens: Tokens.of(host.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The glyph has the start and the delete button the end, which
    // mirroring swaps: a 16 px glyph with 8 px either side.
    readonly property real buttonSpace: 8 + Tokens.iconSize + 8
    padding: 0
    leftPadding: buttonSpace
    rightPadding: buttonSpace
    hoverEnabled: true
    font.pixelSize: Tokens.bodySize

    // A row of the list, 32 px tall with 2 px between rows; the one the
    // keys are on takes the subtle fill.
    delegate: T.ItemDelegate {
        id: row
        width: ListView.view ? ListView.view.width : host.width
        topInset: 2
        bottomInset: 2
        implicitHeight: Tokens.controlHeight + 4
        text: host.textRole ? model[host.textRole] : modelData
        highlighted: host.highlightedIndex === index
        hoverEnabled: host.hoverEnabled
        leftPadding: 12
        rightPadding: 12
        font: host.font

        contentItem: Text {
            text: row.text
            font: row.font
            color: row.enabled ? host.fluentTokens.textPrimary : host.fluentTokens.textDisabled
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
        }

        background: SubtleBackground {
            implicitHeight: Tokens.controlHeight
            control: row
            highlighted: row.highlighted
        }
    }

    searchIndicator.indicator: Component {
        Item {
            implicitWidth: host.buttonSpace
            implicitHeight: Tokens.controlHeight
            x: host.mirrored ? host.width - width : 0
            y: (host.height - height) / 2

            Shape {
                objectName: "lens"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: Tokens.iconSize
                height: Tokens.iconSize
                ShapePath {
                    strokeWidth: 1.25
                    strokeColor: host.enabled ? host.fluentTokens.textSecondary : host.fluentTokens.textDisabled
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathAngleArc { centerX: 6.5; centerY: 6.5; radiusX: 5; radiusY: 5; startAngle: 0; sweepAngle: 360 }
                }
                ShapePath {
                    strokeWidth: 1.5
                    strokeColor: host.enabled ? host.fluentTokens.textSecondary : host.fluentTokens.textDisabled
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathSvg { path: "M 10.5 10.5 L 14.5 14.5" }
                }
            }
        }
    }

    clearIndicator.indicator: Component {
        Item {
            implicitWidth: host.buttonSpace
            implicitHeight: Tokens.controlHeight
            x: host.mirrored ? 0 : host.width - width
            y: (host.height - height) / 2
            visible: host.text.length > 0

            Shape {
                objectName: "clear"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: Tokens.iconSize
                height: Tokens.iconSize
                ShapePath {
                    strokeWidth: 1.25
                    strokeColor: host.clearIndicator.pressed ? host.fluentTokens.textPrimary : host.fluentTokens.textSecondary
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathSvg { path: "M 4 4 L 12 12 M 12 4 L 4 12" }
                }
            }
        }
    }

    contentItem: Component {
        T.TextField {
            text: host.text
            padding: 0
            font: host.font
            color: host.enabled ? host.fluentTokens.textPrimary : host.fluentTokens.textDisabled
            selectionColor: host.fluentTokens.accentDefault
            selectedTextColor: host.fluentTokens.textOnAccentPrimary
            verticalAlignment: TextInput.AlignVCenter
            horizontalAlignment: host.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            Accessible.searchEdit: true
            Accessible.name: host.Accessible.name

            // The search field's own plate is behind it.
            background: Item {}
        }
    }

    background: Component {
        Item {
            implicitWidth: 200
            implicitHeight: Tokens.controlHeight

            TextFieldBackground {
                anchors.fill: parent
                control: host
            }
            FocusFrame {
                control: host
                theme: host.fluentTokens
            }
        }
    }

    // The suggestions, 4 px under the field, at least 160 wide and no
    // taller than the window has room for between the margins.
    popup: Component {
        T.Popup {
            y: host.height + 4
            width: Math.max(host.width, 160)
            implicitHeight: contentItem.implicitHeight + topPadding + bottomPadding
            padding: 4
            topMargin: 6
            bottomMargin: 6
            // A press on the field is the field's to answer.
            closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent

            // A fade only: nothing in the list moves, so reduced motion
            // changes nothing here.
            enter: Transition {
                NumberAnimation {
                    property: "opacity"
                    from: 0
                    to: 1
                    duration: Tokens.fastDuration
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: Tokens.decelerate
                }
            }
            exit: Transition {
                NumberAnimation {
                    property: "opacity"
                    from: 1
                    to: 0
                    duration: Tokens.fasterDuration
                }
            }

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
                PopupBackground {
                    acrylic: true
                    theme: host.fluentTokens
                    depth: 16
                }
            }
        }
    }
}
