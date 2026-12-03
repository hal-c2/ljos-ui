// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Pop-up buttons" (developer.apple.com/design/human-interface-guidelines/pop-up-buttons) and "Menus", and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A pop-up button: the current text and an up-down Chevron in the tint, in
// a 44-point target. Its popup is the menu look, with a Checkmark beside
// the current row.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS
import QtQuick.Controls.iOS.impl

T.ComboBox {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             Math.max(implicitContentHeight, implicitIndicatorHeight)
                             + topPadding + bottomPadding,
                             IOSStyle.minimumTarget)

    spacing: 6
    horizontalPadding: 8
    verticalPadding: 0
    // The text keeps clear of the indicator.
    rightPadding: horizontalPadding + (host.mirrored || !indicator ? 0 : indicator.width + spacing)
    leftPadding: horizontalPadding + (host.mirrored && indicator ? indicator.width + spacing : 0)

    delegate: ItemDelegate {
        id: row
        width: host.width
        implicitHeight: IOSStyle.rowHeight
        text: host.textAt(index)
        highlighted: host.highlightedIndex === index
        hoverEnabled: host.hoverEnabled
        readonly property bool current: host.currentIndex === index

        // DECISION: the delegate is an ItemDelegate with the Checkmark as
        // its indicator; the iOS ItemDelegate is another worker's.
        indicator: Checkmark {
            implicitWidth: 16
            implicitHeight: 16
            x: host.mirrored ? row.width - width - row.rightPadding : row.leftPadding
            y: row.topPadding + (row.availableHeight - height) / 2
            visible: row.current
            color: host.palette.accent
            lineWidth: 2
        }
    }

    indicator: Component {
        Chevron {
            implicitWidth: 10
            implicitHeight: 16
            x: host.mirrored ? host.leftPadding - width - host.spacing
                             : host.width - host.rightPadding + host.spacing
            y: host.topPadding + (host.availableHeight - height) / 2
            direction: "updown"
            color: host.palette.accent
            lineWidth: 2
            opacity: host.enabled ? 1 : IOSStyle.disabledOpacity
        }
    }

    contentItem: Component {
        Text {
            text: host.editable ? host.editText : host.displayText
            font.family: host.font.family
            font.pixelSize: IOSStyle.bodySize
            color: host.enabled ? host.palette.buttonText : IOSStyle.tertiaryLabel
            horizontalAlignment: host.mirrored ? Text.AlignLeft : Text.AlignRight
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            opacity: host.down ? IOSStyle.pressedOpacity : 1
            Behavior on opacity {
                NumberAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic }
            }
        }
    }

    // DECISION: no plate; a pop-up button is plain text, a ring for the keyboard.
    background: Component {
        Item {
            implicitWidth: 120
            implicitHeight: IOSStyle.minimumTarget
            FocusRing {
                shown: host.visualFocus
                tint: host.palette.accent
                cornerRadius: IOSStyle.buttonRadius
            }
        }
    }

    popup: Component {
        T.Popup {
            y: host.height + 4
            width: Math.max(host.width, IOSStyle.menuWidth)
            implicitHeight: contentItem.implicitHeight
            margins: 8
            padding: 0
            verticalPadding: 4
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent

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
                    model: host.delegateModel
                    currentIndex: host.highlightedIndex
                    highlightMoveDuration: 0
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
