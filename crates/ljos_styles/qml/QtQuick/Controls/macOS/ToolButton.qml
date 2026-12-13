// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of this control) and Apple's Human Interface Guidelines
// ("Toolbars"; "Buttons": toolbar items). The look is the spec in impl/README.md.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.macOS.impl
import QtQuick.Templates as T

T.ToolButton {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    // macOS 26's measures while Liquid Glass is on (Aqua.glassMetrics).
    readonly property var metrics: look.glass ? Aqua.glassMetrics(Aqua.regular) : Aqua.metrics(Aqua.regular)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // With Liquid Glass on, an item with text has its own glass, whose edge
    // is drawn `glassOutset` past the box, and a glass button's padding
    // from that edge, 12 at the regular size (measured on macOS 27).
    readonly property bool ownGlass: display !== IconLabel.IconOnly && text.length > 0
    readonly property real glassOutset: look.glass && ownGlass ? metrics.buttonOutset : 0
    horizontalPadding: look.glass && text.length > 0 ? metrics.buttonPadding - glassOutset : 6
    verticalPadding: 4
    spacing: 6

    icon.width: metrics.iconSize
    icon.height: metrics.iconSize

    // Icons are secondary; a checked item is in the accent.
    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            text: control.text
            font: control.font
            color: !control.enabled ? control.look.disabledControlText
                 : control.checked ? control.look.accent
                 : control.display === IconLabel.IconOnly ? control.look.secondaryLabel
                 : control.look.label
        }
    }

    // No plate until the pointer is over it, it is held down or checked.
    background: Component {
        Item {
            implicitWidth: 28
            implicitHeight: 24

            Rectangle {
                width: parent.width
                height: parent.height
                radius: 5
                color: control.look.quaternaryLabel
                visible: (control.hovered || control.checked) && !control.down && control.enabled
                         && !control.look.glass
            }

            // DECISION: with Liquid Glass on, a toolbar item is always on
            // glass (docs/research/liquid-glass.md §6): icon items share
            // their toolbar's, an item with text has its own. An icon
            // item's glass is a capsule, so the run it joins is one.
            Bezel {
                width: parent.width
                height: parent.height
                look: control.look
                radius: 5
                capsule: !control.ownGlass
                borderless: !control.look.glass
                ownGlass: control.ownGlass
                outset: control.glassOutset
                pressX: control.pressX
                pressY: control.pressY
                down: control.down
                hovered: control.hovered
                focusShown: control.visualFocus
            }

            // On the glass it shares, an icon item shows the pointer and a
            // press on a plate of its own, as macOS 26's toolbar items do.
            // Measured on macOS 27 (a title bar's NSToolbar group, 36 high):
            // the pressed plate is a capsule 4 in from the glass's top and
            // bottom and 2.5 from the item's sides, the label's colour at
            // 10 % in light and dark, quaternaryLabel. Here the insets are
            // scaled to the 24-high item and kept on device pixels at 2x.
            Rectangle {
                objectName: "itemPlate"
                x: 1.5
                y: 2.5
                width: parent.width - 3
                height: parent.height - 5
                radius: height / 2
                color: control.look.quaternaryLabel
                visible: control.look.glass && !control.ownGlass && control.enabled
                         && (control.hovered || control.checked || control.down)
            }
        }
    }
}
