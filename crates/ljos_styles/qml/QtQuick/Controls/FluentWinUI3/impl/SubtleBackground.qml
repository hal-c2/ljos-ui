// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// the plate of a row in a WinUI 3 list, menu or navigation view, no plate
// at rest, SubtleFillColorSecondary under the pointer or highlighted,
// Tertiary held down, with the 3 x 16 px accent pill at its start when it
// is the selected one (learn.microsoft.com/windows/apps/design/controls/
// listview-and-gridview, …/controls/menus, …/controls/navigationview;
// …/design/style/color).
import QtQuick
import QtQuick.Templates as T

Rectangle {
    id: plate

    property T.Control control
    property var theme: Tokens.of(control ? control.palette : null)
    property bool pressed: control.down === true || control.pressed === true
    property bool hovered: control.enabled && control.hovered
    property bool highlighted: false
    // The current, chosen one: a plate at rest and the accent pill.
    property bool selected: false
    property bool showPill: selected
    property bool mirrored: control.mirrored

    implicitHeight: theme.controlHeight + 4
    radius: theme.controlCornerRadius
    color: !control.enabled ? "transparent"
         : pressed ? theme.subtleFillTertiary
         : hovered || highlighted || selected ? theme.subtleFillSecondary
         : "transparent"

    Behavior on color {
        ColorAnimation { duration: plate.theme.fasterDuration }
    }

    Rectangle {
        objectName: "selectionPill"
        x: plate.mirrored ? plate.width - width : 0
        y: (plate.height - height) / 2
        width: 3
        // Shorter while held down, as WinUI's pill gives under a press.
        height: plate.pressed && !plate.theme.reducedMotion ? 10 : 16
        radius: 1.5
        color: plate.control.enabled ? plate.theme.accentDefault : plate.theme.accentDisabled
        visible: plate.showPill

        Behavior on height {
            NumberAnimation { duration: plate.theme.reducedMotion ? 0 : plate.theme.fastDuration
                              easing.type: Easing.BezierSpline; easing.bezierCurve: plate.theme.decelerate }
        }
    }
}
