// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-roundbutton.html and Material
// 3's icon button and FAB specs (https://m3.material.io/components/icon-buttons/specs,
// https://m3.material.io/components/floating-action-button/specs), with the
// numbers features/controls/material-press.feature measured on qml6.
//
// DECISION: a round button is the 40 px icon button whatever it holds (a
// "+" is a text too); the FAB's 56 is what an author asks for with
// implicit sizes. Its fill is Qt's buttonColor(), shadow 1 dp (3 dp held).
// Its press layer comes in at once and leaves at once (the feature).
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

T.RoundButton {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    topInset: 6
    bottomInset: 6
    leftInset: 6
    rightInset: 6
    padding: 12
    spacing: 6

    icon.width: 24
    icon.height: 24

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
            implicitWidth: 40
            implicitHeight: 40
            radius: control.radius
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

            ElevationShadow {
                z: -1
                width: parent.width
                height: parent.height
                radius: parent.radius
                dark: control.Material.theme === Material.Dark
                elevation: control.flat || !control.enabled ? 0
                           : control.down || control.hovered ? 3 : 1
            }

            // A key's focus. No hover layer: Qt 6.11's round button shows
            // none under a pointer that rests on it after a press
            // (features/controls/material-press.feature reads the fill).
            StateLayer {
                width: parent.width
                height: parent.height
                radius: parent.radius
                ink: control.highlighted && !control.flat ? M3.on(control.Material.accent)
                     : control.flat ? control.Material.accent : control.Material.foreground
                focused: control.enabled && control.visualFocus
            }

            // The layer a press lays over it, there for as long as it is held.
            Rectangle {
                id: pressLayer
                width: parent.width; height: parent.height
                radius: parent.radius
                color: control.Material.theme === Material.Dark ? "#1fffffff" : "#10000000"
                visible: control.down
            }
        }
    }
}
