// Ljos.Controls.LiquidGlass: the numbers of the glass the macOS and iOS
// styles draw from macOS 26 and iOS 26 on, and the system's settings that
// turn it on and change it, as the compat files read them. CLEAN_ROOM.md:
// written from docs/research/liquid-glass.md (§5 "Sizes and shapes", §6
// "Per-control use", §7 "Settings"), which cites only Apple's public
// material: the Human Interface Guidelines ("Materials"), the SwiftUI,
// UIKit and AppKit documentation of glassEffect, GlassEffectContainer and
// NSGlassEffectView, and the WWDC25 sessions 219, 284, 310, 323 and 356.
// No other implementation of Liquid Glass was read.
//
// DECISION: the glass has a module of its own, Ljos.Controls.LiquidGlass,
// beside the styles' modules and not in macOS's `impl`. Both styles draw
// it, in both their compat and their dialect modules, and an iOS-only
// build has no macOS `impl` to reach (ljos_styles' build.rs copies this
// directory when either style is on).
//
// Every number below is the research's starting value; each is UNKNOWN
// there, to be measured on a Mac against Apple's own glass.
pragma Singleton
import QtQuick

QtObject {
    id: glass

    // The size tiers (§5). Larger glass is more opaque, thicker, with a
    // deeper shadow and more lensing; smaller glass is clearer and flips
    // light or dark with what lies beneath it.
    // small: buttons, switch and slider thumbs, segment pills, toolbar items.
    readonly property int small: 0
    // medium: toolbars, tab bars, search fields, popovers.
    readonly property int medium: 1
    // large: sidebars, menus, sheets, alerts.
    readonly property int large: 2

    // The user's Liquid Glass setting (iOS 26.1's Clear and Tinted), as
    // Qt.styleHints.glassLook and Ljos.Design's Materials number it.
    readonly property int clearLook: 0
    readonly property int tintedLook: 1

    // One tier's numbers. `fill` is the alpha of white in light mode and
    // of #1c1c1e in dark mode; the shadow's alpha is of black.
    // Measured on macOS 27 against SwiftUI's glassEffect(.regular) with
    // tools/liquid-glass-reference (PR #942, shots/pr-942-mac): Apple's blur
    // grows with the shape, not the use (sigma 1.7 up to 44 points tall, 2.7
    // at 100, 6.4 at 150); its lens is a faint lift reaching 20-40 points in
    // with no hard bright band, and it shows no dispersion. The small and
    // medium shadows were not measured cleanly and keep the first guesses.
    function tier(size: int): var {
        switch (size) {
        case glass.medium:
            return {
                blur: 1.7, lensing: 2, edge: 12, dispersion: 0, rim: 0.15,
                fillLight: 0.38, fillDark: 0.30,
                shadowBlur: 14, shadowAlpha: 0.14, shadowOffset: 4
            }
        case glass.large:
            return {
                blur: 7.5, lensing: 2, edge: 12, dispersion: 0, rim: 0.15,
                fillLight: 0.38, fillDark: 0.30,
                shadowBlur: 30, shadowAlpha: 0.10, shadowOffset: 8
            }
        default:
            return {
                blur: 1.7, lensing: 2, edge: 10, dispersion: 0, rim: 0.15,
                fillLight: 0.39, fillDark: 0.24,
                shadowBlur: 6, shadowAlpha: 0.10, shadowOffset: 2
            }
        }
    }

    // DECISION: the research gives each tier's shadow blur and alpha but
    // no offset; a third of the blur, rounded, puts the light above as
    // macOS's other shadows do (2, 4 and 8 above).

    // §5: vivid in light mode, a little less in dark; a touch lighter in
    // light mode and darker in dark.
    readonly property real saturationLight: 1.6
    readonly property real saturationDark: 1.3
    readonly property real brightnessLight: 0.04
    readonly property real brightnessDark: 0.15
    // The Tinted setting makes every fill this much more opaque.
    readonly property real tintedFill: 0.32
    // Increase Contrast: the fill this opaque, the border 1 px of half
    // black or half white.
    readonly property real contrastFill: 0.85
    readonly property real borderAlpha: 0.5
    // Over dark content the shadow is "more prominent".
    readonly property real darkShadow: 1.5

    // §4: a press lights the glass to this at the press point, scales it
    // by this with a spring, and the light fades over this long after.
    readonly property real pressHighlight: 0.6
    readonly property real pressScale: 1.04
    readonly property int glowDecay: 400
    readonly property real spring: 3.5
    readonly property real damping: 0.32
    // Materializing in or out (§3): the lensing, blur and fill rise from
    // 0, never the opacity. DECISION: the styles' popup entrance, 150 ms.
    readonly property int materialize: 150

    // DECISION: a tinted glass lays its colour over the material at this
    // alpha; a prominent one (a default button, a Done button) is filled
    // with it at this alpha, so it reads as the colour and still bends.
    readonly property real tintAlpha: 0.35
    readonly property real prominentAlpha: 0.8

    // DECISION: elements in one group closer than 12 points flow into one
    // glass. A group joins what is nearer than its spacing, and the HIG
    // puts related controls 8 points apart, so a run of toolbar buttons
    // at that gap joins while a fixed space (wider) keeps two runs apart.
    readonly property real groupSpacing: 12

    // The system's settings, for the compat files, which do not import
    // Ljos.Design (its Materials singleton says the same to the dialect).
    // Each test leaves the setting off where the system says nothing.
    readonly property bool liquidGlass: Qt.styleHints.liquidGlass === true
    readonly property bool reducedTransparency: Qt.styleHints.accessibility !== undefined
                                                && Qt.styleHints.accessibility.reducedTransparency === true
    readonly property int glassLook: Qt.styleHints.glassLook === glass.tintedLook ? glass.tintedLook : glass.clearLook
    readonly property bool highContrast: Qt.styleHints.accessibility !== undefined
                                         && Qt.styleHints.accessibility.contrastPreference === 1
    // Show Borders and Differentiate Without Color draw the border only.
    readonly property bool borders: Qt.styleHints.accessibility !== undefined
                                    && (Qt.styleHints.accessibility.showBorders === true
                                        || Qt.styleHints.accessibility.differentiateWithoutColor === true)
    readonly property bool reducedMotion: Qt.styleHints.accessibility !== undefined
                                          && Qt.styleHints.accessibility.motionPreference === 1
    // Whether the compat styles draw glass: the system has it and the
    // user has not asked for less transparency, which brings back the
    // flat look (§7).
    readonly property bool on: liquidGlass && !reducedTransparency
}
