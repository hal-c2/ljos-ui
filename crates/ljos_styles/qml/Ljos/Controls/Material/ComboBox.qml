// The Material 3 look of Ljós's ComboBox (CLEAN_ROOM.md), written from
// https://m3.material.io/components/menus/specs (the exposed dropdown menu)
// and https://m3.material.io/components/text-fields/specs, and the API of
// crates/ljos_controls/qml/Ljos/Controls/ComboBox.qml, which it keeps.
//
// A field (impl/TextContainer.qml) 56 px high with a trailing arrow that
// turns 180° while the list is open (at once under reduced motion). The
// list is a PopupSurface (surfaceContainer, radius 4, elevation 3) with
// PopupEnter; its rows are 48 px high with state layers, the current one on
// secondaryContainer. Disabled: the whole control at .38.
// DECISION: the Ljós ComboBox is frameless by default; M3's exposed dropdown
// is always a field, so this one always has a container: filled, or
// outlined where `outline` is set.
// DECISION: a row marks the current item by its secondaryContainer fill
// alone, no check (M3 menus select by fill).
// DECISION: the list is a T.Popup of its own here, not this directory's
// Popup.qml, so the combo box does not depend on it.
// DECISION: the focus ring shows on a combo box that is not editable; an
// editable one shows its focus as a text field does (the indicator).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import Ljos.Design

T.ComboBox {
    id: control

    property bool outline: false
    // Rows that cannot be chosen; the keys still reach them, so a handler
    // of `activated` should refuse them too.
    property var disabledRows: []
    property bool markCurrent: true
    property string iconName: ""

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             Math.max(implicitContentHeight, implicitIndicatorHeight)
                             + topPadding + bottomPadding)

    // The icon's room is at the start and the arrow's at the end, which
    // mirroring swaps.
    readonly property real startSpace: MaterialTheme.spacingLarge
                                       + (iconName.length > 0 ? MaterialTheme.iconSize + MaterialTheme.spacing : 0)
    readonly property real endSpace: MaterialTheme.spacingLarge + MaterialTheme.iconSize + MaterialTheme.spacing
    padding: 0
    leftPadding: mirrored ? endSpace : startSpace
    rightPadding: mirrored ? startSpace : endSpace
    hoverEnabled: true
    opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity
    font.pixelSize: MaterialTheme.bodyLarge

    delegate: T.ItemDelegate {
        id: row
        objectName: "row" + index
        width: ListView.view ? ListView.view.width : control.width
        implicitHeight: MaterialTheme.menuItemHeight
        text: control.textAt(index)
        readonly property bool chosen: control.markCurrent && index === control.currentIndex
        enabled: control.disabledRows.indexOf(index) < 0
        highlighted: control.highlightedIndex === index
        hoverEnabled: control.hoverEnabled
        leftPadding: 12
        rightPadding: 12
        font: control.font
        opacity: enabled ? 1 : MaterialTheme.disabledContentOpacity

        Accessible.checkable: control.markCurrent
        Accessible.checked: chosen

        contentItem: Component {
            Text {
                objectName: "rowLabel"
                text: row.text
                font: row.font
                color: row.chosen ? MaterialTheme.onSecondaryContainer : MaterialTheme.onSurface
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }

        background: Component {
            Item {
                Rectangle {
                    width: parent.width
                    height: parent.height
                    color: row.chosen ? MaterialTheme.secondaryContainer : "transparent"
                }
                StateLayer {
                    width: parent.width
                    height: parent.height
                    ink: MaterialTheme.onSurface
                    hovered: row.hovered
                    focused: row.highlighted
                    pressed: row.down
                }
                Ripple {
                    width: parent.width
                    height: parent.height
                    ink: MaterialTheme.onSurface
                    pressed: row.down
                    pressX: row.pressX
                    pressY: row.pressY
                }
            }
        }
    }

    indicator: Component {
        Icon {
            x: control.mirrored ? MaterialTheme.spacingLarge : control.width - width - MaterialTheme.spacingLarge
            y: (control.height - height) / 2
            name: "chevron-down"
            color: MaterialTheme.onSurfaceVariant
            // Turns to point up while the list is open; at once when reduced.
            rotation: control.popup.visible ? 180 : 0
            Behavior on rotation {
                enabled: !Motion.reduced
                NumberAnimation { duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
            }
        }
    }

    // A field, as every style's combo box has, so an editable one is typed
    // in with the field's keys, validator and edit menu. One that is not
    // editable shows its row in a label instead, which can be cut short.
    contentItem: Component {
        TextField {
            id: field
            implicitWidth: label.implicitWidth
            implicitHeight: label.implicitHeight
            leftPadding: 0
            rightPadding: 0
            topPadding: 0
            bottomPadding: 0
            background: null
            // The combo box is dimmed when it is disabled; the field is
            // disabled whenever the combo box is not editable.
            opacity: 1

            text: control.editable ? control.editText : ""
            enabled: control.editable
            autoScroll: control.editable
            // The keys move through the rows while the popup is open.
            readOnly: control.down
            inputMethodHints: control.inputMethodHints
            validator: control.validator
            selectByMouse: control.selectTextByMouse
            font: control.font
            color: MaterialTheme.onSurface
            horizontalAlignment: control.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            // The combo box speaks for its text.
            Accessible.ignored: !control.editable
            Accessible.name: control.Accessible.name

            Icon {
                objectName: "glyph"
                visible: control.iconName.length > 0
                x: control.mirrored ? parent.width + MaterialTheme.spacing : -(MaterialTheme.iconSize + MaterialTheme.spacing)
                y: (parent.height - height) / 2
                name: control.iconName
            }

            Text {
                id: label
                objectName: "label"
                visible: !control.editable
                width: parent.width
                height: parent.height
                text: control.displayText
                font: control.font
                color: MaterialTheme.onSurface
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: 120
            implicitHeight: MaterialTheme.fieldHeight

            TextContainer {
                id: container
                width: parent.width
                height: parent.height
                filled: !control.outline
                focused: control.activeFocus || control.popup.visible
                hovered: control.hovered
                radius: MaterialTheme.shapeExtraSmall
                fillColor: MaterialTheme.surfaceContainerHighest
                lineColor: MaterialTheme.outline
                hoverLineColor: MaterialTheme.onSurface
                focusColor: MaterialTheme.primary
                ink: MaterialTheme.onSurface
                gapColor: MaterialTheme.surface
            }
            FocusRing {
                target: container
                targetRadius: container.radius
                shown: control.visualFocus && !control.editable
            }
        }
    }

    popup: Component {
        T.Popup {
            // The combo box flips it above where the window has no room
            // below; its rows are not made yet as it says it is about to
            // show, so only where it was put can say which way it opened.
            readonly property bool upward: y < 0
            y: control.height
            width: Math.max(control.width, 112)
            implicitHeight: Math.min(320, contentItem.implicitHeight + topPadding + bottomPadding)
            padding: 0
            topPadding: MaterialTheme.spacing
            bottomPadding: MaterialTheme.spacing
            closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent

            enter: PopupEnter {}
            exit: null

            background: Component {
                PopupSurface {
                    color: MaterialTheme.surfaceContainer
                    radius: MaterialTheme.shapeExtraSmall
                    elevation: 3
                }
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
        }
    }
}
