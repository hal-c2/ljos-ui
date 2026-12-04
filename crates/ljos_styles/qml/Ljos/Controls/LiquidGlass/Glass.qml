// Ljos.Controls.LiquidGlass: one piece of Liquid Glass, a BackdropEffect
// with the numbers of its size tier, changed by the system's settings and
// lit by a press. CLEAN_ROOM.md: written from docs/research/liquid-glass.md
// (§3 materializing, §4 interaction, §5 the tiers, §7 what each setting
// does), which cites only Apple's public material (the Human Interface
// Guidelines' "Materials"; the glassEffect, Glass, GlassEffectContainer
// and NSGlassEffectView documentation; WWDC25 sessions 219, 284, 310, 323
// and 356). No other implementation of Liquid Glass was read.
//
// DECISION: every setting is a property the style passes in (the compat
// files LiquidGlass's, the dialect files their theme's), so the one part
// draws both and a test can set each without the system.
//
// DECISION: `glassLook` Clear is the tiers' own numbers, since iOS 26.1's
// Clear setting is the look 26.0 shipped; Tinted adds to the fill. The
// `clear` property is a different thing, SwiftUI's `Glass.clear` variant
// for glass over media: a third of the blur, and one material in both
// appearances (LiquidGlass.clearFill).
import QtQuick
import QtQuick.Effects
import Ljos.Controls.LiquidGlass

