// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// exposed dropdown (https://m3.material.io/components/menus/specs and
// https://m3.material.io/components/text-fields/specs).
//
// A text field's container (impl/TextContainer.qml), 56 high, with a 24 arrow
// that turns over while the popup is open; the popup is a menu: a
// surfaceContainer plate, radius 4, elevation 3, rows 48 high.
//
// DECISION: the container honours `Material.containerStyle` (filled by
// default, as M3's exposed dropdown; outlined when asked), as TextField does.
// DECISION: the popup opens under the box and fades in; it does not grow
// (M3's scale-in is movement, and under Motion.reduced nothing grows; one
// look for both keeps a popup's measured height true while it opens).
// The editable box shows a TextField without a container of its own.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.Material
import Ljos.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Design

T.ComboBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             Math.max(implicitContentHeight, implicitIndicatorHeight)
                             + topPadding + bottomPadding)

    readonly property bool __dark: control.Material.theme === Material.Dark

    leftPadding: 16 + (!control.mirrored || !indicator || !indicator.visible ? 0 : indicator.width + 4)
    rightPadding: 12 + (control.mirrored || !indicator || !indicator.visible ? 0 : indicator.width + 4)
    topPadding: 0
    bottomPadding: 0

    // A row of the popup: a menu item's 48, the current row in the accent.
    delegate: ItemDelegate {
        width: control.width
        text: control.textAt(index)
        highlighted: control.highlightedIndex === index
        hoverEnabled: control.hoverEnabled
        font.weight: control.currentIndex === index ? Font.DemiBold : Font.Normal
    }

    // A chevron of our own, 24 across, upside down while the popup is open.
    indicator: Component {
        Item {
            id: arrow
            implicitWidth: 24
            implicitHeight: 24
            x: control.mirrored ? 12 : control.width - width - 12
            y: (control.height - height) / 2
            rotation: control.popup.visible ? 180 : 0
            opacity: control.enabled ? 1 : M3.disabledContentOpacity
            Behavior on rotation {
                enabled: !Motion.reduced
                NumberAnimation { duration: M3.short4; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
            }

            Shape {
                x: 7
                y: 9
                width: 10
                height: 6
                ShapePath {
                    strokeWidth: 2
                    strokeColor: control.popup.visible ? control.Material.accent : M3.onSurfaceVariant(control.__dark)
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    PathSvg { path: "M 0 0 L 5 5 L 10 0" }
                }
            }
        }
    }

    // The box shows the current row's text; an editable one is typed in. It is
    // a TextField with no container: the combo box's background is the field's.
    contentItem: Component {
        TextField {
            id: field

            // The field scrolls its text: a long row never widens the box.
            implicitWidth: 0
            leftPadding: 0
            rightPadding: 0
            topPadding: 0
            bottomPadding: 0

            text: control.editable ? control.editText : control.displayText

            enabled: control.editable
            autoScroll: control.editable
            // The keys move through the rows while the popup is open.
            readOnly: control.down
            inputMethodHints: control.inputMethodHints
            validator: control.validator
            selectByMouse: control.selectTextByMouse

            font: control.font
            color: control.enabled ? control.Material.foreground : control.Material.hintTextColor
            selectionColor: Qt.rgba(control.Material.accent.r, control.Material.accent.g, control.Material.accent.b, 0.4)
            selectedTextColor: color
            verticalAlignment: Text.AlignVCenter

            // The combo box speaks for its text.
            Accessible.ignored: !control.editable
            Accessible.name: control.Accessible.name

            background: null
        }
    }

    background: Component {
        TextContainer {
            implicitWidth: 120
            implicitHeight: control.Material.textFieldHeight
            filled: control.Material.containerStyle === Material.Filled
            focused: control.activeFocus || control.popup.visible
            hovered: control.hovered
            enabled: control.enabled
            radius: M3.radiusOr(control.Material.roundedScale, M3.shapeExtraSmall, height)
            fillColor: M3.surfaceContainerHighest(control.__dark)
            lineColor: M3.onSurfaceVariant(control.__dark)
            hoverLineColor: M3.onSurface(control.__dark)
            focusColor: control.Material.accent
            ink: M3.onSurface(control.__dark)
            gapColor: control.Material.background
        }
    }

    // The rows, under the box, as wide as it is and no taller than the window
    // has room for between the margins: more rows scroll.
    popup: Component {
        T.Popup {
            y: control.height
            width: control.width
            implicitHeight: contentItem.implicitHeight + topPadding + bottomPadding
            topMargin: 6
            bottomMargin: 6
            topPadding: 8
            bottomPadding: 8
            // Not on any press outside it: a press on the combo box is the
            // combo box's to answer.
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent

            enter: Transition {
                NumberAnimation { property: "opacity"; from: 0; to: 1; duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standardDecelerate }
            }
            exit: Transition {
                NumberAnimation { property: "opacity"; from: 1; to: 0; duration: M3.short2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standardAccelerate }
            }

            // The rows are those of `delegateModel`, and the view's current
            // one is the one the keys or the pointer are on.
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
