// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of Dial on doc.qt.io, and Apple's
// Human Interface Guidelines ("Sliders" (circular sliders), "Focus and selection").
//
// A 32-point round bezel, like a push button's plate, with a small accent
// dot near its rim at the angle of the value.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Dial {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property var metrics: Aqua.metrics(Aqua.regular)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    background: Component {
        Bezel {
            implicitWidth: control.metrics.spinner
            implicitHeight: control.metrics.spinner
            // As large as the dial is square, in the middle of it.
            width: Math.min(control.width, control.height)
            height: width
            x: control.width / 2 - width / 2
            y: control.height / 2 - height / 2
            look: control.look
            radius: width / 2
            glass: false
            down: control.pressed
            focusShown: control.visualFocus
            opacity: control.enabled ? 1 : 0.5
        }
    }

    // The marker: a 3 by 6 dot turned to the angle.
    handle: Component {
        Rectangle {
            readonly property real reach: Math.min(control.width, control.height) / 2 - 4 - height / 2
            readonly property real turn: control.angle * Math.PI / 180

            x: control.width / 2 + Math.sin(turn) * reach - width / 2
            y: control.height / 2 - Math.cos(turn) * reach - height / 2
            implicitWidth: 3
            implicitHeight: 6
            radius: width / 2
            rotation: control.angle
            color: control.look.accent
            opacity: control.enabled ? 1 : 0.5
        }
    }
}
