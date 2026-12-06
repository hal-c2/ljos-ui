// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// a WinUI 3 text box's plate (learn.microsoft.com/windows/apps/design/
// controls/text-box, …/design/style/color), 32 px tall with the 4 px
// control radius. At rest ControlFillColorDefault, under the pointer
// Secondary, with the keyboard ControlFillColorInputActive, not enabled
// Disabled; a 1 px ControlStrokeColorDefault outline whose bottom edge is
// ControlStrongStrokeColorDefault, and while it has the keyboard a 2 px
// AccentFillColorDefault one: the accent underline of a focused field.
import QtQuick

Rectangle {
    id: plate

    property Item control
    property var theme: Tokens.of(control ? control.palette : null)
    readonly property bool focused: control.activeFocus
    readonly property bool hovered: control.enabled && control.hovered

    implicitWidth: 160
    implicitHeight: theme.controlHeight
    radius: theme.controlCornerRadius
    color: !control.enabled ? theme.controlFillDisabled
         : focused ? theme.controlFillInputActive
         : hovered ? theme.controlFillSecondary : theme.controlFill
    border.width: 1
    border.color: theme.controlStroke

    Behavior on color {
        ColorAnimation { duration: plate.theme.fasterDuration }
    }

    BottomStroke {
        objectName: "underline"
        radius: plate.radius
        thickness: plate.focused ? 2 : 1
        color: !plate.control.enabled ? plate.theme.controlStroke
             : plate.focused ? plate.theme.accentDefault : plate.theme.controlStrongStroke
    }
}
