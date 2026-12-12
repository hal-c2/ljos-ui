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
// The optics' numbers were measured on macOS 27 against Apple's own glass
// (§10); a comment says where one is still the research's first guess.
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

    // One tier's numbers: the shadow's alpha is of black; `rim` is the
    // light the rim line adds at the edge facing the light. The fill is
    // the look's (materialFor).
    // Measured on macOS 27 against SwiftUI's glassEffect(.regular) with
    // tools/liquid-glass-reference (PR #942, shots/pr-942-mac): it shows
    // no dispersion, and its rim is a 1-point line on the top and bottom
    // edges, +57 levels at the edge pixel (§10.4). The small shadow is
    // Apple's under a glass button (Mac round 9: a faint band cast 9
    // down, 1.1 times as dark in dark mode, where a panel's is 1.55;
    // its 0.010 is 0.008 here, as a colour's alpha is 8 bits and 0.010
    // rounds to 3/255, a level more than Apple's on #cc);
    // the medium one keeps the first guess. `shadowDark` is how much
    // darker it is in dark mode. The
    // blur, the clarity, the lens and the light spilled in at the edge
    // are not the tier's but the shape's: see blurFor, clarityFor,
    // edgeFor, lensingFor and spillWidthFor.
    function tier(size: int): var {
        switch (size) {
        case glass.medium:
            return {
                dispersion: 0, rim: 0.25,
                shadowBlur: 14, shadowAlpha: 0.14, shadowOffset: 4,
                shadowDark: glass.darkShadow
            }
        case glass.large:
            return {
                dispersion: 0, rim: 0.25,
                shadowBlur: 30, shadowAlpha: 0.10, shadowOffset: 8,
                shadowDark: glass.darkShadow
            }
        default:
            return {
                dispersion: 0, rim: 0.25,
                shadowBlur: 3.25, shadowAlpha: 0.008, shadowOffset: 9,
                shadowDark: 1.1
            }
        }
    }

    // How far the look is from Clear (0) to Tinted (1), for a glass drawn
    // with `look`: the system's amount where it reports one
    // (Qt.styleHints.glassTint, macOS's NSGlassTintAmount, §7), else
    // the end the look names. A glass told a look other than the
    // system's is drawn at that look's end.
    function tintFor(look: int): real {
        const hint = Qt.styleHints.glassTint
        if (typeof hint === "number" && look === glass.glassLook)
            return Math.max(0, Math.min(1, hint))
        return look === glass.tintedLook ? 1 : 0
    }
    function lerp(clear: real, tinted: real, t: real): real {
        return clear + (tinted - clear) * t
    }
    // How far a number has gone from its Clear end (0) to its Tinted end
    // (1) at the look `t`: a curve through `knots`, its values at t 0.25,
    // 0.5 and 0.75, straight between them. Each number of the material
    // has its own curve per appearance (`curves` in lightLook and
    // darkLook), fitted jointly to Apple's grey ramp, colour bars and
    // stripes at the slider's five stops on macOS 27 (§5, §10.14).
    function along(knots: var, t: real): real {
        const u = Math.max(0, Math.min(1, t)) * 4
        const i = Math.min(3, Math.floor(u))
        const ys = [0, knots[0], knots[1], knots[2], 1]
        return ys[i] + (ys[i + 1] - ys[i]) * (u - i)
    }
    function curvesFor(dark: bool): var {
        return dark ? glass.darkLook.curves : glass.lightLook.curves
    }

    // The frosted blur for a glass this size, the deviation in points
    // (§10.1). Apple's glass is two pictures: the backdrop as it is and
    // a frosted one, mixed by clarityFor. The frost grows with the
    // shorter side, 6.4 measured at 150 (7.2 given, as Ljós's blur
    // measures 0.88 of what it is given), never under 4.5, to a cap of
    // 16 past what was measured; Tinted frosts 1.8 times as much (σ 7.7
    // to 8.2 measured at 150).
    // DECISION: the Tinted gain matches what the measure reads, not the
    // ratio of the two sigmas: the measure's 30-point window cuts the
    // wider step's tails, so 1.23 read 7.2 where Apple's reads 8, and
    // 1.8 reads 7.8 to 8.1 through the same window.
    // DECISION: the shorter side drives it: a 64 x 24 pill and a
    // 168 x 44 bar measure the same, so a long toolbar is not blurred
    // more than its height asks for.
    function blurFor(width: real, height: real, dark: bool, tint: real): real {
        const line = 2.7 + (Math.min(width, height) - 100) * 0.09
        const gain = glass.lerp(1, 1.8, glass.along(glass.curvesFor(dark).blur, tint))
        return Math.min(16, Math.max(4.5, line * gain))
    }
    // How much of the frost is a gaussian blurTailScale times as wide
    // (BackdropEffect.blurTail): Apple's frost has long tails, a step
    // under it still climbing far from the seam, and its colour bars run
    // into each other further than one gaussian lets them (§10.1). Fitted
    // against the colour bars and the edge with the spill: a quarter
    // under Clear, a tenth under Tinted, 2.5 times as wide. It carries
    // some of the light beyond the edge inward, so the spill is less.
    readonly property real blurTailScale: 2.5
    function blurTailFor(dark: bool, tint: real): real {
        return glass.lerp(0.25, 0.1, glass.along(glass.curvesFor(dark).spill, tint))
    }
    // How much of the backdrop as it is shows through the frost: all of it
    // under Clear glass up to 44 points, a quarter at 100 and none from
    // 150 on, where Apple's stripes read sharp, partly and wholly
    // frosted (§10.1). Tinted glass is all frost.
    function clarityFor(width: real, height: real, dark: bool, tint: real): real {
        const side = Math.min(width, height)
        const c = side <= 44 ? 1
                : side <= 100 ? 1 - 0.75 * (side - 44) / 56
                : Math.max(0, 0.25 * (150 - side) / 50)
        return c * (1 - glass.along(glass.curvesFor(dark).clarity, tint))
    }

    // The band at the rim that bends, in points, for a glass this size.
    // Apple's capsules bend what lies under their ends inward and magnify
    // it (§10.2): a 44-point one moves a stripe 12 points at 0.75 in, 6.5
    // at 2.75, 3.3 at 4.75 and 1.4 at 6.75, a 24-point one 3.25 at 1.75
    // and nothing at 4.75. A band of 10 and 6 with a lens of -1.25 times
    // the band fits both.
    // DECISION: the band is 0.23 of the shorter side up to 12 points;
    // larger glass was not measured, its blur hides the stripes it would
    // be measured on.
    // Round 9 fitted the shape across the band on the container's 100 by
    // 44 capsules at 2x, whose ends' rings sat off Apple's: a band of
    // 0.25 of the side, a lens of -1.23 times it, and the square's
    // fall-off reshaped (lensProfile) half as strong again at the outline
    // and 0.85 of it past mid-band, which takes the ends from 16.9 levels
    // RMS of Apple's to 11.1.
    function edgeFor(width: real, height: real): real {
        return Math.min(12, Math.min(width, height) * 0.25)
    }
    // Negative: the lens reads inward (BackdropEffect.lensing).
    function lensingFor(width: real, height: real): real {
        return -1.23 * edgeFor(width, height)
    }
    // How fast the regular lens fades across its band
    // (BackdropEffect.lensFalloff): it bends the whole band.
    readonly property real lensFalloff: 2
    readonly property list<real> lensProfile: [1.45, 1, 0.925, 0.85, 0.85, 1]
    // `.clear` glass folds the picture at its rim (round 6 #2). Apple's
    // 140 by 100 shows what lies 42 points in at 1 point in, 34 at 2.5,
    // 26 at 4.7, 18 at 10 and again at 17.5, 22 at 22 and 26 at 26: the
    // picture turns back on itself 13 points in and is as it is from 21.
    // A bend of -L (1 - d/E)^k fits it within 0.7 of a point with L 47.2,
    // E 34.8 and k 5.4, but leaves a point of bend past 17 points in,
    // where Apple's has none: the stripes there sat a point off and the
    // band read 34 levels RMS from Apple's at 2x. Round 9 fitted a
    // profile on it (BackdropEffect.lensProfile, at sixths of the band):
    // the power as it is to 0.4 of the band, nothing from 0.6, which takes
    // the band to 12.4 and every stripe crossing within 0.16 of a point.
    // The compressed stripes at the fold are the thin dark outline; there
    // is no line of its own.
    // DECISION: the band and the bend scale with the shorter side as the
    // regular lens's do; only the 140 by 100 glass was measured.
    function clearEdgeFor(width: real, height: real): real {
        return Math.min(width, height) * glass.clearVariant.edge
    }
    function clearLensingFor(width: real, height: real): real {
        return glass.clearVariant.lensing * clearEdgeFor(width, height)
    }

    // The light beyond the edge that shows inside it, a band fading to
    // nothing (BackdropEffect.spill): white beside Apple's 150-point glass
    // lifts it to 142 at the edge, 124 ten points in and 104 forty in
    // over light, and 56 at the edge to 39 forty in over dark (§10.2).
    // Fitted, the light glass takes 0.75 of the edge's light over 44
    // points, the dark 0.375 over 100. Mac round 5 read the light band at
    // 1x, 38.5 levels over the body a point in, 28.5 at five, 18 at twelve
    // and 4 at thirty, and at 2x its outermost device pixels 11 and 4 too
    // bright: refitted, light takes 0.66 over 0.24 of the side, 36 points
    // (§10.2, §10.4).
    // Round 9's frost tail (blurTailFor) carries part of it: the spill
    // is 0.7 of round 5's under Clear, 0.85 under Tinted, its band as
    // much shorter, and it brings the edge's light, not its hue.
    // Clear's band grows with the glass (heftFor): none at a shorter side
    // of 44, 0.168 of the side light and 0.8 dark at 150 (Mac round 10).
    // A button's light stays at its rim: Apple's dark 64 x 24 and
    // 168 x 44 glass read best with none (2.92 to 2.29, 1.71 to 1.37),
    // the dark container 2.24 to 1.67, while white beside the dark
    // 200 x 150 glass carries further in than round 9's 0.469 took it
    // (37 levels 50 points in, where Ljós read 33; edge 1.41 to 1.28).
    readonly property real spillLight: 0.462
    readonly property real spillDark: 0.2625
    // Tinted glass lets more of it in under its thicker fill: Apple's
    // lifts 26 levels at the edge to 1 forty in over light, 37 to 7 over
    // dark (§10.14), the dark band shorter. Light Tinted takes less than
    // dark: its wider frost already carries 20 levels of the edge's light
    // 8 points in, so more spill overshoots Apple's. Both are 0.85 of
    // round 5's under round 9's frost tail.
    readonly property real spillLightTinted: 0.51
    readonly property real spillDarkTinted: 0.85
    function spillFor(dark: bool, tint: real): real {
        const t = glass.along(glass.curvesFor(dark).spill, tint)
        return dark ? glass.lerp(glass.spillDark, glass.spillDarkTinted, t)
                    : glass.lerp(glass.spillLight, glass.spillLightTinted, t)
    }
    function spillWidthFor(width: real, height: real, dark: bool, tint: real): real {
        const t = glass.along(glass.curvesFor(dark).spill, tint)
        const h = glass.heftFor(width, height)
        return Math.min(width, height) * (dark ? glass.lerp(glass.lerp(0, 0.8, h), 0.425, t)
                                               : glass.lerp(glass.lerp(0, 0.168, h), 0.2465, t))
    }

    // DECISION: the research gives the medium tier's shadow blur and
    // alpha but no offset; a third of the blur, rounded, puts the light
    // above as macOS's other shadows do (4 above).

    // The material's colour (§5, §10.6, §10.14), fitted to Apple's grey
    // ramp, colour bars and stripes under small and large glass at both
    // ends of the look in both appearances: saturate, brighten, bend the
    // luma by the tone curve (toneKnee, toneWidth, toneSlope), then lay
    // the fill over (white light, #1c1c1c dark). Tinted is more vivid
    // and far more opaque; the curve and the brightness are one per
    // appearance. `contrast` is the fill Clear glass adds where what is
    // beneath is busy (BackdropEffect.contrastFill), to keep a label
    // legible over sharp stripes.
    // DECISION: saturationDark is 1.41 at both ends, the fit's, not the
    // 1.6 Clear / 1.4 Tinted first suggested: the colour bars under dark
    // Clear glass pin it.
    // Large glass bends its highlights further than small (toneSlopeLarge,
    // Clear and Tinted), which is how Apple's large glass over the colour
    // bars reads a low gain at an unchanged mean (§10.6): light 0.53 x +
    // 119 Clear and 0.20 x + 196 Tinted, dark 0.27 x + 86 and 0.06 x + 69,
    // the dark Clear blue bar's blue 212. DECISION: the slope and the
    // fill move, not the brightness or a grey fill: the blue bar pins
    // them, a darker fill alone loses its blue.
    // Dark large Clear glass read 0.26 x + 90 in Mac round 5, its offset
    // 4 high at Apple's gain: a fuller dark fill (0.227 to 0.25) takes 4
    // off the offset and a flatter slope (0.313 to 0.34) gives back the
    // gain, 0.27 x + 86. The blue bar's blue read 199 against 212 (Mac
    // round 6: 196 / 194 / 150 / 119 against 206 / 200 / 155 / 122 at
    // 0.25 to Tinted): the material clamped it at white before the fill,
    // where Apple keeps it (a pre-fill 1.07). The clamp now comes after
    // the fill (`backdrop::shade`), which reads 212 / 210 / 207 / 159 /
    // 127 by the model; the saturation stays, as it would move the other
    // bars.
    // Large Tinted light glass also moves its knee up (toneKneeLarge's
    // Tinted end, 0.539 to 0.61; its Clear end is 0.547): Apple's
    // 200 x 150 body over black reads 184 and its #cccc66 bar
    // (241,246,178), where a lower slope and a fuller fill alone (0.462,
    // 0.609, Mac round 5) lifted the black to 190 and took
    // blue into the yellow (188). The higher knee leaves the darks to the
    // fill and bends only the highlights: slope 0.41, fill 0.572 keep the
    // gain 0.20 and the mean 228, the black 184 and the yellow's blue 181.
    // DECISION: the knee follows the slope's curve (`curves.slope`), so
    // the middle stops, which matched, keep their means within a level.
    // Between the ends each number follows its own curve (`along`), the
    // knots at t 0.25, 0.5 and 0.75, fitted to Apple's five stops of the
    // slider (§10.14): light glass is all Tinted's spill by a quarter of
    // the way, its large slope and its clarity (and so
    // the contrast fill) a little slower than a line; dark glass keeps
    // Clear's fill and spill to three quarters, then turns, while its
    // large slope is Tinted's by half. A straight line missed dark
    // glass's middle stops by up to 40 levels (cost 3113 against 221).
    // Mac round 5 read light small and medium glass 3 to 6 levels bright
    // in the middle (204 / 210 at 0.5): light's fill now comes on a
    // little slower than a line and its clarity a little faster, refitted
    // to the small, medium and large means and the ramp's middle with the
    // sharp picture's 1x edges (cost 77 to 10).
    // Mac round 6 read light glass between the ends oversaturated (the
    // colors scene's inside ΔE 6.12 / 5.96 / 3.43 at 0.25 / 0.5 / 0.75):
    // the green and cyan bars kept 1.106 / 1.004 / 0.791 of their chroma
    // against Apple's 0.927 / 0.828 / 0.697. Saturation, fitted per stop
    // to Apple's chroma kept on those two bars (beyond the spill and the
    // lens), is 1.486 / 1.518 / 1.619: knots 0.08, 0.16, 0.4 (were 0.78,
    // 1, 1). Saturation keeps the luma, so the greys and the ends stay.
    // DECISION: three knots per curve, straight between; `fill` drives
    // the small and the large fill, `clarity` the clarity and the
    // contrast fill, `spill` the spill and its width.
    // Mac round 10's hue sweep (24 hues at two values under 72-point
    // squares) read small light Tinted glass as vivid as Clear's, where
    // the colour bars under 200 x 150 glass keep 1.871: Tinted's
    // saturation runs from 1.3 small to 1.871 large (heftFor), the sweep
    // 5.88 to 2.22 with the bars unchanged. Dark has no size term.
    // The saturation turns about Rec. 709's luma (saturationLuma), not
    // Rec. 601's: the sweep's yellows, greens and cyans darken and its
    // magentas lighten as Apple's do (Clear light 2.60 to 2.18).
    readonly property list<real> saturationLuma: [0.2126, 0.7152, 0.0722]
    // The tone curve darkens a bright colour as it lifts a dark one, and
    // scaling every channel with the luma takes the colour's chroma down
    // with it; Apple's light Clear glass keeps it (#1146: the hue sweep's
    // 0.5-value row read 1.6 L and 5% chroma under Apple's). Larger light
    // Clear glass scales the chroma by half the curve's power
    // (toneChromaVivid, BackdropEffect.toneChroma) and saturates less to
    // make up for what it keeps (saturationVivid): colors 3.53 to 3.14
    // and the hue sweep 3.08 to 2.55 at Clear, 3.49 to 3.05 and 2.91 to
    // 2.51 halfway, Tinted unchanged. A control's glass, at a shorter side
    // of 44 or less, keeps the whole curve: the heights scene read worse
    // with it (0.61 to 0.73) (vividFor).
    // DECISION: light only; dark glass got further from Apple's with it
    // (colors 2.77 to 3.36).
    // Large light Clear glass sets its knee at 0.547 (toneKneeLarge): it
    // read 1 to 2 levels dark in the midtones (stripes 186.3 against
    // 187.1). A higher knee lifts only what is past it, so the edge
    // scene's black stays where it was, where a lift of the brightness
    // would raise it too (#1146).
    readonly property var lightLook: ({
        brightness: 0.35, toneKnee: 0.539, toneWidth: 0.286, toneSlope: 0.534,
        toneKneeLarge: [0.547, 0.61], toneSlopeLarge: [0.534, 0.41],
        saturation: [1.452, 1.871], saturationTintedSmall: 1.3, saturationVivid: 1.32, toneChromaVivid: 0.5,
        fillSmall: [0, 0.481], fillLarge: [0.089, 0.572],
        contrast: [0.388, 0],
        curves: {
            saturation: [0.08, 0.16, 0.4], fill: [0.22, 0.42, 0.72], slope: [0.22, 0.41, 0.58],
            clarity: [0.36, 0.63, 0.82], spill: [1, 1, 1], blur: [0.25, 0.5, 0.75]
        }
    })
    readonly property var darkLook: ({
        brightness: 0.131, toneKnee: 0.581, toneWidth: 0.05, toneSlope: 0.429,
        toneKneeLarge: [0.581, 0.581], toneSlopeLarge: [0.34, 0.151],
        saturation: [1.405, 1.425], saturationTintedSmall: 1.425, saturationVivid: 1.405, toneChromaVivid: 1,
        fillSmall: [0.142, 0.568], fillLarge: [0.25, 0.603],
        contrast: [0.182, 0],
        curves: {
            saturation: [0.25, 0.5, 0.75], fill: [0.03, 0.06, 0.62], slope: [0.55, 1, 1],
            clarity: [0.32, 0.58, 0.80], spill: [0, 0, 0], blur: [0.10, 0.42, 0.80]
        }
    })
    // How far a glass this size is from the small material (0) to the
    // large one (1): none up to a shorter side of 44, where a 168 x 44 bar
    // measures as a 64 x 24 pill does, all of it from 150, where the large
    // one was measured. Apple's 140 x 100 variants read between the two:
    // 188 / 119 over the stripes (light / dark) where the small material
    // reads 187 / 126 and the large 193 / 112, Tinted 220 / 76 between
    // 216 / 82 and 223 / 74.
    // DECISION: the shorter side drives the fill and the slope, not the
    // tier: a straight line between the two sides measured.
    function heftFor(width: real, height: real): real {
        return Math.max(0, Math.min(1, (Math.min(width, height) - 44) / 106))
    }
    // How far a glass this size keeps a colour's chroma through the tone
    // curve (lightLook's toneChromaVivid): none up to a shorter side of
    // 44, all of it from 72, the hue sweep's squares. DECISION: 72 read
    // best of 72, 100 and 150 (the hue sweep 2.55, 2.80, 2.89).
    function vividFor(width: real, height: real): real {
        return Math.max(0, Math.min(1, (Math.min(width, height) - 44) / 28))
    }
    // The material at `tint` (0 Clear, 1 Tinted) for a glass this size.
    function materialFor(width: real, height: real, dark: bool, tint: real): var {
        const l = dark ? glass.darkLook : glass.lightLook
        const at = (pair, knots) => glass.lerp(pair[0], pair[1], glass.along(knots, tint))
        const h = glass.heftFor(width, height)
        const v = glass.vividFor(width, height)
        return {
            saturation: at([glass.lerp(l.saturation[0], l.saturationVivid, v),
                            glass.lerp(l.saturationTintedSmall, l.saturation[1], h)],
                           l.curves.saturation),
            toneChroma: at([glass.lerp(1, l.toneChromaVivid, v), 1], l.curves.saturation),
            brightness: l.brightness,
            toneKnee: glass.lerp(l.toneKnee, at(l.toneKneeLarge, l.curves.slope), h),
            toneWidth: l.toneWidth,
            toneSlope: glass.lerp(l.toneSlope, at(l.toneSlopeLarge, l.curves.slope), h),
            fill: glass.lerp(at(l.fillSmall, l.curves.fill), at(l.fillLarge, l.curves.fill), h),
            contrast: at(l.contrast, l.curves.clarity)
        }
    }
    // SwiftUI's `.clear` variant, one material in both appearances: no
    // fill, the backdrop as it is over Clear (Apple's stripes read 34 and
    // 253) and frosted over Tinted (154), lifted by `brightness` and,
    // over Clear, scaled by `toneSlope` past the lift: Apple's stripe
    // edges at 2x, 64 and 191 beneath, read 93 and 214, which is
    // 32 + 0.953 of them (Mac round 9), where a lift alone gives 96 and
    // 223 and clips the 1x edge to white.
    // Its lens (clearEdgeFor): a band of 0.348 of the shorter side, a
    // bend of 1.357 of it fading to the fifth-and-a-bit power. Its darks
    // read 32 at the outline as in the middle, so no light spills in.
    readonly property var clearVariant: ({
        brightness: [0.125, 0.104], toneSlope: [0.953, 1], blur: 4.5,
        edge: 0.348, lensing: -1.357, lensFalloff: 5.4, spill: 0,
        lensProfile: [1, 1, 1, -0.05, 0.1, 1]
    })
    // The rim line (§10.4): a point wide, lit from above and as brightly
    // below, so the top and bottom edges show it and the sides do not.
    readonly property real rimWidth: 1
    readonly property real lightAngle: -90
    readonly property real rimOpposite: 1
    // The rim's spike: the device pixel at the outline, and a little of
    // the next, carries the light beneath the glass's edge band, on every
    // edge (BackdropEffect.rimSpike and rimSpikeWidth, §10.4). Apple's dark
    // glass at 2x reads 83, 39 and 23 levels over the body on its three
    // outermost device pixels of the left edge, its light 96, 60 and 39:
    // the light spike is a little dimmer than the dark one, 57 levels
    // against 62, and reaches further into the second pixel, 0.38 of it
    // against 0.28, so 0.69 of a point against 0.64.
    readonly property real rimSpikeLight: 0.25
    readonly property real rimSpikeDark: 0.28
    readonly property real rimSpikeWidthLight: 0.69
    readonly property real rimSpikeWidthDark: 0.64
    // Increase Contrast: the fill this opaque, the border 1 px of half
    // black or half white.
    readonly property real contrastFill: 0.85
    readonly property real borderAlpha: 0.5
    // Dark glass's shadow is darker and wider: a panel's is 1.55 times as
    // dark and 1.1 times as blurred in dark mode over the same content
    // (§10.8; a button's is 1.1 as dark, the small tier's `shadowDark`).
    // DECISION: it follows the glass's appearance, not what lies beneath
    // it.
    readonly property real darkShadow: 1.55
    readonly property real darkShadowBlur: 1.1
    // Apple's shadow falls below the glass: beside it the 1–8 pt band
    // darkens 2.0 levels in light and 2.8 in dark, where an even shadow
    // with this blur and alpha darkens 5.25 and 8.5 (Mac round 5,
    // §10.8). Beside, it keeps this share of its strength, above this
    // share squared; below is untouched. DECISION: each tier takes the
    // medium glass's ratio, the one measured.
    readonly property real shadowSidesLight: 0.38
    readonly property real shadowSidesDark: 0.33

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

    // A tinted glass is filled with its colour at this alpha, as Apple's
    // `.tint(.blue)` measures on macOS 27: (0, 120, 229) over white in
    // light mode, a blue that reads the colour with little of what lies
    // beneath (§10.5). A prominent one (a default button, a Done button)
    // is the colour alone: Apple's reads (1, 117, 242) light and (27, 138,
    // 253) dark, the accent with nothing of what lies beneath.
    readonly property real tintAlpha: 0.95
    readonly property real prominentAlpha: 1

    // DECISION: elements in one group closer than 12 points flow into one
    // glass. A group bridges what is nearer than half its spacing and
    // draws a gap of half its spacing into a point at its middle, as
    // Apple's container measures (§10.9), and the HIG puts related
    // controls 8 points apart, so a run of toolbar buttons at that gap
    // joins while a fixed space (wider) keeps two runs apart.
    readonly property real groupSpacing: 24

    // The system's settings, for the compat files, which do not import
    // Ljos.Design (its Materials singleton says the same to the dialect).
    // Each test leaves the setting off where the system says nothing.
    readonly property bool liquidGlass: Qt.styleHints.liquidGlass === true
    readonly property bool reducedTransparency: Qt.styleHints.accessibility !== undefined
                                                && Qt.styleHints.accessibility.reducedTransparency === true
    readonly property int glassLook: Qt.styleHints.glassLook === glass.tintedLook ? glass.tintedLook : glass.clearLook
    // The look as an amount, 0 Clear to 1 Tinted (tintFor).
    readonly property real glassTint: glass.tintFor(glass.glassLook)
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
