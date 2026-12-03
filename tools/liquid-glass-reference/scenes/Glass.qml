// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
// One piece of glass at the §5 tier numbers. DECISION: the numbers are copied
// here and not read from MacOSTheme.glass, so the primitive is what is measured;
// the `controls` scene is the one that draws the style itself. When diff.py
// calibrates a number, change it in the style and here together.
import Ljos.Ui

BackdropEffect {
    id: glass

    property string tier: "medium"   // small | medium | large
    property string look: "regular"  // regular | clear
    property color tintColor: "transparent"

    readonly property bool dark: palette.window.hslLightness < 0.5

    readonly property real tierBlur: match (tier) {
        when "small": 3;
        when "medium": 8;
        default: 16;
    }
    readonly property real tierFillLight: match (tier) {
        when "small": 0.10;
        when "medium": 0.28;
        default: 0.55;
    }
    readonly property real tierFillDark: match (tier) {
        when "small": 0.12;
        when "medium": 0.30;
        default: 0.50;
    }
    readonly property real fillAlpha: (dark ? tierFillDark : tierFillLight) * (look === "clear" ? 0.5 : 1)

    blur: look === "clear" ? tierBlur / 3 : tierBlur
    saturation: dark ? 1.4 : 1.6
    brightness: dark ? -0.04 : 0.04
    fill: dark ? rgba(28 / 255, 28 / 255, 30 / 255, fillAlpha) : rgba(1, 1, 1, fillAlpha)
    tint: tintColor
    lensing: match (tier) {
        when "small": 8;
        when "medium": 12;
        default: 16;
    }
    edge: match (tier) {
        when "small": 10;
        when "medium": 14;
        default: 18;
    }
    dispersion: match (tier) {
        when "small": 0.25;
        when "medium": 0.30;
        default: 0.35;
    }
    rim: match (tier) {
        when "small": 0.55;
        when "medium": 0.45;
        default: 0.35;
    }
    shadowBlur: match (tier) {
        when "small": 6;
        when "medium": 14;
        default: 28;
    }
    shadowColor: rgba(0, 0, 0, match (tier) {
        when "small": 0.10;
        when "medium": 0.14;
        default: 0.20;
    })
    shadowOffsetY: shadowBlur / 3
}
