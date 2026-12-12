// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// the plate of a WinUI 3 button, from the Button page and the colour
// theme resources of Microsoft's public design documentation
// (learn.microsoft.com/windows/apps/design/controls/buttons,
// …/design/style/color, …/design/style/rounded-corner).
//
// Three kinds: the standard button (ControlFillColorDefault on a
// ControlStrokeColorDefault outline whose bottom edge is
// ControlStrokeColorSecondary), the accent button (AccentFillColorDefault,
// its bottom edge ControlStrokeColorOnAccentSecondary) and the subtle one
// (no plate until the pointer is over it, SubtleFillColorSecondary; held
// down, Tertiary). Hovered, a plate takes the Secondary fill, pressed the
// Tertiary one, and loses its lifted edge; not enabled, the Disabled one.
import QtQuick
import QtQuick.Templates as T

Rectangle {
    id: plate

    property T.Control control
    // The tokens it draws with: the control's palette's by default,
    // FluentTheme in Ljos.Controls.Fluent.
    property var theme: Tokens.of(control ? control.palette : null)
    property bool accent: false
    // An accent plate in another colour (Ljos.Controls.Fluent's destructive
    // button): rest, hover and press at full, 90 % and 80 % strength, as the
    // accent's Default, Secondary and Tertiary fills are.
    property color tint: "transparent"
    property bool subtle: false
    readonly property bool enabledNow: control.enabled
    property bool pressed: control.down === true || control.pressed === true
    property bool hovered: control.enabled && control.hovered

    implicitWidth: 120
    implicitHeight: theme.controlHeight
    radius: theme.controlCornerRadius

    color: !enabledNow ? (accent ? theme.accentDisabled : subtle ? theme.subtleFillDisabled : theme.controlFillDisabled)
         : accent && tint.a > 0 ? Qt.alpha(tint, pressed ? 0.8 : hovered ? 0.9 : 1)
         : accent ? (pressed ? theme.accentTertiary : hovered ? theme.accentSecondary : theme.accentDefault)
         : subtle ? (pressed ? theme.subtleFillTertiary : hovered ? theme.subtleFillSecondary : "transparent")
         : pressed ? theme.controlFillTertiary : hovered ? theme.controlFillSecondary : theme.controlFill
    border.width: subtle || accent && !enabledNow ? 0 : 1
    border.color: accent ? theme.controlStrokeOnAccentDefault : theme.controlStroke

    // A brush changes in WinUI's faster duration; a colour fade is kept
    // with reduced motion, nothing moves.
    Behavior on color {
        ColorAnimation { duration: plate.theme.fasterDuration }
    }

    // Lifted: the outline's bottom edge darker. Pressed, the plate is flat.
    BottomStroke {
        radius: plate.radius
        visible: !plate.subtle && plate.enabledNow && !plate.pressed
        color: plate.accent ? plate.theme.controlStrokeOnAccentSecondary : plate.theme.controlStrokeSecondary
    }
}
