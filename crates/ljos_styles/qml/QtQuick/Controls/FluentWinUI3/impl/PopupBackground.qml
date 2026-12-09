// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// what a WinUI 3 flyout, menu, combo box list or dialog is drawn on
// (learn.microsoft.com/windows/apps/design/controls/dialogs-and-flyouts,
// …/design/style/rounded-corner, …/design/layout/depth-shadow,
// fluent2.design/elevation): the 8 px overlay radius, the flyout's fill
// (in app Acrylic, an AcrylicBackground, when `acrylic` is on; the solid
// colour it settles on otherwise and under reduced transparency), a 1 px
// SurfaceStrokeColorFlyout edge and a soft shadow below it, the deeper
// the higher it is lifted.
import QtQuick
import QtQuick.Effects

Item {
    id: surface

    // Tokens to draw with: the popup's palette's in QtQuick.Controls.
    // FluentWinUI3 (`Tokens.of(popup.palette)`), FluentTheme in
    // Ljos.Controls.Fluent.
    property var theme
    property real radius: theme.overlayCornerRadius
    property color color: theme.flyoutFill
    // Fluent's shadow depths (fluent2.design/elevation): 8 for a tooltip,
    // 16 for a flyout, a menu or a list, 64 for a dialog.
    property int depth: 16
    // Whether the fill is Acrylic over what lies beneath. A dialog is
    // solid (dialogs-and-flyouts: it sits on a smoke layer), so it leaves
    // this off.
    property bool acrylic: false

    // A BackdropEffect draws its own shadow outside its shape; a shadow
    // under it would show through the blur as a dark patch.
    RectangularShadow {
        visible: !surface.acrylic
        x: frame.x
        y: frame.y
        width: frame.width
        height: frame.height
        radius: frame.radius
        offset.y: surface.depth / 2
        blur: surface.depth
        color: surface.theme.shadow
    }

    AcrylicBackground {
        visible: surface.acrylic
        width: parent.width
        height: parent.height
        radius: surface.radius
        theme: surface.theme
        fallbackColor: surface.color
        shadowBlur: surface.depth
        shadowOffsetY: surface.depth / 2
        shadowColor: surface.theme.shadow
    }

    Rectangle {
        id: frame
        width: parent.width
        height: parent.height
        radius: surface.radius
        color: surface.acrylic ? "transparent" : surface.color
        border.width: 1
        border.color: surface.theme.surfaceStrokeFlyout
    }
}
