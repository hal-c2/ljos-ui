// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' SplitButton drawn after Apple's Human Interface Guidelines, "Pull-down buttons" (developer.apple.com/design/human-interface-guidelines/pull-down-buttons).
//
// A split button, an action and a menu of its other options in one tinted
// plate cut by a hairline. The action's half says `clicked`; the narrow
// half, with a chevron down, opens `menu` below it where there is one,
// and says `menuRequested` either way. `compact` leaves the action its
// icon alone, still named by `text`.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.Control {
    id: control

    property string text: ""
    property string iconName: ""
    property bool compact: false
    property bool actionEnabled: true
    property bool menuEnabled: true
    property T.Popup menu: null
    // What a reader says for the chevron, which has no text of its own.
    // DECISION: qsTr as L's, so the two styles' strings are one.
    property string menuName: text.length > 0 ? qsTr("More %1 options").arg(text)
                                              : qsTr("More options")

    signal clicked()
    signal menuRequested()

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The plate is 34 points in a 44-point target; the halves are targets.
    topInset: (IOSTheme.minimumTarget - IOSTheme.controlHeight) / 2
    bottomInset: topInset
    padding: 0
    opacity: enabled ? 1 : IOSTheme.disabledOpacity

    function openMenu() {
        if (menu) {
            // The popup that opens here, so a menu given later does not move
            // this one or leave it bound to nothing.
            const popup = menu
            popup.parent = control
            // Under the chevron's end, and kept there as the button's width
            // changes. A popover places itself by its edge.
            if (popup.side === undefined) {
                popup.x = Qt.binding(() => control.mirrored ? 0 : control.width - popup.width)
                popup.y = Qt.binding(() => control.height + IOSTheme.spacingSmall)
            }
            popup.open()
        }
        control.menuRequested()
    }

    contentItem: Component {
        Item {
            implicitWidth: action.implicitWidth + 1 + more.implicitWidth
            implicitHeight: IOSTheme.minimumTarget

            // Each half is a plain button of the style, so each is reached
            // by the keys and fades under a press.
            Button {
                id: action
                objectName: "action"
                x: control.mirrored ? parent.width - width : 0
                width: parent.width - 1 - more.width
                height: parent.height
                subtle: true
                text: control.compact ? "" : control.text
                iconName: control.iconName
                font: control.font
                enabled: control.actionEnabled
                Accessible.name: control.text
                onClicked: control.clicked()
            }

            Rectangle {
                objectName: "seam"
                x: control.mirrored ? more.width : action.width
                y: IOSTheme.spacing
                width: 1
                height: parent.height - 2 * IOSTheme.spacing
                color: IOSTheme.alpha(IOSTheme.tint, 0.4)
            }

            Button {
                id: more
                objectName: "more"
                x: control.mirrored ? 0 : parent.width - width
                implicitWidth: IOSTheme.minimumTarget - IOSTheme.spacing
                height: parent.height
                padding: 0
                leftPadding: 0
                rightPadding: 0
                subtle: true
                enabled: control.menuEnabled
                Accessible.name: control.menuName
                onClicked: control.openMenu()
                contentItem: Component {
                    Item {
                        implicitWidth: chevron.implicitWidth
                        implicitHeight: chevron.implicitHeight
                        Chevron {
                            id: chevron
                            anchors.centerIn: parent
                            direction: "down"
                            color: more.ink
                            lineWidth: 2
                        }
                    }
                }
            }
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: IOSTheme.controlHeight * 2
            implicitHeight: IOSTheme.controlHeight
            radius: IOSTheme.radius
            color: IOSTheme.tintedFill
        }
    }
}
