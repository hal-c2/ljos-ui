// The macOS style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html,
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (which lists
// SearchField among the controls the style draws) and Apple's Human
// Interface Guidelines ("Search fields", "Menus", "Focus and selection"):
// the look Ljos/Controls/macOS/SearchField.qml draws, in Qt's API.
//
// A text field's well with round ends, a magnifying glass at its start in
// the secondary label colour and, while there is text, a clear circle at
// its end. The suggestions are a menu, rows 22 high, the highlighted one
// on the accent with `accentText`, fading in and out. The focus ring shows
// whenever it has the focus, as a text field's does on macOS.
import QtQuick
import QtQuick.Shapes
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.SearchField {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property var metrics: Aqua.metrics(Aqua.regular)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // Each 12-point glyph has 4 on either side of it: the glass the start
    // and the clear circle the end, which mirroring swaps.
    readonly property real buttonSpace: Aqua.spacingSmall + 12 + Aqua.spacingSmall
    padding: 0
    leftPadding: buttonSpace
    rightPadding: buttonSpace
    hoverEnabled: true
    font.pixelSize: Aqua.fontSize

    delegate: T.ItemDelegate {
        id: row
        width: ListView.view ? ListView.view.width : control.width
        implicitHeight: Aqua.menuItemHeight
        padding: 0
        leftPadding: Aqua.menuInset + Aqua.spacing
        rightPadding: Aqua.menuInset + Aqua.spacing
        text: control.textRole ? model[control.textRole] : modelData
        highlighted: control.highlightedIndex === index
        hoverEnabled: control.hoverEnabled
        font: control.font

        contentItem: Text {
            text: row.text
            font: row.font
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            color: row.highlighted ? control.look.accentText : control.look.label
        }

        background: Item {
            Rectangle {
                x: Aqua.menuInset
                width: parent.width - 2 * Aqua.menuInset
                height: parent.height
                radius: Aqua.menuItemRadius
                visible: row.highlighted
                color: control.look.accent
            }
        }
    }

    searchIndicator.indicator: Component {
        Item {
            implicitWidth: control.buttonSpace
            implicitHeight: control.metrics.fieldHeight
            x: control.mirrored ? control.width - width : 0
            y: (control.height - height) / 2

            Shape {
                objectName: "lens"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 12
                height: 12
                ShapePath {
                    strokeWidth: 1.25
                    strokeColor: control.enabled ? control.look.secondaryLabel : control.look.disabledControlText
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathAngleArc { centerX: 5; centerY: 5; radiusX: 4; radiusY: 4; startAngle: 0; sweepAngle: 360 }
                }
                ShapePath {
                    strokeWidth: 1.5
                    strokeColor: control.enabled ? control.look.secondaryLabel : control.look.disabledControlText
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathSvg { path: "M 8 8 L 11.25 11.25" }
                }
            }
        }
    }

    clearIndicator.indicator: Component {
        Item {
            implicitWidth: control.buttonSpace
            implicitHeight: control.metrics.fieldHeight
            x: control.mirrored ? 0 : control.width - width
            y: (control.height - height) / 2
            visible: control.text.length > 0

            // A filled circle with a cross through it, darker while pressed.
            Shape {
                objectName: "clear"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 12
                height: 12
                ShapePath {
                    strokeWidth: 0
                    strokeColor: "transparent"
                    fillColor: control.clearIndicator.pressed ? control.look.secondaryLabel : control.look.tertiaryLabel
                    PathAngleArc { centerX: 6; centerY: 6; radiusX: 6; radiusY: 6; startAngle: 0; sweepAngle: 360 }
                }
                ShapePath {
                    strokeWidth: 1.25
                    strokeColor: control.look.controlBackground
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathSvg { path: "M 4 4 L 8 8 M 8 4 L 4 8" }
                }
            }
        }
    }

    contentItem: Component {
        T.TextField {
            text: control.text
            padding: 0
            font: control.font
            color: control.enabled ? control.look.text : control.look.disabledControlText
            selectionColor: control.look.selectedTextBackground
            // macOS shades the selection and keeps the text colour.
            selectedTextColor: control.look.text
            verticalAlignment: TextInput.AlignVCenter
            horizontalAlignment: control.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            Accessible.searchEdit: true
            Accessible.name: control.Accessible.name

            background: Item {}
        }
    }

    background: Component {
        FieldBezel {
            implicitWidth: 200
            implicitHeight: control.metrics.fieldHeight
            look: control.look
            // HIG "Search fields": the field's ends are round.
            radius: height / 2
            focusShown: control.activeFocus
            dimmed: !control.enabled
        }
    }

    // The suggestions, a menu 4 under the field, at least 160 wide and no
    // taller than the window has room for between the margins.
    popup: Component {
        T.Popup {
            y: control.height + Aqua.spacingSmall
            width: Math.max(control.width, 160)
            implicitHeight: contentItem.implicitHeight + topPadding + bottomPadding
            topPadding: Aqua.menuInset
            bottomPadding: Aqua.menuInset
            topMargin: 6
            bottomMargin: 6
            // A press on the field is the field's to answer.
            closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent

            enter: PopupFade {}
            exit: PopupFadeOut {}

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
                    look: control.look
                }
            }
        }
    }
}
