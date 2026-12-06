// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// a WinUI 3 check box's box, 20 x 20 px with the 4 px control radius
// (learn.microsoft.com/windows/apps/design/controls/checkbox, …/design/
// style/color). Unchecked it is ControlAltFillColorSecondary in a 1 px
// ControlStrongStrokeColorDefault edge, Tertiary under the pointer and
// Quarternary held down; checked or partly checked it is filled with the
// accent (AccentFillColorDefault, Secondary under the pointer, Tertiary
// held down) and the mark is TextOnAccentFillColorPrimary.
import QtQuick
import QtQuick.Shapes
import QtQuick.Templates as T

Rectangle {
    id: box

    property T.AbstractButton control
    property var theme: Tokens.of(control ? control.palette : null)
    // A check box's state; anything else that checks says only whether.
    property int checkState: control.checked ? Qt.Checked : Qt.Unchecked
    readonly property bool on: checkState !== Qt.Unchecked
    readonly property bool pressed: control.down
    readonly property bool hovered: control.enabled && control.hovered
    readonly property color mark: control.enabled ? theme.textOnAccentPrimary : theme.textOnAccentDisabled

    implicitWidth: theme.checkSize
    implicitHeight: theme.checkSize
    radius: theme.controlCornerRadius

    color: on ? (!control.enabled ? theme.accentDisabled
                 : pressed ? theme.accentTertiary : hovered ? theme.accentSecondary : theme.accentDefault)
              : (!control.enabled ? theme.controlAltFillDisabled
                 : pressed ? theme.controlAltFillQuarternary : hovered ? theme.controlAltFillTertiary
                 : theme.controlAltFillSecondary)
    border.width: on ? 0 : 1
    border.color: control.enabled ? theme.controlStrongStroke : theme.controlStrongStrokeDisabled

    Behavior on color {
        ColorAnimation { duration: box.theme.fasterDuration }
    }

    // The check mark, a short stroke down and a long one up.
    Shape {
        width: 20
        height: 20
        x: (parent.width - width) / 2
        y: (parent.height - height) / 2
        visible: box.checkState === Qt.Checked
        ShapePath {
            strokeColor: box.mark
            strokeWidth: 1.5
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: "M 5.5 10.5 L 8.5 13.5 L 14.5 7" }
        }
    }

    // Partly checked: a short dash in the middle.
    Rectangle {
        x: (parent.width - width) / 2
        y: (parent.height - height) / 2
        width: 8
        height: 1.5
        radius: 0.75
        color: box.mark
        visible: box.checkState === Qt.PartiallyChecked
    }
}
