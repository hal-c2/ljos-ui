// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its light and dark
// screenshots) and Apple's Human Interface Guidelines ("Buttons": push
// buttons, the default button, toolbar items; "Focus and selection").
//
// A push button is a small rounded plate, 21 points high at the regular
// size. A highlighted button is the window's default button, filled with
// the accent (palette.accent); a checked one is filled too. A flat button,
// the toolbar item's shape, has no plate of its own until it is held
// down, checked or highlighted; its focus ring shows without one. Icons
// are named with `icon.name`: in a window on macOS that is an SF Symbol,
// as on Qt's cocoa platform; elsewhere a name shows nothing and
// `icon.source` is shown instead when given (as in every style).
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.macOS.impl
import QtQuick.Templates as T
import Ljos.Controls.LiquidGlass

T.Button {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    // macOS 26's measures while Liquid Glass is on (Aqua.glassMetrics).
    readonly property var metrics: look.glass ? Aqua.glassMetrics(Aqua.regular) : Aqua.metrics(Aqua.regular)
    readonly property bool filled: control.checked || control.highlighted
    // How far the glass draws its edge past the box (Aqua.glassMetrics'
    // `buttonOutset`), while the plate is glass.
    readonly property real glassOutset: look.glass && (!flat || filled) ? metrics.buttonOutset : 0

    // A short label is widened to "Aa"'s width at the size
    // (Aqua.glassMetrics' `buttonLabelMinWidth`); the plate's own minimum
    // stays its height.
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding,
                            text.length > 0 ? metrics.buttonLabelMinWidth : 0)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 6
    // The measured padding is from the glass's edge, `glassOutset` past
    // the box.
    horizontalPadding: metrics.buttonPadding - glassOutset
    // A line of text fits in the plate's height.
    verticalPadding: Math.max(0, padding - 4)
    spacing: 6

    icon.width: metrics.iconSize
    icon.height: metrics.iconSize

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            text: control.text
            font: control.font
            color: !control.enabled ? control.look.disabledControlText
                 : control.filled ? control.look.accentText
                 : !control.flat || control.down ? control.look.controlText
                 : control.look.label
        }
    }

    background: Component {
        Rectangle {
            id: plate
            // A flat button has a plate only while held down, checked or
            // highlighted; its focus ring shows without one, on the window.
            readonly property bool shown: !control.flat || control.down || control.filled
            // Liquid Glass (macOS 26; docs/research/liquid-glass.md §5): the
            // plate is glass instead, a flat button's stays bare.
            readonly property bool glassy: control.look.glass && (!control.flat || control.filled)
            // The focus ring by name, so what reads it does not depend on
            // where it sits among the plate's layers.
            readonly property Item ring: focusRing
            implicitWidth: control.metrics.buttonMinWidth
            implicitHeight: control.metrics.buttonHeight
            radius: control.metrics.buttonRadius
            visible: shown || control.visualFocus
            color: !shown || glassy ? "transparent"
                 : control.filled ? (control.down ? control.look.accentPressed : control.look.accent)
                 : control.flat ? control.look.quaternaryLabel
                 : control.down ? control.look.controlPressed : control.look.control
            border.width: shown && !glassy && !control.filled && !control.flat ? 0.5 : 0
            border.color: control.look.bezelStroke
            opacity: control.enabled ? 1 : 0.5

            // The soft shadow a point below an unfilled plate.
            Rectangle {
                z: -1
                y: 0.5
                width: parent.width
                height: parent.height
                radius: parent.radius
                color: control.look.bezelShadow
                visible: plate.shown && !control.flat && !plate.glassy
            }

            Glass {
                x: -control.glassOutset
                y: -control.glassOutset
                width: parent.width + 2 * control.glassOutset
                height: parent.height + 2 * control.glassOutset
                visible: plate.glassy
                size: LiquidGlass.small
                // Apple's macOS glass keeps the window's appearance.
                adaptsToContent: false
                schemeDark: control.look.dark
                highContrast: control.look.glassContrast
                borders: control.look.glassBorders
                reducedMotion: Aqua.reducedMotion
                glassLook: control.look.glassLook
                prominent: control.filled
                // Only a filled button is the accent; Glass lays any
                // other tint over the material.
                tint: control.filled ? control.look.accent : "transparent"
                interactive: true
                pressed: control.down
                pressX: control.pressX + control.glassOutset
                pressY: control.pressY + control.glassOutset
                radius: plate.radius + control.glassOutset
            }

            FocusRing {
                id: focusRing
                shapeRadius: plate.radius
                ringColor: control.look.keyboardFocusIndicator
                shown: control.visualFocus
            }
        }
    }
}
