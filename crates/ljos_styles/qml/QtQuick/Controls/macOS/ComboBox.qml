// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of ComboBox on doc.qt.io, and Apple's
// Human Interface Guidelines ("Pop-up buttons", "Pull-down buttons", "Combo boxes", "Menus").
//
// Not editable, a combo box is a pop-up button: a push-button plate with
// the current text and, at its trailing end, the accent square with the
// up-down chevrons. Editable, it is a combo box: a text field with the
// accent square holding a single chevron down. Its list is a menu: rows 22
// high, the highlighted row an accent plate with `accentText`, a check
// before the current row.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.ComboBox {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    // macOS 26's measures while Liquid Glass is on (Aqua.glassMetrics).
    readonly property var metrics: look.glass ? Aqua.glassMetrics(Aqua.regular) : Aqua.metrics(Aqua.regular)
    // The square's distance from the edge it sits against.
    readonly property real arrowsInset: 3
    // Liquid Glass (macOS 26): a pop-up button that is not editable is a
    // plain plate (impl/PopUpPlate.qml), measured on macOS 27: 24 high, the
    // text 12 in from the start, chevrons 7 by 10.5 whose middle is 13 in
    // from the end (impl/PopUpArrows.qml's `glass`, in a 16-point box, as
    // dark as the text). The indicator is the pop-up button's up and down
    // chevrons (HIG "Pop-up buttons": it picks one of a list), not the
    // pull-down menu's single one the measured SwiftUI Menu draws. It is drawn whether or not the
    // combo box is flat, as macOS 26's menu-style Picker has it.
    readonly property bool plated: look.glass && !editable

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             Math.max(implicitContentHeight, implicitIndicatorHeight)
                             + topPadding + bottomPadding)

    spacing: 4
    verticalPadding: 2
    // The text keeps clear of the indicator, whichever side it is on, and
    // sits 8 in from a plate's edge (12 from a glass one's) or 6 from a field's.
    readonly property real textInset: control.plated ? 12 : control.editable ? 6 : 8
    // DECISION: with the plate, 34 from the text to the end: the chevrons'
    // 16-point box, its middle 13 from the end, and 13 between it and the
    // text. The point the text moved to the start is given to the end, so
    // the plate keeps its width.
    readonly property real arrowsSpace: control.plated ? 34 - textInset
                                        : !indicator || !indicator.visible ? 0
                                        : indicator.width + arrowsInset + spacing
    leftPadding: textInset + (control.mirrored ? arrowsSpace : 0)
    rightPadding: textInset + (control.mirrored ? 0 : arrowsSpace)

    // A row of the popup: its text is the row's. DECISION: the delegate is
    // a T.ItemDelegate of our own, so the popup does not depend on the
    // style's ItemDelegate.
    delegate: T.ItemDelegate {
        id: row
        width: ListView.view ? ListView.view.width : control.width
        implicitHeight: Aqua.menuItemHeight
        padding: 0
        topPadding: 0
        bottomPadding: 0
        leftPadding: Aqua.menuInset + 18
        rightPadding: Aqua.menuInset + 8
        text: control.textAt(index)
        highlighted: control.highlightedIndex === index
        readonly property bool current: control.currentIndex === index
        hoverEnabled: control.hoverEnabled

        contentItem: Text {
            text: row.text
            font: control.font
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            color: !row.enabled ? control.look.disabledControlText
                 : row.highlighted ? control.look.accentText : control.look.label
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

            // The check before the current row.
            Glyph {
                x: Aqua.menuInset + 3
                y: (parent.height - height) / 2
                size: 14
                visible: row.current
                name: "check"
                color: row.highlighted ? control.look.accentText : control.look.label
            }
        }
    }

    indicator: Component {
        PopUpArrows {
            readonly property real inset: control.plated ? 13 - width / 2 : control.arrowsInset
            x: control.mirrored ? inset : control.width - width - inset
            y: (control.height - height) / 2
            implicitWidth: 16
            implicitHeight: 16
            look: control.look
            pullDown: control.editable
            glass: control.plated
            filled: !control.plated
            down: control.down
            visible: control.plated || !control.flat || control.down || control.editable
            opacity: control.enabled ? 1 : 0.5
        }
    }

    // The current text, or what is typed. Not editable it shows the text
    // of the current row and leaves a press to the combo box.
    contentItem: Component {
        T.TextField {
            id: field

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
            color: !control.enabled ? control.look.disabledControlText
                 : control.editable ? control.look.text : control.look.controlText
            selectionColor: control.look.selectedTextBackground
            selectedTextColor: control.look.text
            verticalAlignment: Text.AlignVCenter

            // The combo box speaks for its text.
            Accessible.ignored: !control.editable
            Accessible.name: control.Accessible.name

            background: Item {}
        }
    }

    background: Component {
        Item {
            // DECISION: with the plate it is as wide as what it holds, as
            // Apple's pop-up button is; 120 otherwise.
            implicitWidth: control.plated ? control.metrics.buttonMinWidth : 120
            implicitHeight: control.plated ? control.metrics.buttonHeight : control.metrics.fieldHeight

            PopUpPlate {
                objectName: "popUpPlate"
                anchors.fill: parent
                visible: control.plated
                look: control.look
                down: control.down || control.popup.visible
                hovered: control.hovered
                focusShown: control.visualFocus
                opacity: control.enabled ? 1 : 0.5
            }

            Bezel {
                anchors.fill: parent
                visible: !control.editable && !control.plated
                look: control.look
                radius: control.metrics.buttonRadius
                down: control.down
                borderless: control.flat
                focusShown: control.visualFocus
                opacity: control.enabled ? 1 : 0.5
            }

            FieldBezel {
                anchors.fill: parent
                visible: control.editable
                look: control.look
                radius: control.metrics.fieldRadius
                focusShown: control.activeFocus
                dimmed: !control.enabled
            }
        }
    }

    // The rows, under the combo box and as wide as it is, and no taller
    // than the window has room for between the margins: more rows than
    // that scroll.
    popup: Component {
        T.Popup {
            y: control.height + 2
            width: control.width
            implicitHeight: contentItem.implicitHeight + topPadding + bottomPadding
            topPadding: Aqua.menuInset
            bottomPadding: Aqua.menuInset
            topMargin: 6
            bottomMargin: 6
            // Not on any press outside it: a press on the combo box is the
            // combo box's to answer.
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

                    ScrollIndicator.vertical: ScrollIndicator {}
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
