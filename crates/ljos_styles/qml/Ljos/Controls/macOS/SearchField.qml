// Ljos.Controls.macOS (docs/DIALECT.md §4.16): Ljos.Controls' SearchField
// drawn as the macOS search field. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Search fields", "Menus", "Focus and selection"):
// a rounded field with a magnifying glass at its start in the secondary
// label colour and, while there is text, a filled clear circle at its end;
// its suggestions are a menu, rows 22 high, the highlighted one on the
// accent with `accentText`, fading in and out.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl

T.SearchField {
    id: control

    // Shown while the field is empty.
    property string placeholderText: ""

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The glass has the start and the clear circle the end, which
    // mirroring swaps.
    readonly property real buttonSpace: MacOSTheme.spacingSmall + MacOSTheme.iconSizeSmall + MacOSTheme.spacingSmall
    padding: 0
    leftPadding: buttonSpace
    rightPadding: buttonSpace
    hoverEnabled: true
    font.pixelSize: MacOSTheme.fontSize

    delegate: T.ItemDelegate {
        id: row
        objectName: "row" + index
        width: ListView.view ? ListView.view.width : control.width
        implicitHeight: MacOSTheme.metrics.buttonHeight + 1
        text: control.textRole ? model[control.textRole] : modelData
        highlighted: control.highlightedIndex === index
        hoverEnabled: control.hoverEnabled
        padding: 0
        leftPadding: MacOSTheme.spacing
        rightPadding: MacOSTheme.spacing
        font: control.font

        contentItem: Component {
            Text {
                objectName: "rowLabel"
                text: row.text
                font: row.font
                color: row.highlighted ? MacOSTheme.accentText : MacOSTheme.label
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }

        background: Component {
            Rectangle {
                radius: MacOSTheme.metrics.buttonRadius - 2
                color: row.highlighted ? MacOSTheme.accent : "transparent"
            }
        }
    }

    searchIndicator.indicator: Component {
        Item {
            implicitWidth: control.buttonSpace
            implicitHeight: MacOSTheme.metrics.fieldHeight
            x: control.mirrored ? control.width - width : 0
            y: (control.height - height) / 2

            Icon {
                objectName: "lens"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                name: "search"
                size: MacOSTheme.iconSizeSmall
                color: control.enabled ? MacOSTheme.secondaryLabel : MacOSTheme.disabledControlText
            }
        }
    }

    clearIndicator.indicator: Component {
        Item {
            implicitWidth: control.buttonSpace
            implicitHeight: MacOSTheme.metrics.fieldHeight
            x: control.mirrored ? 0 : control.width - width
            y: (control.height - height) / 2
            visible: control.text.length > 0

            Icon {
                objectName: "clear"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                name: "circle-x"
                size: MacOSTheme.iconSizeSmall
                color: control.clearIndicator.pressed ? MacOSTheme.secondaryLabel : MacOSTheme.tertiaryLabel
            }
        }
    }

    contentItem: Component {
        TextField {
            text: control.text
            placeholderText: control.placeholderText
            padding: 0
            background: null
            opacity: 1
            font: control.font
            horizontalAlignment: control.mirrored ? TextInput.AlignRight : TextInput.AlignLeft

            Accessible.searchEdit: true
            Accessible.name: control.Accessible.name
        }
    }

    background: Component {
        FieldBezel {
            implicitWidth: 200
            implicitHeight: MacOSTheme.metrics.fieldHeight
            look: MacOSTheme
            // HIG "Search fields": the field's ends are round.
            radius: height / 2
            focusShown: control.activeFocus
            dimmed: !control.enabled
        }
    }

    popup: Component {
        T.Popup {
            y: control.height + MacOSTheme.spacingSmall
            width: Math.max(control.width, 160)
            implicitHeight: Math.min(320, contentItem.implicitHeight + topPadding + bottomPadding)
            padding: Aqua.menuInset
            // A press on the field is the field's to answer.
            closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent

            enter: PopupEnter {}
            exit: PopupExit {}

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
                    look: MacOSTheme
                    menu: true
                }
            }
        }
    }
}
