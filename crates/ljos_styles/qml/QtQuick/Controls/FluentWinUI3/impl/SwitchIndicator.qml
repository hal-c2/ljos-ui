// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// a WinUI 3 toggle switch, a 40 x 20 px pill (learn.microsoft.com/windows/
// apps/design/controls/toggles, …/design/style/color).
//
// Off, the pill is ControlAltFillColorSecondary in a 1 px
// ControlStrongStrokeColorDefault edge and the knob TextFillColorSecondary;
// on, the pill is the accent and the knob TextOnAccentFillColorPrimary.
// The knob is 12 px at rest and 14 px under the pointer; held down it
// stretches to 17 x 14 px along the way it moves, from the end it rests
// at. It slides in WinUI's fast duration on the decelerate curve; with
// reduced motion it is at its end at once and only the colours fade.
import QtQuick
import QtQuick.Templates as T

Rectangle {
    id: track

    property T.AbstractButton control
    property var theme: Tokens.of(control ? control.palette : null)
    // Where the knob is, 0 off to 1 on, in the reading direction.
    property real position: control.visualPosition !== undefined ? control.visualPosition
                                                                 : (control.checked ? 1 : 0)
    readonly property bool pressed: control.down || control.pressed === true
    readonly property bool hovered: control.enabled && control.hovered
    readonly property bool on: control.checked

    implicitWidth: theme.switchWidth
    implicitHeight: theme.switchHeight
    radius: height / 2

    color: on ? (!control.enabled ? theme.accentDisabled
                 : pressed ? theme.accentTertiary : hovered ? theme.accentSecondary : theme.accentDefault)
              : (!control.enabled ? theme.controlAltFillDisabled
                 : pressed ? theme.controlAltFillQuarternary : hovered ? theme.controlAltFillTertiary
                 : theme.controlAltFillSecondary)
    border.width: on ? 0 : 1
    border.color: control.enabled ? theme.controlStrongStroke : theme.controlStrongStrokeDisabled

    Behavior on color {
        ColorAnimation { duration: track.theme.fasterDuration }
    }

    Rectangle {
        id: knob
        objectName: "knob"
        // The gap between the knob's end and the pill's when it is widest.
        readonly property real inset: 3
        readonly property real end: track.height / 2
        width: !track.control.enabled ? track.theme.knobSize
             : track.pressed ? track.theme.knobPressedWidth
             : track.hovered ? track.theme.knobHoverSize : track.theme.knobSize
        height: !track.control.enabled ? track.theme.knobSize
              : track.pressed ? track.theme.knobPressedHeight
              : track.hovered ? track.theme.knobHoverSize : track.theme.knobSize
        // Centred on the half circle at each end, but never nearer the
        // pill's edge than the inset: so a stretched knob grows from the
        // end it rests at toward the other.
        readonly property real offX: Math.max(inset, end - width / 2)
        readonly property real onX: Math.min(track.width - end - width / 2, track.width - inset - width)
        x: offX + track.position * (onX - offX)
        y: (track.height - height) / 2
        radius: height / 2
        color: track.on ? (track.control.enabled ? track.theme.textOnAccentPrimary : track.theme.textOnAccentDisabled)
                        : (track.control.enabled ? track.theme.textSecondary : track.theme.textDisabled)

        Behavior on x {
            enabled: !track.pressed
            NumberAnimation { duration: track.theme.reducedMotion ? 0 : track.theme.fastDuration
                              easing.type: Easing.BezierSpline; easing.bezierCurve: track.theme.decelerate }
        }
        Behavior on width {
            NumberAnimation { duration: track.theme.reducedMotion ? 0 : track.theme.fasterDuration }
        }
        Behavior on height {
            NumberAnimation { duration: track.theme.reducedMotion ? 0 : track.theme.fasterDuration }
        }
        Behavior on color {
            ColorAnimation { duration: track.theme.fasterDuration }
        }
    }
}
