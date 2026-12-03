// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-button.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// button specs (https://m3.material.io/components/buttons/specs), with the
// numbers features/controls/material-metrics.feature and
// material-press.feature measured on qml6.
//
// A flat button is M3's text button (no container, an accent label), a
// highlighted one the filled button (accent fill, on-accent label); any
// other takes Qt's buttonColor() fill and a shadow of 1 dp (3 dp while
// hovered or held).
// DECISION: the press layer is the measured one (#10000000 over the fill,
// in over 100 ms, out within a second), not StateLayer's 0.10 plus a
// Ripple: material-press.feature reads the pixel it leaves (#c9caca). The
// StateLayer draws only a key's focus: no hover either, which the
// feature's resting pointer would see.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Design

T.Button {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The partial's insets, kept: a 40 high fill in a 52 high button.
    topInset: 6
    bottomInset: 6
    topPadding: 14
    bottomPadding: 14
    // Less on the side of an icon, which has room of its own; less again when
    // flat, with no edge for the text to keep clear of.
    readonly property bool __hasIcon: icon.name !== "" || String(icon.source) !== ""
    leftPadding: flat ? 12 : __hasIcon ? 16 : 24
    rightPadding: flat ? (__hasIcon && text !== "" ? 16 : 12) : text !== "" ? 24 : 16
    spacing: 8

    icon.width: 18
    icon.height: 18

    // The label: accent when flat, on the accent when highlighted, the
    // hint colour when disabled.
    readonly property color __ink: !enabled ? control.Material.hintTextColor
        : highlighted && !flat ? M3.on(control.Material.accent)
        : flat ? control.Material.accent
        : control.Material.foreground

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            text: control.text
            font: control.font
            color: control.__ink
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 64
            implicitHeight: control.Material.buttonHeight
            radius: M3.radiusOr(control.Material.roundedScale, 255, height)
            color: control.Material.buttonColor(
                control.Material.theme,
                control.Material.background,
                control.Material.accent,
                control.enabled,
                control.flat,
                control.highlighted,
                control.checked
            )
            border.color: control.palette.highlight
            border.width: control.visualFocus ? 2 : 0

            // The shadow that lifts it off the page.
            ElevationShadow {
                z: -1
                width: parent.width
                height: parent.height
                radius: parent.radius
                dark: control.Material.theme === Material.Dark
                elevation: control.flat || !control.enabled ? 0
                           : control.down || control.hovered ? 3 : 1
            }

            // A key's focus. No hover layer: Qt 6.11's button shows none
            // under a pointer that rests on it after a press
            // (features/controls/material-press.feature reads the fill).
            StateLayer {
                width: parent.width
                height: parent.height
                radius: parent.radius
                ink: control.highlighted && !control.flat ? M3.on(control.Material.accent)
                     : control.flat ? control.Material.accent : control.Material.foreground
                focused: control.enabled && control.visualFocus
            }

            // The layer a press lays over it, of the theme's text colour:
            // it comes in over a tenth of a second and fades out slower.
            Rectangle {
                id: pressLayer
                width: parent.width; height: parent.height
                radius: parent.radius
                color: control.Material.theme === Material.Dark ? "#1fffffff" : "#10000000"
                opacity: control.down ? 1 : 0
                Behavior on opacity {
                    NumberAnimation { duration: control.down ? M3.short2 : M3.medium4 }
                }
            }
        }
    }
}
