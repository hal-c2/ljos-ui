// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// WinUI's in-app Acrylic, the material of flyouts, menus and tooltips,
// drawn on the generic BackdropEffect. Sources: Microsoft's Acrylic page
// (learn.microsoft.com/en-us/windows/apps/design/style/acrylic: blur of
// what lies beneath, a tint colour at a tint opacity, a little noise;
// solid fallback colour when transparency is off) and
// …/design/style/mica (why the window is not made of this).
//
// DECISION: blur 30 logical px, noise 0.02: Microsoft gives no number for
// the blur; the grain is the 2 % the page's recipe lists. No lensing,
// rim or dispersion: those are Liquid Glass's, not Fluent's.
// DECISION: quality Auto, so that reduced transparency (Windows'
// "Transparency effects" off) draws `fallbackColor`, which the popup
// sets to the solid colour it has always been; high contrast is solid
// too, as Microsoft draws it.
import QtQuick
import QtQuick.Effects

BackdropEffect {
    // The tokens to draw with (FluentTheme.tokens, Tokens.of(palette)).
    property var theme

    blur: 30
    noise: 0.02
    fill: theme.acrylicFill
    quality: theme.highContrast ? BackdropEffect.Opaque : BackdropEffect.Auto
}
