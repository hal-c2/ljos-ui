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

T.Button {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property var metrics: Aqua.metrics(Aqua.regular)
    readonly property bool filled: control.checked || control.highlighted

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 6
    horizontalPadding: metrics.buttonPadding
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
            implicitWidth: control.metrics.buttonMinWidth
            implicitHeight: control.metrics.buttonHeight
            radius: control.metrics.buttonRadius
            visible: shown || control.visualFocus
            color: !shown ? "transparent"
                 : control.filled ? (control.down ? control.look.accentPressed : control.look.accent)
                 : control.flat ? control.look.quaternaryLabel
                 : control.down ? control.look.controlPressed : control.look.control
            border.width: shown && !control.filled && !control.flat ? 0.5 : 0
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
                visible: plate.shown && !control.flat
            }

            FocusRing {
                shapeRadius: plate.radius
                ringColor: control.look.keyboardFocusIndicator
                shown: control.visualFocus
            }
        }
    }
}
