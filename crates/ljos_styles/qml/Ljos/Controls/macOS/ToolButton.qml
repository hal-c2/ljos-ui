// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS toolbar button,
// the API of Ljos.Controls' ToolButton. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Toolbars", "Buttons": toolbar items; "Focus and
// selection"). Borderless: a plate in `quaternaryLabel` only while
// hovered, held, checked or highlighted; its icon 16 in `secondaryLabel`,
// the accent when checked.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl

T.ToolButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property color ink: !enabled ? control.MacOSLook.scheme.disabledControlText
                                 : control.MacOSLook.scheme.glass && highlighted ? control.MacOSLook.scheme.accentText
                                 : checked ? control.MacOSLook.scheme.accent
                                 : control.MacOSLook.scheme.secondaryLabel

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: control.MacOSLook.scheme.spacingSmall
    // With Liquid Glass on, a toolbar item with text is a glass button: its
    // own glass draws its edge `glassOutset` past the box, as a Button's
    // does, and its text is a glass button's padding from that edge, 12 at
    // the regular size (measured on macOS 27: Back, Forward and Share 24
    // high, their boxes 8 apart and their glass 7). An icon item shares its
    // toolbar's glass and keeps to its box.
    readonly property bool ownGlass: highlighted
                                     || (text.length > 0
                                         && (display !== T.AbstractButton.IconOnly || iconName.length === 0))
    readonly property real glassOutset: control.MacOSLook.scheme.glass && ownGlass ? control.MacOSLook.scheme.metrics.buttonOutset : 0
    leftPadding: control.MacOSLook.scheme.glass && text.length > 0 ? control.MacOSLook.scheme.metrics.buttonPadding - glassOutset : control.MacOSLook.scheme.spacing
    rightPadding: control.MacOSLook.scheme.glass && text.length > 0 ? control.MacOSLook.scheme.metrics.buttonPadding - glassOutset : control.MacOSLook.scheme.spacing
    spacing: control.MacOSLook.scheme.spacingSmall + 2
    hoverEnabled: true
    font.pixelSize: control.MacOSLook.scheme.fontSize

    icon.width: control.MacOSLook.scheme.iconSize
    icon.height: control.MacOSLook.scheme.iconSize
    icon.color: ink

    contentItem: Component {
        Item {
            readonly property bool glyphShown: control.iconName.length > 0
                                               && control.display !== T.AbstractButton.TextOnly
            readonly property bool textShown: control.text.length > 0
                                              && (control.display !== T.AbstractButton.IconOnly || !glyphShown)
            readonly property bool under: glyphShown && textShown
                                          && control.display === T.AbstractButton.TextUnderIcon
            readonly property real start: glyphShown && !under ? glyph.width + (textShown ? control.spacing : 0) : 0
            readonly property real textTop: under ? glyph.height + control.spacing : 0
            readonly property real stacked: textTop + label.implicitHeight
            implicitWidth: under ? Math.max(glyph.width, label.implicitWidth)
                                 : start + (textShown ? label.implicitWidth : 0)
            implicitHeight: under ? stacked
                                  : Math.max(textShown ? label.implicitHeight : 0, glyphShown ? glyph.height : 0)

            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.textShown && !parent.under ? (control.mirrored ? parent.width - width : 0)
                                                     : (parent.width - width) / 2
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: control.iconName
                color: control.ink
            }

            IconLabel {
                id: label
                objectName: "label"
                visible: parent.textShown || !parent.glyphShown
                x: control.mirrored ? 0 : parent.start
                y: parent.under ? (parent.height - parent.stacked) / 2 + parent.textTop : 0
                width: parent.width - parent.start
                height: parent.under ? implicitHeight : parent.height
                spacing: control.spacing
                mirrored: control.mirrored
                display: parent.glyphShown ? T.AbstractButton.TextOnly : control.display
                text: control.text
                font: control.font
                color: !control.enabled ? control.MacOSLook.scheme.disabledControlText
                     : control.MacOSLook.scheme.glass && control.highlighted ? control.MacOSLook.scheme.accentText
                     : control.MacOSLook.scheme.label
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: 28
            implicitHeight: 24
            opacity: control.enabled ? 1 : 0.5
            Rectangle {
                anchors.fill: parent
                radius: control.MacOSLook.scheme.metrics.buttonRadius
                color: control.MacOSLook.scheme.quaternaryLabel
                visible: (control.hovered || control.checked || control.highlighted
                          || control.down) && !control.MacOSLook.scheme.glass
            }
            // DECISION: with Liquid Glass on, a toolbar item is always on
            // glass (docs/research/liquid-glass.md §6): icon items share
            // their toolbar's, an item with text has its own, as does a
            // highlighted (prominent) one, tinted with the accent. An icon
            // item's glass is a capsule, so the run it joins is one.
            Bezel {
                anchors.fill: parent
                look: control.MacOSLook.scheme
                radius: control.MacOSLook.scheme.metrics.buttonRadius
                capsule: !control.ownGlass
                down: control.down
                borderless: !control.MacOSLook.scheme.glass
                filled: control.MacOSLook.scheme.glass && control.highlighted
                outset: control.glassOutset
                ownGlass: control.ownGlass
                pressX: control.pressX
                pressY: control.pressY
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
                anchors.fill: parent
                anchors.topMargin: 2.5
                anchors.bottomMargin: 2.5
                anchors.leftMargin: 1.5
                anchors.rightMargin: 1.5
                radius: height / 2
                color: control.MacOSLook.scheme.quaternaryLabel
                visible: control.MacOSLook.scheme.glass && !control.ownGlass && control.enabled
                         && (control.hovered || control.checked || control.down)
            }
        }
    }
}
