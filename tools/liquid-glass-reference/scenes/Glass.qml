// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
// One piece of glass at the §5 tier numbers. DECISION: the numbers are copied
// here and not read from MacOSTheme.glass, so the primitive is what is measured;
// the `controls` scene is the one that draws the style itself. When diff.py
// calibrates a number, change it in the style and here together.
import Ljos.Ui
import Ljos.Core

BackdropEffect {
    id: glass

    property string tier: "medium"   // small | medium | large
    property string look: "regular"  // regular | clear
    property color tintColor: "transparent"

    // DECISION: `ljos render` has no system appearance (its scheme is always
    // light), so the appearance is this line: run.sh's dark pass renders a copy
    // of the scenes with it set to true.
    readonly property bool dark: false

    // LiquidGlass.blurFor: the blur grows with the shorter side, whatever the
    // tier (§10.1).
    readonly property real side: Math.min(width, height)
    readonly property real sizeBlur: side <= 44 ? 1.7
                                     : side <= 100 ? 1.7 + (side - 44) / 56
                                     : Math.min(16, 2.7 + (side - 100) * 0.09)
    // `.clear` is one material in both appearances (LiquidGlass.clearFill).
    readonly property bool darkMaterial: dark && look !== "clear"
    readonly property real tierFillLight: match (tier) {
        when "small": 0.39;
        when "medium": 0.38;
        default: 0.38;
    }
    readonly property real tierFillDark: match (tier) {
        when "small": 0.24;
        when "medium": 0.30;
        default: 0.30;
    }
    // The user's Tinted setting (§7) makes the fill this much more opaque;
    // run.sh's TINT=1 pass renders a copy with tinted: true.
    readonly property bool tinted: false
    readonly property real fillAlpha: (look === "clear" ? tierFillLight * 0.3
                                       : darkMaterial ? tierFillDark : tierFillLight)
                                      + (tinted ? 0.32 : 0)

    blur: look === "clear" ? sizeBlur / 3 : sizeBlur
    saturation: 1.6
    brightness: darkMaterial ? 0.14 : 0.04
    // Dark glass holds its highlights down (§10.6).
    toneKnee: darkMaterial ? 0.58 : 1
    toneSlope: darkMaterial ? 0.3 : 1
    // A tint is the fill, at 0.95 (LiquidGlass.tintAlpha, §10.5).
    fill: tintColor.a > 0 ? rgba(tintColor.r, tintColor.g, tintColor.b, tintColor.a * 0.95)
          : darkMaterial ? rgba(28 / 255, 28 / 255, 30 / 255, fillAlpha) : rgba(1, 1, 1, fillAlpha)
    lensing: match (tier) {
        when "small": 2;
        when "medium": 2;
        default: 2;
    }
    edge: match (tier) {
        when "small": 10;
        when "medium": 12;
        default: 12;
    }
    dispersion: match (tier) {
        when "small": 0;
        when "medium": 0;
        default: 0;
    }
    // The rim line (§10.4): a point wide on the top and bottom edges.
    rim: 0.25
    rimWidth: 1
    lightAngle: -90
    rimOpposite: 1
    shadowBlur: match (tier) {
        when "small": 6;
        when "medium": 14;
        default: 30;
    }
    shadowColor: rgba(0, 0, 0, match (tier) {
        when "small": 0.10;
        when "medium": 0.14;
        default: 0.10;
    })
    shadowOffsetY: match (tier) {
        when "small": 2;
        when "medium": 4;
        default: 8;
    }
}
