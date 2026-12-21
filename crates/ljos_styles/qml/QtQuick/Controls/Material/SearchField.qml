// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html (which lists
// SearchField among the controls the style draws) and Material 3's search
// bar (https://m3.material.io/components/search/specs): the look
// Ljos/Controls/Material/SearchField.ljos draws, in Qt's API.
//
// A search bar: a text field's height, fully rounded, on
// surfaceContainerHigh, with a 24 search icon at the start and, while there
// is text, a 24 clear icon at the end in an icon button's round state
// layer. The suggestions are a menu: a surfaceContainer plate, radius 4,
// elevation 3, Material's ItemDelegate rows. Disabled: the whole control at
// .38.
// DECISION: M3's search bar opens a search view; a SearchField keeps its
// field in place, so its suggestions open under the bar as ComboBox's menu
// does, fading in without growing.
// DECISION: the keyboard's focus is a 2 px accent outline on the bar, as
// Button shows it; Ljós's FocusRing reads the dialect's roles.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.SearchField {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    readonly property bool __dark: control.Material.theme === Material.Dark
    // Each icon has 16 on either side of it: the search icon the start and
    // the clear icon the end, which mirroring swaps.
    readonly property real buttonSpace: 16 + 24 + 16

    padding: 0
    leftPadding: buttonSpace
    rightPadding: buttonSpace
    hoverEnabled: true
    opacity: enabled ? 1 : M3.disabledContentOpacity
    font.pixelSize: 16

    delegate: ItemDelegate {
        width: ListView.view ? ListView.view.width : control.width
        text: control.textRole ? model[control.textRole] : modelData
        highlighted: control.highlightedIndex === index
        hoverEnabled: control.hoverEnabled
        font: control.font
    }

    searchIndicator.indicator: Component {
        Item {
            implicitWidth: control.buttonSpace
            implicitHeight: control.Material.textFieldHeight
            x: control.mirrored ? control.width - width : 0
            y: (control.height - height) / 2

            // Material Symbols' search: a lens and its handle.
            Shape {
                objectName: "lens"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 24
                height: 24
                ShapePath {
                    strokeWidth: 2
                    strokeColor: M3.onSurface(control.__dark)
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathAngleArc { centerX: 9.5; centerY: 9.5; radiusX: 5.5; radiusY: 5.5; startAngle: 0; sweepAngle: 360 }
                }
                ShapePath {
                    strokeWidth: 2
                    strokeColor: M3.onSurface(control.__dark)
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathSvg { path: "M 13.5 13.5 L 19 19" }
                }
            }
        }
    }

    clearIndicator.indicator: Component {
        Item {
            implicitWidth: control.buttonSpace
            implicitHeight: control.Material.textFieldHeight
            x: control.mirrored ? 0 : control.width - width
            y: (control.height - height) / 2
            visible: control.text.length > 0

            // An icon button's state layer, round around the icon.
            StateLayer {
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 40
                height: 40
                radius: width / 2
                ink: M3.onSurfaceVariant(control.__dark)
                hovered: control.clearIndicator.hovered
                pressed: control.clearIndicator.pressed
            }

            Shape {
                objectName: "clear"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: 24
                height: 24
                ShapePath {
                    strokeWidth: 2
                    strokeColor: M3.onSurfaceVariant(control.__dark)
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathSvg { path: "M 6 6 L 18 18 M 18 6 L 6 18" }
                }
            }
        }
    }

    // A TextField with no container of its own: the bar is the field's.
    contentItem: Component {
        TextField {
            text: control.text
            leftPadding: 0
            rightPadding: 0
            topPadding: 0
            bottomPadding: 0
            background: null
            font: control.font
            color: M3.onSurface(control.__dark)
            placeholderTextColor: M3.onSurfaceVariant(control.__dark)
            selectionColor: Qt.rgba(control.Material.accent.r, control.Material.accent.g, control.Material.accent.b, 0.4)
            selectedTextColor: color
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: control.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            Accessible.searchEdit: true
            Accessible.name: control.Accessible.name
        }
    }

    background: Component {
        Item {
            implicitWidth: 200
            implicitHeight: control.Material.textFieldHeight

            Rectangle {
                id: bar
                width: parent.width
                height: parent.height
                radius: height / 2
                color: M3.surfaceContainerHigh(control.__dark)
                border.width: control.visualFocus ? 2 : 0
                border.color: control.Material.accent
            }
            StateLayer {
                width: parent.width
                height: parent.height
                radius: bar.radius
                ink: M3.onSurface(control.__dark)
                hovered: control.hovered
            }
        }
    }

    // The suggestions, 4 under the bar, as wide as it is and no taller than
    // the window has room for between the margins: more rows scroll.
    popup: Component {
        T.Popup {
            y: control.height + 4
            width: control.width
            implicitHeight: contentItem.implicitHeight + topPadding + bottomPadding
            topMargin: 6
            bottomMargin: 6
            padding: 0
            topPadding: 8
            bottomPadding: 8
            // A press on the field is the field's to answer.
            closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent

            enter: Transition {
                NumberAnimation { property: "opacity"; from: 0; to: 1; duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standardDecelerate }
            }
            exit: Transition {
                NumberAnimation { property: "opacity"; from: 1; to: 0; duration: M3.short2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standardAccelerate }
            }

            contentItem: Component {
                ListView {
                    clip: true
                    implicitHeight: contentHeight
                    model: control.delegateModel
                    currentIndex: control.highlightedIndex
                    highlightMoveDuration: 0
                    boundsBehavior: Flickable.StopAtBounds

                    ScrollIndicator.vertical: ScrollIndicator {}
                }
            }

            background: Component {
                Item {
                    ElevationShadow {
                        width: parent.width
                        height: parent.height
                        elevation: 3
                        radius: 4
                        dark: control.__dark
                    }
                    Rectangle {
                        width: parent.width
                        height: parent.height
                        radius: 4
                        color: M3.surfaceContainer(control.__dark)
                    }
                }
            }
        }
    }
}
