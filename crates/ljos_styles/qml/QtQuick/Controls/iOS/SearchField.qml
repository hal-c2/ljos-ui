// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md),
// written from https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html,
// https://doc.qt.io/qt-6/qtquickcontrols-ios.html (which lists SearchField
// among the controls the style draws) and Apple's Human Interface
// Guidelines, "Search fields": the look Ljos/Controls/iOS/SearchField.ljos
// draws, in Qt's API.
//
// A rounded field on the tertiary fill with a magnifying glass at the start
// in the secondary label colour and, while there is text, a filled clear
// circle at the end in the tertiary label colour. The suggestions are a
// menu's Platter, rows 44 high, the row the keys are on in the system fill.
import QtQuick
import QtQuick.Shapes
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.SearchField {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // Each glyph has a 20-point slot with 4 on either side of it: the glass
    // the start and the clear circle the end, which mirroring swaps.
    readonly property real buttonSpace: 4 + 20 + 4
    padding: 0
    leftPadding: buttonSpace
    rightPadding: buttonSpace
    hoverEnabled: true
    font.pixelSize: IOSStyle.bodySize
    opacity: enabled ? 1 : IOSStyle.disabledOpacity

    delegate: T.ItemDelegate {
        id: row
        width: ListView.view ? ListView.view.width : control.width
        implicitHeight: IOSStyle.rowHeight
        text: control.textRole ? model[control.textRole] : modelData
        highlighted: control.highlightedIndex === index
        hoverEnabled: control.hoverEnabled
        leftPadding: IOSStyle.rowInset
        rightPadding: IOSStyle.rowInset
        font: control.font

        contentItem: Text {
            text: row.text
            font: row.font
            color: IOSStyle.label
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
        }

        background: Item {
            Rectangle {
                width: parent.width
                height: parent.height
                // The keys' row, the one Return takes, on the system fill;
                // the pointer does not move it, so the row under it is only
                // tinted.
                color: row.highlighted || row.down ? IOSStyle.systemFill
                     : row.hovered ? IOSStyle.quaternarySystemFill : "transparent"
            }
            FocusRing {
                gap: 0
                shown: row.highlighted
            }
        }
    }

    searchIndicator.indicator: Component {
        Item {
            implicitWidth: control.buttonSpace
            implicitHeight: IOSStyle.fieldHeight
            x: control.mirrored ? control.width - width : 0
            y: (control.height - height) / 2

            Shape {
                objectName: "lens"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 14
                height: 14
                ShapePath {
                    strokeWidth: 1.5
                    strokeColor: IOSStyle.secondaryLabel
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathAngleArc { centerX: 6; centerY: 6; radiusX: 5; radiusY: 5; startAngle: 0; sweepAngle: 360 }
                }
                ShapePath {
                    strokeWidth: 1.75
                    strokeColor: IOSStyle.secondaryLabel
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathSvg { path: "M 9.75 9.75 L 13.25 13.25" }
                }
            }
        }
    }

    clearIndicator.indicator: Component {
        Item {
            implicitWidth: control.buttonSpace
            implicitHeight: IOSStyle.fieldHeight
            x: control.mirrored ? 0 : control.width - width
            y: (control.height - height) / 2
            visible: control.text.length > 0

            // A filled circle with a cross through it, darker while pressed.
            Shape {
                objectName: "clear"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 14
                height: 14
                ShapePath {
                    strokeWidth: 0
                    strokeColor: "transparent"
                    fillColor: control.clearIndicator.pressed ? IOSStyle.secondaryLabel : IOSStyle.tertiaryLabel
                    PathAngleArc { centerX: 7; centerY: 7; radiusX: 7; radiusY: 7; startAngle: 0; sweepAngle: 360 }
                }
                ShapePath {
                    strokeWidth: 1.5
                    strokeColor: IOSStyle.systemBackground
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathSvg { path: "M 4.75 4.75 L 9.25 9.25 M 9.25 4.75 L 4.75 9.25" }
                }
            }
        }
    }

    contentItem: Component {
        T.TextField {
            text: control.text
            padding: 0
            font: control.font
            color: control.palette.text
            selectionColor: IOSStyle.alpha(control.palette.accent, 0.3)
            selectedTextColor: control.palette.text
            verticalAlignment: TextInput.AlignVCenter
            horizontalAlignment: control.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            Accessible.searchEdit: true
            Accessible.name: control.Accessible.name

            background: Item {}
        }
    }

    background: Component {
        Item {
            implicitWidth: 200
            implicitHeight: IOSStyle.fieldHeight

            Rectangle {
                width: parent.width
                height: parent.height
                radius: IOSStyle.fieldRadius
                color: IOSStyle.tertiarySystemFill
            }
            FocusRing {
                cornerRadius: IOSStyle.fieldRadius
                shown: control.visualFocus
            }
        }
    }

    // The suggestions, a menu 4 under the field, at least a menu's width.
    popup: Component {
        T.Popup {
            y: control.height + 4
            width: Math.max(control.width, IOSStyle.menuWidth)
            implicitHeight: contentItem.implicitHeight + topPadding + bottomPadding
            margins: 8
            padding: 0
            verticalPadding: 4
            // A press on the field is the field's to answer.
            closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent

            enter: Transition {
                NumberAnimation { property: "opacity"; from: 0; to: 1; duration: IOSStyle.quick; easing.type: Easing.OutCubic }
                NumberAnimation {
                    property: "scale"; from: IOSStyle.reducedMotion ? 1 : 0.9; to: 1
                    duration: IOSStyle.settle; easing.type: Easing.OutCubic
                }
            }
            exit: Transition {
                NumberAnimation { property: "opacity"; to: 0; duration: IOSStyle.quick; easing.type: Easing.OutCubic }
            }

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
                Platter {
                    radius: IOSStyle.menuRadius
                }
            }
        }
    }
}
