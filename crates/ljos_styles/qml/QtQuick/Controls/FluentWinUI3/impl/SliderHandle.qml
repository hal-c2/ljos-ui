// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// a WinUI 3 slider's thumb (learn.microsoft.com/windows/apps/design/
// controls/slider, …/design/style/color), a 20 px circle in
// ControlSolidFillColorDefault with a 1 px ControlStrokeColorDefault edge,
// lifted by ControlStrokeColorSecondary along its bottom, holding an
// accent dot that is 12 px at rest, grows to 14 px under the pointer and
// shrinks to 10 px held down, in WinUI's fast duration (none with
// reduced motion).
import QtQuick
import QtQuick.Templates as T

Rectangle {
    id: thumb

    property T.Control control
    property var theme: Tokens.of(control ? control.palette : null)
    property bool pressed: false
    property bool hovered: control.enabled && control.hovered

    implicitWidth: theme.sliderThumb
    implicitHeight: theme.sliderThumb
    radius: width / 2
    color: theme.controlSolidFill
    border.width: 1
    border.color: theme.controlStroke

    BottomStroke {
        radius: thumb.radius
        reach: thumb.height / 2
        color: thumb.theme.controlStrokeSecondary
        visible: thumb.control.enabled
    }

    Rectangle {
        objectName: "dot"
        property real size: !thumb.control.enabled ? thumb.theme.sliderInner
                                   : thumb.pressed ? thumb.theme.sliderInnerPressed
                                   : thumb.hovered ? thumb.theme.sliderInnerHover : thumb.theme.sliderInner
        width: size
        height: size
        x: (thumb.width - width) / 2
        y: (thumb.height - height) / 2
        radius: width / 2
        color: !thumb.control.enabled ? thumb.theme.accentDisabled
             : thumb.pressed ? thumb.theme.accentTertiary
             : thumb.hovered ? thumb.theme.accentSecondary : thumb.theme.accentDefault

        Behavior on size {
            NumberAnimation { duration: thumb.theme.reducedMotion ? 0 : thumb.theme.fastDuration
                              easing.type: Easing.BezierSpline; easing.bezierCurve: thumb.theme.decelerate }
        }
        Behavior on color {
            ColorAnimation { duration: thumb.theme.fasterDuration }
        }
    }

    FocusFrame {
        control: thumb.control
        theme: thumb.theme
        radius: thumb.radius
    }
}