Item {
    id: glass

    // LiquidGlass.small, .medium or .large.
    property int size: LiquidGlass.small
    // The window's appearance, and the system's settings (§7).
    property bool schemeDark: false
    property bool highContrast: false
    property bool borders: false
    property bool reducedMotion: false
    property int glassLook: LiquidGlass.clearLook
    // The variant for glass over photos and video.
    property bool clear: false
    // A colour laid over the material (`.tint()`); transparent for none.
    // Its alpha is how much: opaque is Apple's `.tint()`, nearly the
    // colour; a style's tinted fill (15 %) is a light wash over the
    // material, as a tinted button's.
    property color tint: "transparent"
    // Filled with `tint`: the default button, a Done button.
    property bool prominent: false
    // Whether a small glass flips light or dark with what lies beneath it,
    // as iOS's does. DECISION: the macOS style sets it false: Apple's small
    // glass on macOS 27 keeps the window's appearance over a ramp from
    // black to white (tools/liquid-glass-reference's ramp scene, §10.7).
    property bool adaptsToContent: true
    // Lit and swelling under a press (§4), for glass a person touches.
    property bool interactive: false
    property bool pressed: false
    // Where the press is, in this item's coordinates.
    property real pressX: width / 2
    property real pressY: height / 2
    // The corner radius; half the height is a capsule.
    property real radius: height / 2
    // False materializes it out: the lensing, blur and fill go to 0.
    property bool shown: true
    // DECISION: true keeps this glass out of the GlassGroup around it, in
    // a group of its own: a toolbar's text and prominent buttons each have
    // their own glass while its icon buttons share one (§6).
    property bool own: false

    // Whether what lies beneath is dark, the group's when it is in one.
    readonly property bool contentIsDark: own ? lone.contentIsDark : effect.contentIsDark
    // Whether the glass, and so its label, is dark: a small one that
    // adapts flips with what lies beneath it, a larger one keeps the
    // window's (§6, "Legibility").
    readonly property bool dark: adaptsToContent && size === LiquidGlass.small ? contentIsDark : schemeDark
    // Whether it draws the dark material: `.clear` is the same in both.
    readonly property bool darkMaterial: dark && !clear
    // The label colour that stays legible on it.
    readonly property color label: dark ? Qt.rgba(1, 1, 1, 1) : Qt.rgba(0, 0, 0, 0.85)

    readonly property var tier: LiquidGlass.tier(size)
    // 0 materialized out, 1 in.
    property real presence: shown ? 1 : 0
    Behavior on presence {
        NumberAnimation { duration: LiquidGlass.materialize; easing.type: Easing.OutCubic }
    }
    // The press's light, at its brightest on a press and fading after.
    property real glow: 0
    property point glowAt: Qt.point(width / 2, height / 2)

    // The material, from the tier and the settings (§5, §7).
    readonly property real fillAlpha: {
        if (highContrast)
            return LiquidGlass.contrastFill
        const base = clear ? tier.fillLight * LiquidGlass.clearFill
                           : darkMaterial ? tier.fillDark : tier.fillLight
        const look = glassLook === LiquidGlass.tintedLook ? LiquidGlass.tintedFill : 0
        return Math.min(1, base + look)
    }
    // The material's own fill: white in light mode, #1c1c1e in dark.
    readonly property color materialFill: darkMaterial
        ? Qt.rgba(0x1c / 255, 0x1c / 255, 0x1e / 255, fillAlpha * presence)
        : Qt.rgba(1, 1, 1, fillAlpha * presence)
    // DECISION: a tint is laid over the material's fill as one fill, its
    // alpha times tintAlpha, so an opaque tint is nearly the colour, as
    // Apple's measures, and a wash leaves the material showing.
    // BackdropEffect's own tint keeps the lightness of what lies beneath,
    // which Apple's tinted glass does not.
    readonly property color fillColor: {
        if (prominent)
            return Qt.rgba(tint.r, tint.g, tint.b,
                           (highContrast ? LiquidGlass.contrastFill : LiquidGlass.prominentAlpha) * presence)
        if (tint.a <= 0)
            return materialFill
        // Porter-Duff over, in straight colour.
        const ta = tint.a * LiquidGlass.tintAlpha * presence
        const ma = materialFill.a
        const a = ta + ma * (1 - ta)
        if (a <= 0)
            return Qt.rgba(0, 0, 0, 0)
        const under = ma * (1 - ta)
        return Qt.rgba((tint.r * ta + materialFill.r * under) / a,
                       (tint.g * ta + materialFill.g * under) / a,
                       (tint.b * ta + materialFill.b * under) / a, a)
    }
    readonly property real blurRadius: {
        const b = LiquidGlass.blurFor(width, height)
        return (clear ? b / 3 : b) * presence
    }
    readonly property real saturationAmount: highContrast ? 1
        : darkMaterial ? LiquidGlass.saturationDark : LiquidGlass.saturationLight
    readonly property real brightnessAmount: darkMaterial ? LiquidGlass.brightnessDark : LiquidGlass.brightnessLight
    readonly property real toneKneeAmount: darkMaterial ? LiquidGlass.toneKneeDark : 1
    readonly property real toneSlopeAmount: darkMaterial ? LiquidGlass.toneSlopeDark : 1
    // Reduce Motion halves the lensing and drops the colour fringes.
    readonly property real edgeAmount: LiquidGlass.edgeFor(width, height)
    readonly property real lensingAmount: LiquidGlass.lensingFor(width, height)
                                          * (reducedMotion ? 0.5 : 1) * presence
    // The light beyond the edge that shows inside it (§10.2).
    readonly property real spillAmount: (darkMaterial ? LiquidGlass.spillDark : LiquidGlass.spillLight) * presence
    readonly property real spillWidthAmount: LiquidGlass.spillWidthFor(width, height, darkMaterial)
    readonly property real dispersionAmount: highContrast || reducedMotion ? 0 : tier.dispersion
    // The rim and the border fade with the rest, so a glass that has
    // materialized out draws nothing until it is hidden.
    readonly property real rimAmount: highContrast ? 0 : tier.rim * presence
    readonly property real borderWidthAmount: highContrast || borders ? 1 : 0
    readonly property color borderColorAmount: dark ? Qt.rgba(1, 1, 1, LiquidGlass.borderAlpha * presence)
                                                    : Qt.rgba(0, 0, 0, LiquidGlass.borderAlpha * presence)
    readonly property color shadowColorAmount: Qt.rgba(0, 0, 0, tier.shadowAlpha * presence
                                                       * (contentIsDark ? LiquidGlass.darkShadow : 1))
    // DECISION: under Reduce Transparency BackdropEffect draws this
    // instead (quality Auto). The styles go flat there anyway; it is for
    // an app that keeps glass on.
    readonly property color fallback: prominent ? Qt.rgba(tint.r, tint.g, tint.b, 1)
                                      : dark ? "#2c2c2e" : "#f2f2f2"

    // A press swells the glass; Reduce Motion keeps it still (§7) but
    // keeps the light.
    scale: interactive && pressed && !reducedMotion ? LiquidGlass.pressScale : 1
    Behavior on scale {
        enabled: !glass.reducedMotion
        SpringAnimation { spring: LiquidGlass.spring; damping: LiquidGlass.damping }
    }

    onPressedChanged: {
        if (!interactive)
            return
        if (pressed) {
            decay.stop()
            glowAt = Qt.point(pressX, pressY)
            glow = LiquidGlass.pressHighlight
        } else {
            decay.start()
        }
    }
    NumberAnimation {
        id: decay
        target: glass
        property: "glow"
        to: 0
        duration: LiquidGlass.glowDecay
        easing.type: Easing.OutCubic
    }

    // DECISION: two copies of one effect, one shown: the item's own
    // parent cannot be bound safely across a group boundary, and a hidden
    // BackdropEffect draws and captures nothing.
    BackdropEffect {
        id: effect
        anchors.fill: parent
        visible: !glass.own
        radius: glass.radius
        blur: glass.blurRadius
        saturation: glass.saturationAmount
        brightness: glass.brightnessAmount
        fill: glass.fillColor
        lensing: glass.lensingAmount
        edge: glass.edgeAmount
        spill: glass.spillAmount
        spillWidth: glass.spillWidthAmount
        dispersion: glass.dispersionAmount
        rim: glass.rimAmount
        rimWidth: LiquidGlass.rimWidth
        lightAngle: LiquidGlass.lightAngle
        rimOpposite: LiquidGlass.rimOpposite
        toneKnee: glass.toneKneeAmount
        toneSlope: glass.toneSlopeAmount
        highlight: glass.glow
        highlightAt: glass.glowAt
        borderWidth: glass.borderWidthAmount
        borderColor: glass.borderColorAmount
        shadowColor: glass.shadowColorAmount
        shadowBlur: glass.tier.shadowBlur
        shadowOffsetY: glass.tier.shadowOffset
        fallbackColor: glass.fallback
    }

    BackdropGroup {
        anchors.fill: parent
        visible: glass.own
        BackdropEffect {
            id: lone
            anchors.fill: parent
            radius: glass.radius
            blur: glass.blurRadius
            saturation: glass.saturationAmount
            brightness: glass.brightnessAmount
            fill: glass.fillColor
            lensing: glass.lensingAmount
            edge: glass.edgeAmount
            spill: glass.spillAmount
            spillWidth: glass.spillWidthAmount
            dispersion: glass.dispersionAmount
            rim: glass.rimAmount
            rimWidth: LiquidGlass.rimWidth
            lightAngle: LiquidGlass.lightAngle
            rimOpposite: LiquidGlass.rimOpposite
            toneKnee: glass.toneKneeAmount
            toneSlope: glass.toneSlopeAmount
            highlight: glass.glow
            highlightAt: glass.glowAt
            borderWidth: glass.borderWidthAmount
            borderColor: glass.borderColorAmount
            shadowColor: glass.shadowColorAmount
            shadowBlur: glass.tier.shadowBlur
            shadowOffsetY: glass.tier.shadowOffset
            fallbackColor: glass.fallback
        }
    }
}
