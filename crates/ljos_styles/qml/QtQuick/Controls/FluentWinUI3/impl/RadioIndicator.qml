// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// a WinUI 3 radio button's circle, 20 px across (learn.microsoft.com/
// windows/apps/design/controls/radio-button, …/design/style/color).
// Unchecked it is ControlAltFillColorSecondary in a 1 px
// ControlStrongStrokeColorDefault ring; checked it is filled with the
// accent and holds a dot in TextOnAccentFillColorPrimary, 12 px at rest,
// 14 px under the pointer and 10 px held down, growing and shrinking in
// WinUI's fast duration (none with reduced motion).
import QtQuick
import QtQuick.Templates as T

Rectangle {
    id: ring

    property T.AbstractButton control
    property var theme: Tokens.of(control ? control.palette : null)
    readonly property bool pressed: control.down
    readonly property bool hovered: control.enabled && control.hovered
    readonly property bool on: control.checked

    implicitWidth: theme.checkSize
    implicitHeight: theme.checkSize
    radius: width / 2

    color: on ? (!control.enabled ? theme.accentDisabled
                 : pressed ? theme.accentTertiary : hovered ? theme.accentSecondary : theme.accentDefault)
              : (!control.enabled ? theme.controlAltFillDisabled
                 : pressed ? theme.controlAltFillQuarternary : hovered ? theme.controlAltFillTertiary
                 : theme.controlAltFillSecondary)
    border.width: on ? 0 : 1
    border.color: control.enabled ? theme.controlStrongStroke : theme.controlStrongStrokeDisabled

    Behavior on color {
        ColorAnimation { duration: ring.theme.fasterDuration }
    }

    Rectangle {
        objectName: "dot"
        property real size: !ring.control.enabled ? ring.theme.radioDot
                                   : ring.pressed ? ring.theme.radioDotPressed
                                   : ring.hovered ? ring.theme.radioDotHover : ring.theme.radioDot
        width: size
        height: size
        x: (ring.width - width) / 2
        y: (ring.height - height) / 2
        radius: width / 2
        color: ring.control.enabled ? ring.theme.textOnAccentPrimary : ring.theme.textOnAccentDisabled
        border.width: 1
        border.color: ring.theme.controlStrokeOnAccentDefault
        visible: ring.on

        Behavior on size {
            NumberAnimation { duration: ring.theme.reducedMotion ? 0 : ring.theme.fastDuration
                              easing.type: Easing.BezierSpline; easing.bezierCurve: ring.theme.decelerate }
        }
    }
}
