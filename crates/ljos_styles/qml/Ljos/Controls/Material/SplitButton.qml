// Ljós's dialect in Material 3: the API and menu behaviour of
// crates/ljos_controls/qml/Ljos/Controls/SplitButton.qml, drawn as M3's
// split button. Sources: m3.material.io/components/split-button/specs
// (two segments 2 px apart, outer corners full, inner corners extra
// small, a trailing chevron segment), buttons/specs for the tonal fill.
//
// DECISION: Ljos.Controls's SplitButton has no roles, so both segments are
// the tonal button (secondaryContainer / onSecondaryContainer). Each
// segment is a Button of this style (keys, ring, ripple, states) whose
// background is replaced by one with per-corner radii.
import QtQuick
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Controls.Material.impl

T.Control {
    id: control

    property string text: ""
    property string iconName: ""
    property bool compact: false
    property bool actionEnabled: true
    property bool menuEnabled: true
    property T.Popup menu: null
    // What a reader says for the chevron, which has no text of its own.
    property string menuName: text.length > 0 ? qsTr("More %1 options").arg(text)
                                              : qsTr("More options")

    signal clicked()
    signal menuRequested()

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0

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
                popup.y = Qt.binding(() => control.height + MaterialTheme.spacingSmall)
            }
            popup.open()
        }
        control.menuRequested()
    }

    contentItem: Component {
        Item {
            readonly property real gap: 2
            implicitWidth: action.implicitWidth + gap + more.implicitWidth
            implicitHeight: MaterialTheme.buttonHeight

            Button {
                id: action
                objectName: "action"
                x: control.mirrored ? parent.width - width : 0
                implicitHeight: MaterialTheme.buttonHeight
                // All the chevron leaves, so a split button made wider is
                // all action up to the seam.
                width: parent.width - parent.gap - more.width
                height: parent.height
                text: control.compact ? "" : control.text
                iconName: control.iconName
                font: control.font
                enabled: control.actionEnabled
                leftPadding: 16
                rightPadding: control.compact ? 16 : 12
                Accessible.name: control.text
                onClicked: control.clicked()

                // Full on the outer side, extra small on the seam's.
                background: Component {
                    Item {
                        id: bg
                        implicitWidth: MaterialTheme.buttonHeight
                        implicitHeight: MaterialTheme.buttonHeight
                        Rectangle {
                            id: surface
                            width: bg.width
                            height: bg.height
                            topLeftRadius: control.mirrored ? MaterialTheme.shapeExtraSmall : height / 2
                            bottomLeftRadius: topLeftRadius
                            topRightRadius: control.mirrored ? height / 2 : MaterialTheme.shapeExtraSmall
                            bottomRightRadius: topRightRadius
                            color: action.enabled ? action.fill
                                   : MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContainerOpacity)
                        }
                        StateLayer {
                            width: bg.width
                            height: bg.height
                            topLeftRadius: surface.topLeftRadius
                            bottomLeftRadius: surface.bottomLeftRadius
                            topRightRadius: surface.topRightRadius
                            bottomRightRadius: surface.bottomRightRadius
                            ink: action.roleInk
                            hovered: action.hovered && action.enabled
                            focused: action.visualFocus
                            pressed: action.down
                        }
                        Ripple {
                            width: bg.width
                            height: bg.height
                            clipRadius: MaterialTheme.shapeExtraSmall
                            ink: action.roleInk
                            pressed: action.down
                            pressX: action.pressX
                            pressY: action.pressY
                        }
                        FocusRing {
                            target: surface
                            targetRadius: surface.height / 2
                            shown: action.visualFocus
                        }
                    }
                }
            }

            Button {
                id: more
                objectName: "more"
                x: control.mirrored ? 0 : parent.width - width
                implicitWidth: MaterialTheme.buttonHeight + 8
                implicitHeight: MaterialTheme.buttonHeight
                height: parent.height
                padding: (implicitWidth - MaterialTheme.iconSize) / 2
                leftPadding: padding
                rightPadding: padding
                iconName: "chevron-down"
                iconSize: MaterialTheme.iconSize
                enabled: control.menuEnabled
                Accessible.name: control.menuName
                onClicked: control.openMenu()

                background: Component {
                    Item {
                        id: bg
                        implicitWidth: MaterialTheme.buttonHeight + 8
                        implicitHeight: MaterialTheme.buttonHeight
                        Rectangle {
                            id: surface
                            width: bg.width
                            height: bg.height
                            topLeftRadius: control.mirrored ? height / 2 : MaterialTheme.shapeExtraSmall
                            bottomLeftRadius: topLeftRadius
                            topRightRadius: control.mirrored ? MaterialTheme.shapeExtraSmall : height / 2
                            bottomRightRadius: topRightRadius
                            color: more.enabled ? more.fill
                                   : MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContainerOpacity)
                        }
                        StateLayer {
                            width: bg.width
                            height: bg.height
                            topLeftRadius: surface.topLeftRadius
                            bottomLeftRadius: surface.bottomLeftRadius
                            topRightRadius: surface.topRightRadius
                            bottomRightRadius: surface.bottomRightRadius
                            ink: more.roleInk
                            hovered: more.hovered && more.enabled
                            focused: more.visualFocus
                            pressed: more.down
                        }
                        Ripple {
                            width: bg.width
                            height: bg.height
                            clipRadius: MaterialTheme.shapeExtraSmall
                            ink: more.roleInk
                            pressed: more.down
                            pressX: more.pressX
                            pressY: more.pressY
                        }
                        FocusRing {
                            target: surface
                            targetRadius: surface.height / 2
                            shown: more.visualFocus
                        }
                    }
                }
            }
        }
    }

    // The segments draw themselves; the 2 px between them shows the
    // surface behind.
    background: null
}
