# Liquid Glass: what it looks like, what changes it, and how Ljós draws it

<!--
Sources (the only ones; CLEAN_ROOM.md). No code of any Liquid Glass
implementation was read or copied; third-party prose was read only where
marked "prose".

Apple:
  https://developer.apple.com/design/human-interface-guidelines/materials
  https://developer.apple.com/design/human-interface-guidelines/color
  https://developer.apple.com/design/human-interface-guidelines/toolbars
  https://developer.apple.com/design/human-interface-guidelines/buttons
  https://developer.apple.com/documentation/technologyoverviews/liquid-glass
  https://developer.apple.com/documentation/technologyoverviews/adopting-liquid-glass
  https://developer.apple.com/documentation/swiftui/glass (regular, clear, identity, interactive, tint)
  https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:)
  https://developer.apple.com/documentation/swiftui/glasseffectcontainer
  https://developer.apple.com/documentation/swiftui/view/glasseffectid(_:in:)
  https://developer.apple.com/documentation/swiftui/view/glasseffectunion(id:namespace:)
  https://developer.apple.com/documentation/swiftui/view/glasseffecttransition(_:)
  https://developer.apple.com/documentation/swiftui/concentricrectangle
  https://developer.apple.com/documentation/swiftui/view/scrolledgeeffectstyle(_:for:)
  https://developer.apple.com/documentation/swiftui/view/backgroundextensioneffect()
  https://developer.apple.com/documentation/swiftui/primitivebuttonstyle/glass
  https://developer.apple.com/documentation/swiftui/primitivebuttonstyle/glassprominent
  https://developer.apple.com/documentation/uikit/uiglasseffect
  https://developer.apple.com/documentation/uikit/uiglasscontainereffect
  https://developer.apple.com/documentation/uikit/uivisualeffectview
  https://developer.apple.com/documentation/appkit/nsglasseffectview
  https://developer.apple.com/documentation/appkit/nsglasseffectview/style-swift.enum
  https://developer.apple.com/documentation/appkit/nsglasseffectcontainerview
  https://developer.apple.com/documentation/appkit/nsglasseffectcontainerview/spacing
  https://developer.apple.com/documentation/appkit/nsworkspace (accessibilityDisplayShould*)
  https://developer.apple.com/documentation/appkit/nsworkspace/accessibilitydisplayoptionsdidchangenotification
  https://developer.apple.com/documentation/appkit/nsappearance/name-swift.struct
  https://developer.apple.com/documentation/uikit/uiaccessibility (is*Enabled, *DidChangeNotification)
  https://developer.apple.com/documentation/uikit/uitraitcollection
  https://developer.apple.com/documentation/uikit/uitraitchangeobservable-7qoet/registerfortraitchanges:withhandler:
  macOS 26 / 26.1 and iOS 26.1 release notes (developer.apple.com)
  https://support.apple.com/guide/mac-help/unac089/26/mac/26 (Accessibility > Display)
  https://support.apple.com/en-us/guide/mac-help/mchlp1225/26/mac/26 (Appearance)
  https://support.apple.com/guide/iphone/adjust-iphone-display-and-text-settings-iphd6804774e/ios
  https://support.apple.com/guide/iphone/customize-onscreen-motion-iph0b691d3ed/ios
  https://support.apple.com/guide/iphone/make-onscreen-elements-easier-to-see-zokq2zmg6rn1/ios
  WWDC25 sessions 219 (Meet Liquid Glass), 356 (Get to know the new design
  system), 323 (Build a SwiftUI app with the new design), 284 (Build a
  UIKit app with the new design), 310 (Build an AppKit app with the new
  design): https://developer.apple.com/videos/play/wwdc2025/<n>/
  https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/

Press (what Apple's settings say on screen, and what they do), prose:
  https://www.macrumors.com/2025/10/20/ios-26-1-transparency-option-liquid-glass/
  https://www.macrumors.com/how-to/ios-26-1-reduce-liquid-glass-effects/
  https://sixcolors.com/post/2025/11/soaping-up-liquid-glass-less-transparency-more-contrast/
  https://eclecticlight.co/2025/09/15/appearance-matters-get-tahoe-looking-in-better-shape/
  https://eclecticlight.co/2025/11/05/appearance-revisited-get-tahoe-26-1-looking-in-better-shape/
  https://tidbits.com/2025/10/09/how-to-turn-liquid-glass-into-a-solid-interface/

Others, prose only (no code read):
  https://docs.flutter.dev/platform-integration/ios/ios-latest
  https://github.com/flutter/flutter/issues/170310 (and #138627, #187820)
  pub.dev pages of liquid_glass_renderer, just_liquid_glass, glass_mt,
  fluid_glass, glass_forge, fresnel_shader (their README prose)
  https://learn.microsoft.com/en-us/windows/apps/design/style/acrylic
  https://learn.microsoft.com/en-us/windows/apps/design/style/mica
  https://learn.microsoft.com/en-us/uwp/api/windows.ui.viewmanagement.uisettings
  https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html
  Marius Bjørge, "Bandwidth-Efficient Rendering", SIGGRAPH 2015 (slides)
-->

Status: research for the branch `native-styles/liquid-glass`.
ARCHITECTURE.md §7.1.1 holds the design once it lands, and it wins where
the two differ.

How to read this document:

- `UNKNOWN:` marks something Apple does not publish. Every such number in
  the code is marked `DECISION:` or `UNKNOWN:` at the line that sets it,
  and is checked against the reference app in `tools/liquid-glass-reference/`.
- A quotation in the body comes from the source named after it.

## 1. What Liquid Glass is

Liquid Glass bends light rather than scattering it. Apple: "Where as previous materials scattered light, this new set
of materials dynamically bends, shapes, and concentrates light in real
time." The named mechanism is **lensing**: "warping and bending of light"
through a transparent object, used as a cue for presence and form while the
content shows through. [WWDC25 219]

What can be observed, and what Ljós's `Material` field draws each part
(`crates/ljos_render/src/backdrop.rs`):

| What Apple shows | Source | Ljós |
|---|---|---|
| The picture beneath, softened | WWDC25 219, HIG Materials | `blur` |
| Bent at the rim like a thick convex lens; the middle is barely bent | WWDC25 219 ("lensing") | `lensing`, `edge` |
| Colour fringes at the rim, chiefly on large elements ("light … bleeds into the shadow") | WWDC25 219 | `dispersion` |
| "Highlights that respond to geometry", a light rim lit from one side | WWDC25 219 | `rim`, `lightAngle` |
| A glow under the finger that "spreads throughout the element and onto any Liquid Glass elements nearby" | WWDC25 219 | `highlight`, `highlightAt` |
| A tint whose tones are "mapped to content brightness underneath" | WWDC25 219 | `tint` (luminance kept) |
| A dimming or lightening layer for legibility | WWDC25 219, `Glass.clear` docs | `fill` |
| Shadows "more prominent" over text, lighter over a light solid background | WWDC25 219 | `BackdropShadow` (UNKNOWN: how much; the style raises its alpha over dark content) |
| Each small element flips light or dark with what lies beneath | WWDC25 219, 310 | `contentIsDark` (hysteresis) |
| Larger elements are "more opaque", thicker, with "deeper, richer shadows" and "more pronounced lensing" | WWDC25 219, 284 | the style's size tiers, §5 |
| Shapes "merge like small droplets of water" | WWDC25 284, 310 | `BackdropGroup` smooth union |
| Materialize and dematerialize by changing the lensing, not the opacity | WWDC25 219, 284 | `appear` (§4) |
| On touch: it "flexes and energizes with light", with a "gel-like flexibility" | WWDC25 219 | `interactive` (§4) |

Apple publishes no number for any of these. Every number Ljós draws is
therefore `UNKNOWN:`, chosen by eye (`DECISION:`), and then calibrated
against the reference app. Each one lives in a style's theme and never in
the primitive.

## 2. Variants

| Apple | API | What it is | Ljós |
|---|---|---|---|
| Regular | `Glass.regular` (SwiftUI default), `UIGlassEffect.Style.regular`, `NSGlassEffectView.Style.regular` | "Standard glass effect style" | `GlassTheme.regular(size, dark)` |
| Clear | `Glass.clear`, `.clear` | "Highly translucent … needs a dimming layer" (the docs' example: `.black.opacity(0.3)` beneath) | `GlassTheme.clear(size, dark)`: less fill, no blur boost; the dimming is the app's |
| Identity | `Glass.identity` | "Content remains unaffected" | `BackdropEffect { visible: false }`, or `quality: Opaque` with a transparent fallback |
| Tinted | `Glass.tint(_:)`, `UIGlassEffect.tintColor`, `NSGlassEffectView.tintColor` | Hue mapped to the brightness beneath, kept "without deviating too much" | `tint` |
| Interactive | `Glass.interactive(_:)`, `isInteractive`, `effectIsInteractive` | Scales, bounces, shimmers on touch | the style's `interactive` part, §4 |
| Prominent button | `.glassProminent`, `UIButton.Configuration.prominentGlass()`, AppKit `tintProminence = .primary` | Like `borderedProminent`: an accent tint | the dialect's `primary: true`, the compat `highlighted` |

The default shape is a **capsule** for `glassEffect(_:in:)` and for UIKit
custom glass. [glassEffect docs; WWDC25 284]

## 3. Containers, merging, morphing

- **Glass cannot sample glass.** "Glass can not sample other glass, so
  having nearby glass elements in different containers will result in
  inconsistent behavior." A container lets its elements share one
  sampling region, and on AppKit "only needs one sampling pass for the
  entire group." [WWDC25 323, 310]
  Ljós: a backdrop captures only the items painted before it
  (`raster.rs`, `b0.rs`). Glass that lies over glass therefore sees the
  lower glass as it is drawn. That is the "inconsistent" case Apple warns
  of, and `BackdropGroup` is how to avoid it: one op, one capture.
- **Spacing.** It is a threshold, not a gap: "higher spacing = sooner
  blending." [GlassEffectContainer docs]
  - `NSGlassEffectContainerView.spacing` defaults to **0**.
    [nsglasseffectcontainerview/spacing]
  - `UIGlassContainerEffect.spacing` default: UNKNOWN.
  - SwiftUI's examples use 10, but that is an example, not a default.
  - Ljós: `BackdropGroup.spacing`, default 0 (AppKit's). The op's
    `smooth` is the spacing itself: a gap under half of it is bridged, a
    gap under all of it leans together, and a gap of half touches at
    most at a point (`BackdropOp::smooth`, unit tests
    `smooth_union_bridges_gaps` and
    `a_gap_of_half_the_smoothness_touches_at_most_at_a_point`).
  - Measured on macOS 27 (§10.9): Apple's `GlassEffectContainer(spacing:
    20)` draws two capsules 10 apart into the gap until they meet tip to
    tip at its middle (round 4): two points above the middle the gap is
    one or two points open, six above about eight. The polynomial
    smooth minimum with `smooth = spacing` does the same (open 2.4 and
    7.4 wide there; its outline is within 0.7 px of Apple's).
    At spacing 4 both stay apart, as the union does. The styles' groups use
    `LiquidGlass.groupSpacing`, 24, so a run of buttons 8 apart (the
    HIG's gap) joins and a fixed space keeps two runs apart.
- **Shared look.** In a group, "the adaptive appearance of the glass is
  shared across the grouped elements." [WWDC25 310] Ljós measures
  `contentIsDark` once per group, over its whole sample region.
- **Union.** `glassEffectUnion` merges effects of "the same shape and
  Liquid Glass variant … into a single shape". Ljós: shapes in one
  `BackdropGroup` with `spacing` large enough to cover the gap.
- **Morph.** `glassEffectID` makes matching ids morph across a state
  change. Ljós: two shapes in one group whose rectangles animate. The
  smooth union makes the neck as they part, so there is no separate
  morph primitive. UNKNOWN: Apple's timing curve. DECISION: the theme's
  spring, 0.35 s with no overshoot, and Reduce Motion cross-fades
  instead (§6).
- **Transition.** `glassEffectTransition` controls how glass is added and
  removed. "Instead of fading, Liquid Glass objects materialize in and out
  by gradually modulating the light bending and lensing"; UIKit: "prefer
  setting the effect property over the alpha." [WWDC25 219, 284] Ljós:
  the style's `appear` animates `lensing`, `blur` and `fill` from 0 to
  their values, never the item's `opacity`. An `opacity` below 1 on a
  backdrop is drawn, but it is the wrong look (Apple warns of the same
  thing for `UIVisualEffectView`).

## 4. Interaction

- **Flex and energise.** It "responds to interaction by instantly flexing
  and energizing with light", has "an inherent gel-like flexibility", and
  stays "visually quiet" at rest. [WWDC25 219]
  - Ljós's `interactive` part, used by the iOS and macOS styles' buttons
    when glass is on:
    - on press, `highlight` goes 0 → 0.6 at the press point;
    - the shape scales by 1.04 (DECISION) with a spring;
    - on release, the glow decays over 0.4 s.
  - UNKNOWN: Apple's numbers for all of this.
- **Glow spreads to neighbours.** In a group, the press point is the
  group's, so every shape within `highlight_radius` lights up
  (`backdrop.rs`: `highlight_radius`, 0.6 of the shorter side, DECISION).
- **Device motion.** "In some cases the lighting responds to device
  motion." [WWDC25 219] UNKNOWN: which cases. DECISION: Ljós keeps
  `lightAngle` fixed. The renderer's default is -45° (from the top
  left); the styles set -90° with `rimOpposite` 1, because Apple's rim
  on macOS 27 is a line on the top and bottom edges alike and none on
  the sides (§10.4). A style may bind it to a motion sensor later;
  nothing polls for one.
- **Sheet lift.** Dragging a sheet up makes its glass "more opaque and
  gently growing in size". [WWDC25 356] That is the style's sheet, which
  animates `fill` alpha.

## 5. Sizes and shapes

| Fact | Source |
|---|---|
| Three shape kinds. Fixed: a constant corner radius. Capsule: half the height. Concentric: "the parent's radius minus padding" | WWDC25 356 |
| `ConcentricRectangle`: each corner concentric with its container; `concentric(minimum:)` stops a far corner going to 0 | ConcentricRectangle docs |
| macOS: mini, small and medium keep rounded rectangles; large and the new extra-large are capsules | WWDC25 310 |
| macOS: mini, small and medium are "slightly taller" than before. UNKNOWN: by how much. `prefersCompactControlSizeMetrics` restores the old heights | WWDC25 310 |
| Windows with a toolbar have a larger corner radius, concentric with the toolbar glass; titlebar-only windows keep a smaller one. UNKNOWN: both values | WWDC25 310 |
| A larger size is "more opaque", has thicker material, "deeper, richer shadows, … more pronounced lensing and refraction … softer scattering". A smaller size is "clearer" and flips light and dark | WWDC25 219, 284 |

The style's tiers, measured on macOS 27 against SwiftUI's
`glassEffect(.regular)` with `tools/liquid-glass-reference/` (PR #942,
`shots/pr-942-mac`). Lengths are logical pixels. The alphas are of white in
light mode and of a neutral `#1c1c1c` in dark mode (round 10: the blue of
`#1c1c1e` tinted dark glass over grey, which Apple's keeps grey at every tint). Apple's glass is two pictures
mixed: the backdrop as it is and a frosted copy. How much of the sharp
one shows (`clarity`, `LiquidGlass.clarityFor`) follows the shape's size,
not its use: all of it under Clear glass up to 44 tall, a quarter at 100,
none from 150; Tinted glass is all frost. The frost
(`LiquidGlass.blurFor(width, height, tint)`) is σ 6.4 at 150 (7.2 given,
as Ljós's blur measures 0.88 of what it is given), growing with the
shorter side by 0.09 a point, never under 4.5 and capped at 16 past what
was measured; Tinted frosts 1.8 times as much (σ 7.7 to 8.2 measured at
150; DECISION: the gain matches what the measure reads through its
30-point window, which cuts a wider step's tails, so 1.23, the ratio of
the sigmas, read 7.2 and 1.8 reads 7.8 to 8.1). Over a busy backdrop Clear glass thickens: where the sharp picture
and the frosted one disagree, the material's own colour is laid over
(`contrastFill`, as much as twice their luma difference, up to 1), which
keeps a label legible over sharp stripes. The sharp picture is not quite sharp: a
blur of 0.354 points, one device pixel each side of an edge at 2x moved
a quarter of the way (§10.15). The lens also follows the size: it reads inward and
magnifies, in a band of 0.23 of the shorter side up to 12
(`LiquidGlass.edgeFor`) bending by −1.25 of it (`lensingFor`), on
panels as on capsules. Mac round 7's lens test favoured `.clear`'s fold
(below) in a panel's edge bands (140×100 RMS luminance 16.9→12.9 light,
14.4→12.9 dark), but round 8, which blended to it along a smoothstep of
the shorter side from 44 to 100, raised the colors scene's ΔE inside
from 3.97 to 4.34 light and 3.23 to 4.36 dark (Clear) for a gain of
0.2 on the variants scene (3.99→3.78, 4.05→3.88), so panels keep the
capsule's lens. The faint
lift that reaches 20 (light) to 40 (dark) px in is not the lens but the
light beyond the edge spilling in (`spill`, `spillWidth`): 0.66 of it over
0.24 of the shorter side in light mode, 0.375 over 0.67 in dark
(`spillWidthFor`); Tinted takes 0.6 light over 0.29, as its wider frost
already carries the edge's light in, and 1 dark over half the side (`spillFor`),
so it reads 24 at the edge to 1 forty in over light and 34 to 7 over
dark against Apple's 26 to 1 and 37 to 7. Clear's band grows with the
glass (Mac round 10): none at a shorter side of 44 or less, 0.168 of
the side light and 0.8 dark at 150, a line between (`heftFor`). Small
dark glass read best with no band at all (Apple's 64 × 24 and 168 × 44
pills 2.92 → 2.29 and 1.71 → 1.37, the dark container 2.24 → 1.67),
while beside the dark 200 × 150 glass white still lifts it 5 levels 50
points in, which a band of 0.469 had already let go (edge 1.41 →
1.28). Its rim
is a 1 px line on the top and bottom edges only, +57 levels at the edge
pixel, which the styles draw with `rimWidth` 1, `lightAngle` -90 and
`rimOpposite` 1. On top of it the outline's one device pixel (half a
point at 2x) carries the light beneath the edge band, top and bottom
alike, whatever the light's angle (`rimSpike` and `rimSpikeWidth`:
`LiquidGlass.rimSpikeLight` 0.25 over 0.69 of a point, `rimSpikeDark`
0.28 over 0.64): Apple's first device pixel is +61 over its neighbour.
No dispersion
shows. The medium shadow is still the first guess (the scenes do not
separate it from the stripes); the small one is a glass button's
(§10.8, round 9).

| Tier | Used by | blur, clarity | lensing | edge | spill | dispersion | rim | fill, Clear → Tinted (light / dark) | shadow (blur, alpha) |
|---|---|---|---|---|---|---|---|---|---|
| small | buttons, toggles' thumbs, slider thumbs, segment pills, toolbar items | by size | by size | by size | by size | 0 | 0.25 | 0 → 0.481 / 0.142 → 0.568 | 3.25, 0.008 (offset 9; ×1.1 dark) |
| medium | toolbars, tab bars, search fields, popovers | by size | by size | by size | by size | 0 | 0.25 | by size | 14, 0.14 |
| large | sidebars, menus, sheets, alerts | by size | by size | by size | by size | 0 | 0.25 | 0.089 → 0.572 / 0.25 → 0.603 | 30, 0.10 (offset 8) |

The fill and the slope follow the glass's shorter side, not its tier
(`LiquidGlass.heftFor`): the small material up to 44, as a 168 × 44 bar
measures as a 64 × 24 pill does, the large one from 150, where it was
measured, and a straight line between. Apple's 140 × 100 variants read
between the two (round 4): 188 / 119 over the stripes, light / dark,
where the small material reads 187 / 126 and the large 193 / 112;
Tinted 220 / 76 between 216 / 82 and 223 / 74. That is why dark regular
glass read 118 / 128 against Ljós's small fill: a 140 × 100 glass takes
0.53 of the way to the large one. DECISION: a line in the shorter side,
two points measured.

By size, for a 24-tall pill, a 44-tall capsule and a 150-tall panel:
clarity (Clear) 1, 1 and 0; frost (Clear / Tinted) 4.5 / 4.5, 4.5 / 4.5
and 7.2 / 13; edge 5.5, 10.1 and 12; lensing −6.9, −12.7 and −15; spill
width (light / dark, Clear; light / dark Tinted) 5.8 / 16, 10.6 / 29.5
and 36 / 100.5; 7 / 12, 12.8 / 22 and 43.5 / 75.

How these values change:

- **The colour.** Fitted on macOS 27 to Apple's grey ramp, colour bars
  and stripes under small and large glass, at both ends of the look in
  both appearances (§10.6, §10.14): saturate, add the brightness, bend
  the luma by the tone curve (`toneKnee`, `toneWidth`, `toneSlope`;
  identity below the knee's band, a parabola across it, the slope past
  it), then lay the fill over and, under Clear, the contrast fill.

  | | saturation (Clear → Tinted) | brightness | knee | large knee (Clear → Tinted) | width | slope | large slope (Clear → Tinted) | contrast fill (Clear) |
  |---|---|---|---|---|---|---|---|---|
  | light | 1.452 → 1.871 | 0.35 | 0.539 | 0.547 → 0.61 | 0.286 | 0.534 | 0.534 → 0.41 | 0.388 of white |
  | dark | 1.405 → 1.425 | 0.131 | 0.581 | 0.581 | 0.05 | 0.429 | 0.34 → 0.151 | 0.182 of `#1c1c1c` |

  Large glass bends its highlights further (`toneSlopeLarge`): Apple's
  large glass over the colour bars (round 4) reads a gain of 0.53 light
  and 0.27 dark under Clear, 0.20 and 0.06 under Tinted, at the means
  the fills already gave. Fitted with the fill on each end, Ljós reads
  0.51 x + 120 and 0.26 x + 90 Clear (dark blue bar 203 against 212),
  0.20 x + 197 and 0.06 x + 68 Tinted (blue bar 255 and 118 against 255
  and 122). DECISION: the slope and the fill move together; a grey fill
  or a darker fill alone cannot keep the dark blue bar's blue. Mac
  round 5 read dark large Clear at 0.26 x + 90 against Apple's
  0.27 x + 86: the dark large Clear fill went 0.227 → 0.25 and its
  slope 0.313 → 0.34, which takes 4 off the offset at Apple's
  gain (0.27 x + 86 by the model; the blue bar 199, the chroma 0.87
  against 0.90). DECISION: the saturation stays; it would move the
  other bars. Mac round 6 put the blue bar's missing blue on the clamp
  at white before the fill: the bar under dark glass read 199 / 196 /
  194 / 150 / 119 at 0, 0.25, 0.5, 0.75 and Tinted against Apple's 212
  / 206 / 200 / 155 / 122, whose blue before the fill, solved back
  through the fill, is 1.07, 1.05, 1.03, 1.04 and 1.03. The material
  now clamps after the fill and the contrast fill (`backdrop::shade`),
  predicting 212 / 210 / 207 / 159 / 127 (RMS over the stops 8.3 to
  4.5); light glass, whose white fill keeps the excess over white, is
  unchanged. Still open: light Clear's `#cccc66` green, 228 against
  235; Apple lifts green over red where a bar's red and green are
  equal, which no saturation about the luma (601 or 709, sRGB or P3)
  reproduces. Across the bar the miss is the frost's shape: the yellow is
  the 200 × 150 glass's first bar, its left edge on the orange, and
  across it Apple's g − r climbs in one line from −10 at the edge to +75
  in the green, through 0 at x 120 in all four looks, where one gaussian
  leaves Ljós's flat across most of the bar. One gaussian fitted to
  that profile reads σ 10.5 / 9.5 (Clear light / dark) and 20.5 / 17
  (Tinted) for Apple, 8 / 13 for Ljós, and a wider one alone lowers the
  colors scene only to 3.82 (Clear, ×1.2) while it raises the edge
  scene (0.68 → 0.78). Mac round 9 gave the frost a tail
  (`Material::blur_tail`, `blurTail` and `blurTailScale`): a second
  gaussian 2.5 times as wide takes a quarter of Clear's frost and a
  tenth of Tinted's, in every path (the CPU blurs twice; the GPU paths
  blur the capture a second time through the same halvings into a
  picture of their own, bound at 5). The tail carries part of the light
  beyond the edge inward, so the spill fitted with it is 0.7 of what it
  was under Clear (its band as much shorter) and 0.85 under Tinted.
  Swept jointly (tail share 0.1–0.5, scale 1.7–4, spill and its band
  ×0.6–1), that takes the yellow's g − r RMS across the bar from 5.2 to
  3.1 (Clear light) and 6.9 to 4.5 (dark), the colors scene from 3.97 to
  3.51 and 3.23 to 3.08, with the edge scene at 0.63 light (was 0.68)
  and 0.52 under Tinted (0.54). Frosting only what lies inside the
  glass, so its edge does not blur in what lies beyond, doubled the
  edge scene's ΔE (0.68 → 1.38) and was dropped. The spill now carries
  the edge's light, not its hue (`backdrop::shade`): Mac round 8 tried
  that with the round 8 panel lens and read worse (5.51 against 4.34),
  but with the tail, which carries the hue the spill did, it reads
  3.48 / 2.95 Clear and 2.49 / 1.83 Tinted against 3.51 / 3.08 and
  2.53 / 2.13 keeping the hue, the edge scene unchanged; half of each
  sits between. The rim column a point inside the bar's edge keeps a
  little less of the orange than Apple's (g − r −3 against −9). Still
  open: the bar's middle, where Apple's green is 2 to 6 over its red
  and Ljós's level with it; no saturation about the luma in any space
  tried (sRGB, P3, Rec. 2020, Oklab, CIELAB; the last four 1.5 to 2.5
  times worse) moves the green over the red where they are equal.

  Mac round 10 swept the hue (the kit's `hues` scene: 24 hues at HSV
  saturation 0.5 and values 0.8 and 0.5, under 72-point squares of
  glass). Against Apple's, Ljós's middles were too light and too pale
  on yellow, green and cyan and too dark on magenta and purple, by up
  to 10 levels, which is what a saturation turning about a luma
  weighing green more than Rec. 601's moves: with Rec. 709's (0.2126,
  0.7152, 0.0722; the W3C filter effects' `saturate`), green darkens by
  `(s − 1) · 0.051` and magenta lightens by as much. The material takes
  the weights (`Material::saturation_luma`, `saturationLuma`, Rec. 601's
  by default, in every path). Fitted freely over the sweep the weights
  move by less than the noise (Clear light and dark and Tinted dark,
  mean 1.69 at Rec. 709's, 1.59 at the best, a flat floor), so the
  macOS look takes Rec. 709's (DECISION). The sweep under Clear goes
  2.60 → 2.18 light and 1.79 → 1.48 dark, the colors scene 2.95 → 2.80
  dark and 3.48 → 3.54 light. What is left is lightness in the darker
  row (+1.7 L* light), not hue. The sweep also read small light Tinted
  glass far too vivid (5.88, chroma 15 to 36 % high) where the bars
  under 200 × 150 glass fit 1.871: light Tinted's saturation runs from
  1.3 small to 1.871 large (`heftFor`), the sweep 5.88 → 2.22 with the
  bars unchanged. Dark Tinted has no size term.

  The darker row's residue (#1146) is the tone curve's: scaling every
  channel by the curve's `k = tone(l) / l` takes a colour's chroma down
  with its lightness, where Apple's light Clear glass lifts a bright
  colour and keeps its chroma. The material can scale the chroma
  (`c − l`) by `k^toneChroma` while the luma takes `k`
  (`Material::tone_chroma`, `toneChroma`, 1 by default, in every path).
  Light Clear glass takes 0.5 from a shorter side of 72 and saturates
  less to make up for it (1.452 → 1.32), both returning along the
  saturation's curve to Tinted's: the sweep reads 3.08 → 2.55 and the
  colors scene 3.53 → 3.14 under Clear, 3.06 → 2.64 and 3.60 → 3.22 at
  a quarter, 2.91 → 2.51 and 3.49 → 3.05 at half, 2.68 → 2.45 and
  3.26 → 2.84 at three quarters, every other scene unchanged. A
  control's glass (a shorter side of 44 or less) keeps the whole
  curve: on it the heights scene read 0.61 → 0.73, so the share ramps
  in between (`vividFor`; DECISION: 72, the sweep's squares, read best
  of 72, 100 and 150). Dark glass keeps the whole curve too (DECISION:
  the colors scene read 2.77 → 3.36 with it).

  Large light Clear glass read 1 to 2 levels darker than Apple's in the
  midtones (stripes 186.3 / 187.1, a sheet panel 186.2 / 188). A
  uniform lift on large glass closed that but doubled the edge scene's
  error (0.63 → 1.29), since it lifts the black beside the band too.
  Moving large Clear's knee from 0.539 to 0.547 lifts only what is past
  the knee, by 0.008 × (1 − slope): light stripes 0.68 → 0.54 and
  0.66 → 0.49 at a quarter, the sheet panel 0.82 → 0.65 and
  0.74 → 0.53, colors 3.14 → 3.05, with edge, ramp, container and
  variants unchanged. The hue sweep's 72-point squares take a quarter
  of it and read 2.55 → 2.58 (2.64 → 2.68 at a quarter). DECISION: that
  cost is kept, rather than a second size ramp for the knee.

  Large Tinted light glass also moves its knee (`toneKneeLarge`'s
  Tinted end, 0.539 → 0.61; its Clear end is 0.547, above). Round 5
  read its 200 × 150 body over black 184 / 190 and its `#cccc66` bar
  (241, 246, 178) / (241, 240, 188), both 184 and
  (244, 243, 184) in round 4: slope 0.462 and fill 0.609 (round 5's
  highlight fit) lifted the darks with the fill, since black plus the
  brightness lies below the knee, where only the fill acts (0.35 ·
  (1 − f) + f), and the lower slope dimmed the yellow's luma, so the
  fill made up its blue. Two numbers cannot hold black 184, the stripes'
  223, the mean 228 and the gain 0.20 at once (the best misses by 7
  levels); with the knee at 0.61, slope 0.41 and fill 0.572 predict
  black 184, stripes 223, mean 228, gain 0.20 · b + 196 and the yellow
  (241, 241, 181). The knee follows the slope's curve, so the middle
  stops move by under a level (DECISION).

  The curve bends the luma and scales the channels by what it did, so a
  colour keeps its hue and chroma (Apple's dark glass keeps a blue bar
  blue). Light glass bends too: white beneath reads 0.97 before the
  fill. DECISION: saturationDark is 1.41 at both ends, the fit's, not
  1.6 Clear / 1.4 Tinted; the colour bars pin it. The contrast fill
  scales with Clear's clarity, so it fades with the sharp picture on
  larger glass, where Apple's shows none (DECISION).
- **Clear** (`Glass.clear`, SwiftUI's `.clear`) is one material in both
  appearances: no fill, saturation 1, brightness 0.125, the backdrop as
  it is under the Clear look (Apple's reads 34 and 253 over the stripes)
  and frosted at 4.5 under Tinted (154), brightness 0.104 there
  (`LiquidGlass.clearVariant`). Under Clear what it lifts is also scaled
  by 0.953: Apple's stripe edges at 2x, 64 and 191 beneath (the sharp
  picture's quarter), read 93 and 214, two equations that give an edge
  weight of 0.251 and 32 + 0.953 c, where the lift alone gives 96 and
  223 and clips the 1x edge to 255 against Apple's 235 (Mac round 9).
  The style bends the tone at the lift with slope 0.953, going to 1 at
  Tinted, where the frost leaves no edge to measure it by: the middle
  of the 140×100 `.clear`, RMS luminance against Apple at 1x, 10.0 →
  5.0, its ΔE inside 6.73 → 6.24 light and 6.70 → 6.21 dark. It casts no shadow: Apple's reads
  nothing beside it in either appearance. DECISION: its clarity replaces
  the third of the blur it had. Its lens folds the picture at the rim
  (Mac round 6 #2, ΔE 13.1 before): Apple's 140×100 shows what lies 42
  points in at 1 point in, 38 at 1.5, 34 at 2.5, 30 at 3.5, 26 at 4.7,
  22 at 6.6, 18 at 10 and again at 17.5, 22 at 22 and 26 at 26, the
  same in light and dark, so the picture turns back on itself about 13
  points in and is as it is from 21. A bend of −L (1 − d/E)^k, the lens
  with `lensFalloff` k, fits it within 0.7 of a point with L 47.2, E
  34.8 and k 5.4 (the fold at 12.7, 16.8 in): a band of 0.348 of the
  shorter side bending by −1.357 of it (`clearEdgeFor`,
  `clearLensingFor`). The thin dark line at its outline is the stripes
  compressed there, not a line of its own. Its darks read 32 at the
  outline as in the middle, so no light spills in (`spill` 0). Mac
  round 7 put the fold where Apple's is (band RMS over x 230–262 92 →
  42) but Apple draws two nested loops in it where Ljós drew one. The
  rows through the middle match; the miss is near the corners. The
  band (34.8) is wider than the corner (24), and the outline's own
  normal turns from across to down at once on the diagonal, so Ljós's
  loops were cut off there, while Apple's close round the corner: 13
  points below the top Apple's picture is still bent 33 points in from
  the side, where the top's normal bends nothing across. The lens now
  bends along the normal of the outline rounded by at least the band's
  width (`Field::normal_rounded`, `field_normal_rounded`), the depth
  still the outline's own. A 2-D simulation of the stripes at 2x
  against Apple's 140×100 (both sides, light and dark) gives 0.22 of
  the level range against 0.28–0.29 for the outline's normal; the
  profile refitted with it (edge 30–40, lensing −1.2 to −1.55, fall-off
  4.4–6.4, corner 30–40) gains no more than 0.01, so L, E and k stay
  (DECISION). The rounding is one rule for every size, a multiple of
  the band's width (`backdrop::LENS_ROUNDING`); glass whose corners are
  already as wide as its band (the capsules) is unchanged. Mac round 10
  set it to 1.05 (36.5 for the 140 × 100 glass, was 1): the fold over
  the stripes along the top edge, whose error lay in the four points
  past where the band-wide corner ends (x 262–265 and 334–337), reads
  4.7 levels RMS from 14.3, and the variants scene 3.20 from 3.36. The
  side bands pay for it (12.4 / 13.5 → 15.5 / 16.7), and refitting the
  band, bend, fall-off and profile with it won none of that back. It is
  sharp: 1.08 is worse again everywhere.
  Round 9 read 42.0 at 1x over x 230–262 (rows 55 to 105) and 41.9 on
  the right, and swept about the fit (band 0.345–0.38, bend −1.30 to
  −1.50, fall-off 4.5–6.5) no better: the form was at its best. Two
  things changed. The kit draws Ljós at 2x as Apple's window is, which
  alone reads 34.1 / 34.6. And the bend takes a fitted profile
  (`lensProfile`, factors on the power at even steps across the band,
  joined by a Catmull-Rom spline, in the CPU and WGSL paths): fitted on
  the 2x picture, `.clear` keeps the power to 0.4 of the band and has
  no bend from 0.6 (knots 1, 1, 1, −0.05, 0.1, 1), where the power left
  a point of it. The band reads 12.4 / 13.5 and every stripe crossing
  through the middle row is within 0.16 of a point of Apple's (x 240.1,
  247.5, 252.1 against 240.1, 247.5, 252.0). The regular lens took the
  same treatment on the container's 100 × 44 capsules, whose end rings
  sat off Apple's: a band of 0.25 of the side (was 0.23), a bend of
  −1.23 of it (−1.25), and the square reshaped half as strong again at
  the outline and 0.85 of it past mid-band (1.45, 1, 0.925, 0.85, 0.85,
  1); the ends read 11.1 levels RMS from Apple's, from 16.9.
  DECISION: the band scales with the shorter side; only the 140×100
  glass was measured. The regular material keeps its fall-off of 2: a
  one-dimensional simulation of Apple's regular capsules fits the
  `.clear` profile a little better (RMS 11.1 levels against 12.6) but
  not enough to tell the profile from its frost; round 7 measures it.
- **A tint** (`Glass.tint`, `.tint(.blue)`) is laid over the material's
  fill at 0.95 of the colour's alpha (`tintAlpha`): an opaque one is
  nearly the colour, as Apple's light `.tint(.blue)` reads (0, 120, 229)
  over white. The tint takes the contrast fill's place as far as it is
  opaque: white laid under the blue over the stripes paled Ljós's to
  (33, 134, 233); without it Ljós predicts (9, 121, 231). A prominent glass is opaque (`prominentAlpha` 1): Apple's
  prominent button reads (1, 117, 242) light and (27, 138, 253) dark,
  the accent alone (our accents, `#007aff` and `#0a84ff`, are a few
  levels off it). The iOS style fills only its filled button and a highlighted
  tool button with the accent; a tinted button (the default) and a
  checked tool button pass the style's tinted fill, the accent at 0.15
  (0.24 in the dialect's dark mode), a wash over the material; a plain
  button has no glass. DECISION: the wash is the flat style's own tinted
  fill, not measured on glass.
- **Tinted** (the user setting, §7) is the other end of every number
  above: more saturated, all frost, frosted 1.8 times as much, and far
  more opaque. The setting is readable: `NSGlassTintAmount` in the global
  defaults, 0 Clear to 1 Tinted, which the styles take as
  `Qt.styleHints.glassTint` where the system reports it, else the end
  `glassLook` names (`LiquidGlass.tintFor`). Between the ends each
  number follows its own curve per appearance (`LiquidGlass.along`, the
  looks' `curves`), its share of the way at t 0.25, 0.5 and 0.75,
  fitted jointly to Apple's five stops (round 4's `tints.md`):

  | | saturation | fill | large slope, large knee | clarity, contrast fill | spill | blur |
  |---|---|---|---|---|---|---|
  | light | 0.08, 0.16, 0.4 | 0.22, 0.42, 0.72 | 0.22, 0.41, 0.58 | 0.36, 0.63, 0.82 | 1, 1, 1 | a line |
  | dark | a line | 0.03, 0.06, 0.62 | 0.55, 1, 1 | 0.32, 0.58, 0.80 | 0, 0, 0 | 0.10, 0.42, 0.80 |

  Light glass gains Tinted's saturation slowly, most of it in the last
  quarter (refitted after Mac round 6, below); dark glass keeps Clear's fill and spill to three quarters and has
  Tinted's large slope by half. A straight line missed dark glass's
  middle stops by up to 40 levels (the fit's cost 3113 against 221;
  light 51 against 30). Predicted at 0.25 / 0.5 / 0.75, light: the
  large panel over the stripes 195 / 205 / 214, the small 201 / 205 /
  208, the colour bars 0.45 x + 135 / 0.37 x + 154 / 0.29 x + 176; dark:
  122 / 120 / 94, 107 / 115 / 97, 0.19 x + 96 / 0.14 x + 101 / 0.09 x +
  81. DECISION: three knots per number, straight between them; the
  brightness and the curve's knee stay one per appearance; `.clear`
  stays a line between its own ends, as it was not measured between.
  Mac round 5 (`tints.md`) read light small and medium glass 3 to 6
  levels bright in the middle, Apple / Ljós small 198 / 201, 202 / 206,
  204 / 210, 208 / 211, 215 / 216 (medium 200 / 201, 204 / 205,
  206 / 210, 210 / 211, 217 / 216), while the large panel matched. Light
  fill and clarity were refitted on the small and medium means (twice
  the weight), the ramp's middle and the large panel, with the sharp
  picture's 1x edges (§10.15): fill 0.22, 0.42, 0.72 (a line before),
  clarity 0.25, 0.5, 0.81 (cost 77 to 10). Predicted at 0, 0.25, 0.5,
  0.75 and 1: small and medium 200.3, 203.0, 204.9, 209.0, 216.0; the
  large panel 186.5, 194.3, 201.6, 212.6, 223.2; the ramp's middle 1 to
  3 levels lower at 0.25 to 0.75 (Ljós 188, 197, 206 to 187, 194, 205,
  Apple 187, 195, 205).
  Mac round 10 measured the sharp picture itself at 2x: over the
  stripes, Apple's 24 and 44 tall glass keeps 0.67 / 0.39 / 0.14 of its
  Clear stripe contrast at 0.25 / 0.5 / 0.75 (light 0.62 / 0.34 / 0.14),
  where Ljós kept 0.77 / 0.57 / 0.23; the container's inside ΔE rose to
  3.0 / 4.35 / 2.6 dark between ends of 1.7 and 1.5. The clarity curve
  was refitted per stop on the container and sizes scenes: light
  0.36, 0.63, 0.82, dark 0.32, 0.58, 0.80, a sharp minimum each (dark
  container 4.35 to 1.65 at 0.5; light 2.35 to 1.66). DECISION: the dark
  variants scene (140 x 100 glass) gives back 0.06 to 0.13 for it.
  Mac round 6 read light glass between the ends oversaturated: the
  colors scene's inside ΔE 6.12 / 5.96 / 3.43 at 0.25 / 0.5 / 0.75. Over
  the #66cc66 and #66cccc bars (beyond the spill and the lens) Ljós kept
  1.106 / 1.004 / 0.791 of the bars' chroma against Apple's 0.927 /
  0.828 / 0.697; the ends matched. Saturation fitted per stop to
  Apple's chroma kept is 1.486 / 1.518 / 1.619, so the light knots are
  0.08, 0.16, 0.4 (were 0.78, 1, 1). Saturation keeps the luma, so the
  greys, the fill and both ends stay. Predicted at 0.5: the green bar
  (163, 249, 163) against Apple's (166, 249, 165), the cyan (159, 242,
  242) against (159, 243, 244).
- **Dark glass's shadow** is 1.55 times as dark and 1.1 times as blurred
  as light glass's over the same content (`darkShadow`,
  `darkShadowBlur`), under a panel; under a glass button 1.1 times as
  dark (the small tier's `shadowDark`, §10.8). DECISION: it follows the glass's appearance, not
  what lies beneath it: Apple's measured the same over black and white
  stripes.
- **The shadow falls below the glass.** Beside Apple's glass it is about
  a third as dark as below, and above it nearly gone (§10.8): it keeps
  `shadowSides` of its strength beside, the square of that above, and
  all of it below (`LiquidGlass.shadowSidesLight` 0.38,
  `shadowSidesDark` 0.33; BackdropEffect's `shadowSides`, 1 by
  default). DECISION: every tier takes the medium glass's ratio, the
  one measured.

## 6. Per-control use

Glass is used on:

- toolbars and navigation bars;
- tab bars, which can recede on scroll (`tabBarMinimizeBehavior`);
- sidebars, which float as a pane; on AppKit "the legacy sidebar material
  is no longer necessary";
- inspectors;
- sheets: inset with glass at part height, opaque at full height;
- menus, alerts, popovers, dialogs and action sheets;
- search fields;
- buttons, toggles, segmented pickers, and sliders (thumb and fill);
- custom views.

[WWDC25 323, 284, 310; Adopting Liquid Glass]

Glass is not used for:

- **Glass on glass.** Glass elements share a container instead.
- **Non-interactive toolbar items.** "Non-interactive items like custom
  titles and status indicators should avoid the glass material"
  (`isBordered = false`).
- **Custom backgrounds behind bars, sheets or toolbars.** These
  "interfere with the glass appearance".
- **A symbol-only control grouped with a text button.**
- **Content.** Glass is the navigation layer above content: "limit Liquid
  Glass to the most important elements".
- **A child of the control.** On AppKit, apply it to the control itself.

[WWDC25 310, 284, 323, 356]

How UIKit groups toolbar items:

- Image buttons share one background.
- Text buttons, Done/Close and prominent buttons each get their own.
- A fixed space breaks a group.
- `sharedBackgroundVisibility` removes an item's background.

[WWDC25 284] Ljós's `ToolBar` in the iOS and macOS styles follows the same
rule: one `BackdropGroup` per run of icon buttons.

How the macOS controls lay out, measured on macOS 27 against
`tools/liquid-glass-reference/` (`ControlsScene`):

- **A labelled toggle** puts the text first and the switch after it,
  8 apart (text 30.5–70.5, switch 79–133). Mirrored, the two swap. The
  iOS style's labelled switch sits at the row's end after its text too,
  as a Settings row draws it. The Toggle's width is rounded up to whole
  device pixels: "Toggle" is laid out 40.75 wide, yet the switch starts
  at 30 + 41 + 8 = 79 on a crisp edge. Round 6 read Ljós's track as
  79–133 against 79–132.5; the pixels say both are 54 wide and Ljós's
  sat at 78.75–132.75, half-covered device pixels at either end. The
  macOS style's Switch now rounds its implicit width as Apple does
  (`pixelRatio`, the screen's unless a picture stands for another).
- **Switch sizes**, mini to large: 36 × 16, 44 × 20, 54 × 24 and 64 × 28.
  DECISION: extra large keeps large's, unmeasured.
- **Nothing pads a switch, a slider or a toolbar under glass**: each draws
  from where it is put. The flat style kept 4 (8 sideways on a toolbar),
  which drew a switch and a slider 4 px low, and a toolbar 4 low and 9
  right of Apple's.
- **A slider's track spans the control** (Apple 29–250 for a 220-wide
  slider at 30; Ljós drew 34–246).
- **A segmented control's segments share one width**, the widest
  segment's (each pads its text 12, as a glass button does), and the
  control hugs them, centred in a wider frame: three segments are 178.5
  wide at x 71–249.5 in a 260 frame at 30, the selected one 59.5 at
  130.5–190 (rounds 4 and 5, at 2x; every edge on a device pixel).
  SwiftUI lays the same "Three" out 59.08 wide and the strip 177.23 at
  71.38–248.62 (round 5's logical geometry), so macOS rounds each
  segment's width up to whole device pixels (59.08 × 2 = 118.16, drawn
  119) and starts the strip on the nearest one (70.75 → 71). Ljós's kit
  render at 1x before this drew exactly the logical strip: partly covered
  edge pixels put it at 71.38–248.62 and the selected segment at
  130.47–189.53, so its text advance already matched and the 0.42 point
  per segment round 5 reported is the rounding. Now `TabBar` rounds the
  segment's width up to `pixelRatio`'s device pixels and the leading
  side to the nearest one, the trailing side taking the rest.
  `pixelRatio` is the screen's: a 1x screen rounds to whole points, since
  half points would fall between its pixels. The kit's `ControlsScene`
  sets it to 2, because its 1x picture is judged against Apple's 2x one;
  the Mac's scale-2 render takes 2 from its screen.
  Predicted: segments 59.5, the strip 71–249.5 (178.5), the selected
  segment 130.5–190, at 1x and at scale 2.
  Round 6 read the strip at the scale-2 render's centre row, Apple
  71.5–249 (177.5) against Ljós's 71–249.5, the selected segment's
  fill the same on both (101–159.5). Apple's strip is not the rounded
  segments: it is the logical 177.23 rounded up to 177.5 at 2x, started
  on the device pixel nearest the logical start (71.38 → 71.5). Each end
  has a faint device pixel past it (a quarter covered, 71–71.5 and
  249–249.5), so the drawn edge sits a little past those pixels; Ljós
  draws them crisp. Now `TabBar`'s background takes `stripWidth` and
  `stripSide` from the segments as laid out, and the segments keep their
  rounded widths and place, so the selected one does not move: its
  plate is inset a point, more than the half point the strip falls
  short at either end (a whole point at 1x). Predicted: the strip
  71.5–249 at scale 2 and in the kit's 1x render (`pixelRatio` 2), the
  selected fill still 101–159.5.
- **A glass button draws its edge half a point outside its box.** Each
  of round 4's glass buttons (Glass, Prominent, Back, Forward, Share)
  has a dark device pixel just outside its box on every side: Back's box
  is 30–84 by 260–284 and its edge pixels sit at 29.5, 84, 259.5 and 284.
  The toolbar's boxes are 8 apart, as its `HStack(spacing: 8)` puts them,
  and the glass between them 7; each button reads a point wider than its
  box: Back 55, Forward 74.5, Share 60, the row 29.5–233 (203.5). Ljós
  drew the glass in the box, 30–236 (206): Back 55.5, Forward 74.5, Share
  60 and gaps of 8, its text padded 12 from the box. Now the glass of a
  glass button (`Button`, a `ToolButton` with its own glass, both
  styles) reaches `Aqua.glassMetrics().buttonOutset`, 0.5, past its box,
  and the box pads the text 11.5, so the text stays 12 from the edge.
  Predicted: Back 55.5, Forward 74.5, Share 60, gaps 7 and 7, the row
  29.5–233.5 (204) from a box still at 30, 260. The half point left on
  Back is its text. A segment, the switch and the
  slider draw no such edge. DECISION: Ljós does not draw the edge dark
  yet: the pixel is (131, 46, 46) beside the red bar's (203, 102, 102)
  and (184, 86, 86) above it, so it is more than a shadow, and fitting
  it needs the 2x grab too.
- **A short label is widened to "Aa".** The heights scene's "Aa" is
  27.5, 34, 40, 44 and 52 wide on Apple's buttons (mini to extra
  large, Mac round 7) and was 26.3, 32.5, 38.7, 42.7 and 50.7 on
  Ljós's, 1.2 to 1.5 narrow, while round 6's words came within half a
  point (Glass −0.5, Prominent +0.5, Back +0.5, Forward +0.5, Share 0
  at 2x). Measured in round 7's pictures, Apple's "Aa" ink is half a
  point wider than Ljós's (14.5 against 14 at regular) and as far from
  the plate (13 and 13.5), so its text box is 1.5 wider than its ink
  where Ljós's is 0.7; Glass's and Prominent's boxes are 2.5 and 3 wider
  than their ink against Ljós's 2 and 2, where Ljós's Prominent ink is
  1.5 wider than Apple's. Rounding the text's advance up to a point
  would close a third of "Aa"'s gap and put Prominent a point past
  Apple's; padding would move every word as far. DECISION: a glass
  button with a label is at least "Aa"'s width at its size
  (`Aqua.glassMetrics().buttonLabelMinWidth`, both styles' `Button`),
  and one without keeps its height as its minimum, so an icon alone is
  not widened. Predicted round 8: "Aa" 27.5, 34, 40, 44 and 52, and the
  controls scene's plates unchanged. The heights scene now centres the
  five with `Layout.alignment: Align.VCenter`, as `Ljos.Layout`'s `Row`
  sets its children's `y`: mini at y 91.5 to 104.5, extra large 80 to
  116.
- **The compat style draws what Qt's borrows.** The docs say Qt's macOS
  style lacks BusyIndicator, DelayButton, PageIndicator, RangeSlider,
  Switch, TabBar and Tumbler and falls back to Fusion, so a file
  importing `QtQuick.Controls.macOS` drew the rounded Toggle and the
  segmented strip above in Fusion's look: a DelayButton 26 high, a
  RangeSlider 13. DECISION (round 8): `QtQuick/Controls/macOS/` now has
  Switch, TabBar, BusyIndicator, DelayButton and RangeSlider drawn as
  `Ljos.Controls.macOS`' are, with the same `impl` pieces and metrics
  (the Switch's device-pixel rounding, the TabBar's strip, and the compat
  TabButton drawing its segment on that strip), and the style takes a
  file of its own over the manifest's fallback. Predicted: flat, a
  Switch 38 × 22, a DelayButton 21 high, a RangeSlider 28 with a 4
  track; glass, the Switch 54 × 24 after its label, the TabBar's
  segments 59.5 and its strip 177.5 at 41.5 in a 260 frame, as the
  dialect's. PageIndicator and Tumbler still come from Fusion.
  `ljos run --example liquid-glass-reference` cannot load
  `Ljos.Controls.macOS` from its `.ljos` files: a run without `--watch`
  compiles before the engine is made, against `qt_types`' `ljos.txt`
  (`EngineOracle::table_only`), and that table has no `ljos_styles`
  module, so `ljos_front` reports `Switch` as unknown. `ljos render` and
  `ljos run --watch` compile against an engine that has the styles. The
  fix is either to put `ljos_styles` in the table (`own_types`) or to
  register it in `oracle_for_modules`, at a startup cost to measure;
  neither is made here.
- **A pop-up button** (`Picker(.menu)`) shows up and down chevrons; a
  pull-down (`Menu`) one down chevron. Held, its plate darkens to 16.5 %
  black (white in dark mode). Round 5 at 2x, Apple | Ljós: the plate
  260–341.5 | 260–340.3 at the middle row, 24 high on both; "Menu"'s ink
  273–304.5 | 274–306.5; the chevrons' ink 324–331.5 by 37–47.5 |
  324.4–330.1 by 37.5–46, so 7 × 10.5 | 5.5 × 8. Each of Apple's
  chevrons is 7 wide and 4.5 high with a 1.5 stroke, the two 1.5 apart,
  and as dark as the text: (14, 14, 29) on both over the blue bar, where
  Ljós's were (47, 47, 94), `secondaryLabel`. Now a glass pop-up button
  (`PopUpArrows`'s `glass`) draws `Glyph`'s `chevrons-up-down-glass`, a
  1.5 stroke on its 16 grid, at 16 and in `controlText`, its middle still
  13 from the end; the text is 12 from the start, not 13, and the end 34,
  not 33, so the plate keeps its width. Predicted: the text's ink at 273,
  the chevrons 7 × 10.5 at 323.8–330.8 by 36.8–47.3, as dark as the text;
  the plate unchanged, 260–340.3 (80.3; Apple's 81.5 is its wider word).
  The flat style's chevrons are unchanged.
- **A prominent button's fill is opaque**: Apple's light one reads
  (1, 116, 242) over both an orange and a yellow bar. Ljós's
  `prominentAlpha` is 1 (§5): the accent alone, `#007aff` a few levels
  off Apple's.
- **A small control's glass** over the scene's red bar, Apple | Ljós:
  Clear light (255, 151, 149) | (255, 146, 146), dark (217, 106, 106) |
  (219, 103, 103); Tinted light (255, 201, 200) | (255, 193, 193), dark
  (123, 70, 68) | (125, 66, 67). The scene sets `MacOSTheme.glassLook`,
  so its Tinted pass draws the controls Tinted too; before it did not,
  and Ljós's Tinted controls were drawn Clear.

Legibility:

- Text and the tint use a "vibrant" colour that adapts to what lies
  beneath. [WWDC25 323, 284]
- Small elements flip fully between light and dark. Large ones adapt
  their tone but do not flip. [WWDC25 219]
- Ljós's styles therefore bind a small control's label colour to
  `contentIsDark`, and a large surface's label colour to the window's
  appearance.
- Measured on macOS 27 (§10.7), Apple's small glass does not flip at all:
  over a ramp from black to white it keeps the window's appearance. The
  `Glass` item's `adaptsToContent` (default true, iOS's behaviour) is
  false in every macOS style block, so there small glass and its label
  follow the window.

The scroll edge effect:

- It is "a subtle blur and fade" under bars. Soft is the default on iOS;
  hard, "a stronger, more opaque boundary", is mostly used on macOS.
  [WWDC25 356]
- Ljós: a `BackdropEffect` with a gradient mask is out of this branch's
  scope. It needs a mask on the backdrop op. Not started.

## 7. Settings

Everything Apple lets an app observe without polling. Apple's own wording
is quoted from the Support guides.

| Setting | macOS read | macOS change | iOS read | iOS change |
|---|---|---|---|---|
| Reduce Transparency | `NSWorkspace.shared.accessibilityDisplayShouldReduceTransparency` (10.10) | `NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification` on **`NSWorkspace.shared.notificationCenter`** (no userInfo, re-read) | `UIAccessibility.isReduceTransparencyEnabled` | `reduceTransparencyStatusDidChangeNotification` |
| Increase Contrast | `…ShouldIncreaseContrast` (10.10); also the `accessibilityHighContrast*Aqua` appearance names | same notification | `isDarkerSystemColorsEnabled`; trait `accessibilityContrast` | `darkerSystemColorsStatusDidChangeNotification` |
| Differentiate Without Color | `…ShouldDifferentiateWithoutColor` | same | `shouldDifferentiateWithoutColor` | `differentiateWithoutColorDidChangeNotification` |
| Reduce Motion | `…ShouldReduceMotion` (10.12) | same | `isReduceMotionEnabled`; `prefersCrossFadeTransitions` (14) | `reduceMotionStatusDidChangeNotification`, `prefersCrossFadeTransitionsStatusDidChange` |
| Show Borders (iOS; was Button Shapes) | none | — | `buttonShapesEnabled` (deprecated 26.1 for `AccessibilitySettings` show-borders) | `buttonShapesEnabledStatusDidChangeNotification` |
| Light / dark | `NSApp.effectiveAppearance.name` | KVO on `effectiveAppearance` (community pattern), or the view's `viewDidChangeEffectiveAppearance` | trait `userInterfaceStyle` | `registerForTraitChanges` (17+) |
| Accent | `NSColor.controlAccentColor` | `NSSystemColorsDidChangeNotification` | the app's `tintColor` | — |
| **Liquid Glass: Clear / Tinted** (26.1; now a slider on iPhone) | **none** | **none** | **none** | **none** |
| Icon & widget style, wallpaper tinting, menu bar background | none | none | — | — |

What the settings do to the glass:

- **Reduce Transparency.**
  - Apple's wording for macOS: "Replace the transparent effect used on
    some backgrounds … with a solid background".
  - Press reports that it turns Liquid Glass off and restores solid bars
    [eclecticlight, Six Colors].
  - UNKNOWN: the solid colour Apple uses.
  - Ljós: `quality: Auto` becomes `Tier::Opaque` with the theme's
    `fallbackColor`. The styles also switch to their flat pre-26 look,
    as the branch brief asks.
- **Increase Contrast.**
  - "Makes elements predominantly black or white and highlights them with
    a contrasting border." [WWDC25 219]
  - Ljós:
    - `fill` alpha goes up to 0.85;
    - saturation goes to 1;
    - `border` is set to 1 px of 50 % black in light mode and 50 % white
      in dark mode (DECISION);
    - the rim and dispersion go to 0.
- **Reduce Motion.**
  - It "decreases the intensity of some effects and disables any elastic
    properties for the material". [WWDC25 219]
  - Press reports that it "removes the refraction effects on Notification
    Center's glass edge". [TidBITS]
  - Ljós:
    - `lensing` is halved and `dispersion` goes to 0;
    - the interactive scale and the spring overshoot are off; the glow
      is kept;
    - merging and morphing cross-fade.
  - This follows the memory rule *reduced motion reduces movement, never
    snaps all*.
- **Show Borders** (iOS) and **Differentiate Without Color** draw the
  same `border` as Increase Contrast, without its other changes.
- **Clear / Tinted.**
  - Apple's in-UI copy, quoted by press: "Clear is more transparent,
    revealing the content beneath. Tinted increases opacity and adds more
    contrast."
  - Changing it requires Reduce Transparency and Increase Contrast to be
    off.
  - **It has no public API.** The macOS 26.1 and iOS 26.1 release notes
    do not mention it at all.
  - On macOS the slider is readable all the same: it writes the global
    defaults key `NSGlassTintAmount` (`defaults read -g NSGlassTintAmount`),
    and the value is **continuous**, 0 at Clear and 1 at Tinted (one Mac
    read 0.387). The key is absent until the slider is first moved. iOS
    publishes nothing.
  - DECISION:
    - `SystemPrefs.glass_tint` is the slider, 0 to 1
      (`Qt.styleHints.glassTint`, `Materials.glassTint`). The coarse
      `glassLook` is derived from it: Tinted from 0.5 on.
    - macOS reads the key from the standard user defaults and follows it
      by key-value observing, which hears another process's change
      (System Settings) where `NSUserDefaultsDidChangeNotification` does
      not. An absent key reads as 0.
    - Elsewhere the tint is 0. An app or a user overrides it with:
      - `MacOSTheme.glassLook`, `IOSTheme.glassLook`;
      - the env vars `LJOS_GLASS_TINT=0..1` and `LJOS_GLASS_LOOK=clear|tinted`
        (the tint wins), which the shell and `ljos render` read through one
        reader (`HostPrefs::from_environment`); the kit's `run.sh` sweeps
        the controls' tint with them;
      - the conf key `[macOS] GlassLook` or `[iOS] GlassLook`.
    - The styles draw the look as an amount, 0 Clear to 1 Tinted
      (`Glass.glassTint`): `Qt.styleHints.glassTint` where the system
      reports one (macOS keeps `NSGlassTintAmount` in the global
      defaults, §5), else the end `glassLook` names. Every number of the
      material is a straight line between the two ends measured (§5;
      DECISION: nothing between them was measured).
    - If Apple publishes an API, the settings code reads it there and
      nothing else changes.
  - UNKNOWN: whether iOS's slider (iPhone guide, current) stores more
    than two values; macOS's is continuous.

Fallbacks elsewhere. These are the same SystemPrefs names, read once and
then updated on change:

- **Windows:** `UISettings.AdvancedEffectsEnabled` with
  `AdvancedEffectsEnabledChanged` (transparency, which Acrylic and Mica
  follow), and `SPI_GETHIGHCONTRAST` on `WM_SYSCOLORCHANGE`.
- **Linux:** the portal's `org.freedesktop.appearance` `contrast` key with
  `SettingChanged`. The portal has no reduce-transparency key, so it
  stays false.
- **Web:** the `prefers-reduced-transparency` and `prefers-contrast`
  media queries with `change` events. This is ljos-web's part.

## 8. How Ljós draws it (summary; ARCHITECTURE.md §7.1.1 is the design)

- **One primitive.** It is `DrawOp::Backdrop { rect, op: Arc<BackdropOp> }`,
  drawn by:
  - R, on the processor with `glass_cpu`;
  - B0, which hands a `BackdropPaint` callback to the shell's painter:
    GL on Linux, wgpu on macOS, iOS and Windows.
- **The shaders** are `crates/ljos_render/src/shaders/backdrop_blur.wgsl` and
  `backdrop_glass.wgsl`. GL runs them through naga.
  - The capture is the target as painted up to the backdrop, copied over
    the sample region.
  - The blur is dual-filter: `blur_plan` picks the levels.
  - One pass then does lens, dispersion, colour, rim, glow, border,
    coverage and shadow, from the SDF of the merged shapes. A smooth
    union's value is not a distance near a neck (it slopes by as little
    as 0.05), so the coverage, the rim line, the spike and the border
    are measured from the value over its slope (`Field::edge_distance`,
    §10.9); the lens and the spill, bands many pixels wide, from the
    value.
  - The shadow is the merged shapes' field, offset and smoothstepped
    over its blur, weighted by `shadowSides^(1 − n·ô)`: `n·ô` is the
    field's slope along the offset, from two more samples
    (`backdrop::shadow_sides`), 1 on the side the offset points to.
- **Tiers:**
  - Full;
  - BlurOnly: no lens, rim or glow, for small devices and for a painter
    that cannot afford the pass;
  - Opaque: no capture, for Reduce Transparency and for a backend with no
    painter (the B0 fallback mesh).
- **Idle cost.** A backdrop re-renders only when:
  - something beneath it changes, which `beneath_fingerprint` and the
    damage spread in `damage.rs` detect;
  - its own op changes (geometry, material or settings, an `Arc`
    change);
  - the device scale changes.

  Settings arrive through OS notifications into `SystemPrefs`. Nothing
  polls.
- **Rejected alternative: native glass.** Ljós does not place
  `NSGlassEffectView` or `UIVisualEffectView(effect: UIGlassEffect)`
  under its Metal layer.
  - That glass samples only what the window server composites beneath
    it. It cannot see Ljós's own content drawn in the same layer, which
    is what the glass sits on.
  - It cannot interleave with content above the glass.
  - It cannot exist off macOS and iOS (Linux, Windows, web, tests).
  - Its picture cannot be compared with R's.

## 9. What others ran into (prose only)

- **Flutter.** Liquid Glass is not implemented in the framework. Issue
  #170310 tracks it.
- **Shader-based glass is expensive.** Packages ship a shader-free
  "fake" tier. Ljós's BlurOnly tier answers the same need.
- **A shader in a backdrop filter is handed the whole screen.** It cannot
  see the element's own geometry. Ljós passes the shapes as uniforms and
  computes the SDF in the shader.
- **A glass over another backdrop can read a stale frame on iPhones.**
  [glass_forge prose, flutter#187820] Ljós captures in paint order within
  the same frame, so it cannot read a stale frame. The B0 painter must
  copy from the current target, never from last frame's texture.
- **Shape textures for animated shapes leak memory.** [flutter#138627]
  Ljós uses an analytic SDF from uniforms, so it keeps no shape textures.
- **Grouping shapes into one layer is cheaper.** That is Apple's
  container rule again, and `BackdropGroup`.

## 10. Open unknowns, to measure on a Mac

Each is checked by `tools/liquid-glass-reference/` (a SwiftUI app that
shows the same scenes as the `.ljos` files in `tools/liquid-glass-reference/scenes/`,
with the geometry both share in `scenes.json`) and `diff.py`; its
`README.md` says which number in §5 each measurement updates. The cited
notes this chapter was condensed from are
[liquid-glass-optics.md](liquid-glass-optics.md) (optics, variants,
containers, sizes, per-control use) and
[liquid-glass-settings.md](liquid-glass-settings.md) (every setting's read
and notify API, per platform).

1. Blur strength per size, and whether it is gaussian at all. To measure:
   the stripes scene, the width of the transition.
   Measured on macOS 27: what read as σ 1.7 up to 44 and 2.7 at 100 is
   the backdrop as it is showing through the frost (the stripes keep
   their full contrast under a 44-tall glass), mixed by size
   (`clarityFor`); the frost is σ 6.4 at 150 under Clear and 7.7 to 8.2
   under Tinted, which frosts small glass too (σ ≥ 4.1). DECISION: the
   frost never falls under 4.5 (`blurFor`). Still open: past 150, and
   whether it stays gaussian on sheets.
2. The lens profile: how far, how wide, and the curve. To measure: the
   edge scene, a hard black and white boundary 4 px outside the shape.
   Measured on macOS 27, two things. The lens reads inward and magnifies:
   the stripes under a 44-tall capsule's end move outward by 12 px at
   0.75 in, 8.75 at 1.75, 6.5 at 2.75, 4.6 at 3.75, 3.3 at 4.75, 2.1 at
   5.75 and 1.4 at 6.75; under a 24-tall one by 3.25 at 1.75, 2.25 at
   2.75, 1.25 at 3.75 and none at 4.75. `lensing` −12.5 over an `edge` of
   10, and −7 over 6, fit them (`bend = lensing × e²`); the band is 0.23
   of the shorter side, the lens −1.25 of the band, and the band stops at
   12 (DECISION: larger glass blurs the stripes away, so it is not
   measured). The faint lift reaching 20 to 40 px in is the light beyond
   the edge spilling in: white beside a 150-tall glass reads 142 at the
   edge, 124 at 10 px in, 112 at 20 and 104 at 40 over light glass, and
   56 at the edge to 39 at 40 over dark. The edge's own colour mixed in
   by `spill × k²`, k falling from 1 at the edge to 0 `spillWidth` in,
   fits light with 0.75 over 44 (rms 0.6 levels) and dark with 0.375
   over 100 (rms 3.1). DECISION: the width scales with the shorter side
   (0.29 light, 0.67 dark), from that one size. Mac round 5 read the
   light band again at 1x, as levels over the body 1.5, 3.5, 5.5, 8.5,
   12.5, 16.5, 20.5 and 30.5 points in: Apple 38.5, 33.5, 28.5, 23.5, 18,
   12.5, 8.5 and 4, Ljós 43, 40, 38, 34, 26, 19, 14 and 5, a band too
   bright near the edge and too long; and at 2x its two outermost device
   pixels 11 and 4 too bright (§10.4). With the spike taken out, 0.66 over
   0.24 of the side (36 points) fits it: 38.4, 35.1, 32.8, 28.5, 20.3,
   13.3, 8.6 and 1.8, and 4.4 levels off every pixel at the edge. Light
   Tinted keeps 0.29, which round 5 did not fault. Mac round 10 measured
   the spill on the sizes and container scenes too: under Clear it grows
   with the glass, none up to a shorter side of 44 (above). Still open:
   the lens past 44.
3. Dispersion: present on small controls or only on large ones? To
   measure: the same scene, the R−B offset at the rim.
4. Rim: the light direction, its width, and whether it moves with the
   pointer on macOS.
   Measured on macOS 27: a 1 px line on the top and bottom edges alike,
   +57 levels over light glass and +59 over dark at the edge pixel, none
   on the sides; it did not move in still pictures. At 2x the first
   device pixel is brighter still (+61, +62 over its neighbour), on every
   edge and following the brightness beneath: the spike (`rimSpike`).
   DECISION: it reads the picture an edge band beyond the outline.
   Round 4 (the edge scene at 2x, the left side, where the rim line is
   dark and the spike alone shows): Apple's spike reaches into the
   second device pixel, 162 over a body of about 143 in light (+19) and
   71 over 56 in dark (+15), where Ljós's half point stopped at the
   first (148 and 53, the body). Ljós's first pixel is 63 and 62 over the
   second: the second pixel is 0.30 and 0.25 of a whole one, one share
   in both appearances. The spike is 0.64 of a point wide
   (`RIM_SPIKE_WIDTH`, DECISION: 0.28 of the second pixel, between the
   two): at 2x the first pixel stays wholly lit, as it matched (Apple's
   198–202 and 115–119 against Ljós's 211 and 115), and the second
   predicts about 165 and 70; at 1x the edge pixel takes 0.64 of the
   spike, the average of 2x's two. The top and bottom are unchanged:
   the picture beyond them is black.
   Round 5 at 2x, levels over the body on the left edge's device pixels
   0, 1 and 2: Apple 96, 60, 39 light and 83, 39, 23 dark; Ljós 107, 61,
   43 and 84, 39, 22. Dark matches. Light is a flat spill of about 43
   under a spike of 64 and 18 where Apple's is a spill of 39 under 57 and
   21: its spike is dimmer than dark's (62 and 17) and reaches further
   into the second pixel, 0.38 of it against 0.28. So each appearance
   has its own (`BackdropEffect.rimSpikeWidth`): light 0.25 over 0.69 of
   a point, dark 0.28 over 0.64, and the light spill drops 4.4 (§10.2).
   Predicted light: 96, 60, 39. The top edge reads black beyond it and
   the body's colour at its edge, so neither change moves it. Still open:
   pointer and motion.
5. Fill and tint alphas per size, in light and dark mode, Clear and
   Tinted.
   Measured on macOS 27: the fills in §5's table; `.clear` 146 over the
   stripes in both appearances; `.tint(.blue)` (0, 120, 229) over white
   in light mode, nearly opaque. That is darker than `#0a84ff` laid over
   at 0.95 would make it. The blue Apple's tinted glass draws, solved
   back through 0.95 over its material (148 light, 152 dark), is
   `#0076e9` (0, 118, 233) in light mode and `#0a96ff` (10, 150, 255) in
   dark; the kit's `variants` scene passes those, and predicts (7, 120,
   229) light and (17, 150, 250) dark against Apple's (0, 120, 228) and
   (17, 151, 252); Apple's red channel is clipped at 0. Round 4 read
   Ljós's light one at (33, 134, 233): Clear's contrast fill was laid
   under the tint; a tint now replaces it as far as it is opaque (§5).
   The fill per size is no longer per tier: the shorter side moves it
   from the small material to the large (`heftFor`, §5). The styles' tint
   is systemBlue for the appearance (`#007aff`, `#0a84ff`), which
   through 0.95 misses Apple's by up to about 20 levels (its blue in
   light mode, its green in dark). Still open: the prominent
   (`.borderedProminent`) alpha, the tint per size, and whether a style
   should take the drawn blue over systemBlue.
6. The saturation and brightness of the regular material.
   Measured on macOS 27: saturation 1.6 in light mode; brightness +0.04
   light and +0.14 dark, with dark glass's highlights compressed past a
   knee (§5). Over the colours scene's bars (`#6666cc`, `#cccc66`)
   Apple's large dark glass reads (105, 106, 211) and (148, 150, 66): the
   knee bends the luma, not each channel, or the blue bar's blue would
   be 135. With the luma curve, saturation 1.4 and the fill at 0.30,
   Ljós predicts (98, 98, 188) and (137, 137, 63): the yellow's blue
   pins the saturation at 1.4, the blue bar's blue goes past white
   before the fill and is kept to it (Mac round 6, §5; 188 with a clamp
   there, 196 without), and the 7 to 11 levels of lightness still short
   fit a fill of 0.24 better than 0.30 (DECISION: the fill stays 0.30
   until the medium and large tiers are measured apart). Still open:
   that fill.
7. The threshold and hysteresis of the light/dark flip. To measure: the
   grey-ramp scene, the grey at which the label flips on the way up and
   on the way down.
   Measured on macOS 27: Apple's macOS glass does not flip over the
   ramp; it keeps the window's appearance (§6, `adaptsToContent`). Still
   open: iOS's threshold and hysteresis.
8. The shadow per size, and how much it rises over text.
   Measured on macOS 27: in dark mode 1.55 times as dark and 1.1 times
   as wide, over light and dark content alike (§5). `.clear` casts none
   in either appearance.
   Round 5: beside the left edge of the regular and tinted 140 × 100
   variants the 1 to 8 pt band darkens 2.0 levels in light and 2.8 in
   dark (Apple), 5.25 and 8.5 (Ljós). Per white column at y 80, 3 to 6
   pt out, Apple light reads −5, −4.5, −4, −3 and Ljós −13, −11, −10,
   −8; dark −7, −6.5, −5.5, −5 and −21, −18, −16, −13. 11 to 14 pt out
   both are within a level or two of nothing, so Apple's is not shorter
   sideways but weaker: 0.38 of Ljós's in light and 0.33 in dark, at
   every distance. Above the glass Apple reads about −1 at 3 pt where
   Ljós read −6; below, the two match (Apple light −10, −9, −7.5, −6 at
   2 to 8 pt). So the shadow is cast down: `shadowSides` keeps
   `S^(1 − n·ô)` of it, with `n·ô` the outline's outward direction
   along the offset, S beside (0.38 light, 0.33 dark), S² above (0.14
   and 0.11), and all of it below. Predicted: the band −2.0 and −2.8;
   above at 3 pt −0.9 light; near the bottom-left corner (y 125)
   −3.2, where Apple reads −3.5 and Ljós read −6; below unchanged.
   DECISION: the slope along the offset comes from two more samples of
   the field half a point either side, not from a normalised gradient.
   Round 9, the heights scene's five glass buttons (13 to 36 tall) over
   the colour bars, 2 to 14 pt below each at 2x: Apple casts a faint
   flat band, 1.3 to 1.9 levels (0.010 of the bar's luma) to about 7
   pt, gone by 10 to 11, the same at every size; nothing above, about
   a level for a point beside. Fitted to Ljós's shadow (the outline
   moved down, a smoothstep over ±blur): offset 9, blur 3.25, alpha
   0.010 in light (RMS 0.15 levels; 1.23 with no shadow); dark 9, 4,
   0.011. With the dark blur at 1.1 × 3.25 the dark fit is 0.19 either
   way, but 1.55 times the alpha gives 0.62, so the small tier is 1.1
   times as dark in dark mode (`shadowDark`). Ljós's first guess (blur
   6, 0.10, offset 2) read 8 to 15 levels a point below, gone by 6.
   The style sets 0.008: a colour's alpha is 8 bits, and 0.010 rounds
   to 3/255, which darkens #cc by 3 levels where Apple's darkens by 2.
   DECISION: every small glass (thumbs, pills, toolbar items) takes the
   button's shadow.
9. The spacing and bridge profile of `GlassEffectContainer(spacing: 20)`
   with a 10 px gap.
   Measured on macOS 27 (round 4): the two capsules reach into the 10 px
   gap and meet at its middle, the outline of the smooth union with
   `smooth = spacing` within 0.7 px, so a group bridges under half its
   spacing and meets at a point at half (§3). The gap's mean grey
   (x 196 to 204 around the middle row) reads Clear 139 / 150 light
   (Apple / Ljós) and 125 / 122 dark, Tinted 144 / 153 and 117 / 114.
   DECISION: the union is not changed for the light excess: Ljós's
   capsule ends read lighter over the stripes as a whole, not only in
   the gap, and the kit renders Ljós at 1x, so each neck pixel there
   is half glass; a 2x render is the next measure.
   Round 5: dark matches, but light glass shows a dark notch where
   Apple's neck is solid. On the centre row over the black stripe at
   x 196 to 199 Apple's light glass reads 156, 222, 213 and 167, Ljós's
   213, 170, 125 and 99; Apple's 2x is whole glass up to 199.0 and part
   only at 199.5. The open gap by row (y 82, 80, 78, 76, 74, 72), Apple
   / Ljós: Clear dark 1.5, 3.5, 7, 10, 10.5, 13.5 / 2, 4, 4, 8, 10, 12;
   Tinted dark 0, 2, 5, 8, 10.5, 13 / 0, 0, 1, 5, 8, 12. The union's
   outline was right; its antialiasing was not. Coverage was `0.5 − d`
   with `d` the union's value, which near a neck slopes by far less than
   1: 0.35, 0.25, 0.15 and 0.05 at x 196.5 to 199.5 on the centre row,
   so the half-pixel ramp spread over three or four pixels (coverage 1,
   0.81, 0.61 and 0.51), and through light glass over black that ramp is
   the notch (dark glass over black barely changes with it). Coverage,
   the rim line, the spike and the border now take the value over its
   slope (`Field::edge_distance`, a first-order distance; DECISION: the
   slope is floored at 0.05, the meeting pixel's own); the lens and the
   spill keep the value, as inside a merged neck the saddle's slope runs
   to nothing and the distance with it. Predicted at 1x: coverage 1, 1,
   1 and 0.65 at x 196 to 199, the light centre row about 213, 212, 208
   and 129 against Apple's 2x averaged to 1x 163, 220, 192 and 140; the
   gap by row 0, 2, 4, 6, 8 and 12, nearer Apple's Tinted than the 0, 0,
   0, 4, 8 and 10 the value gave, so the 2–3 pt of fullness just off the
   centre is the same soft ramp (`glass_mix`
   `a_merged_neck_is_solid_glass_up_to_where_the_outlines_meet`).
   Mac round 6 #4 found the neck's outline brighter either side of the
   seam: on the centre row at x 198, 200 and 201 Tinted light read 218,
   216 and 213 against Ljós's 232, 246 and 232, dark 85, 145 and 80
   against 98, 161 and 98. Apple shows its body's colour up to the seam,
   the rim line and the spike lighting none of it. Over the body, Apple's
   outline a pixel in is lifted 0.1 of Ljós's where the field slopes by
   0.15, 0.76 at 0.49 and all of it from 0.75; the outline's light now
   fades with the slope, none at 0.1 and below, all from 0.6
   (`neck_light`, `NECK_DARK`, `NECK_LIT`). Predicted at 1x: light 218,
   230 and 218, dark 84, 143 and 84 (x 200 is the seam's partly covered
   pixel, the white stripe beneath).
   Still open: the neck's profile while two shapes part.
10. The Reduce Transparency solid colour, per size and appearance.
11. The Increase Contrast border width and colour.
12. The control heights on macOS 26 (mini to extra-large) and the window
    corner radii.
13. The materialize timing curve, and the interactive scale and glow
    decay.
14. Whether the Clear/Tinted slider stores a value an app can read: a
    `defaults read -g` diff before and after moving it on the Mac.
    Measured on macOS 27: `NSGlassTintAmount`, 0 to 1 (§5). Both ends
    were measured with the reference kit's TINT pass, Apple's numbers
    fitted per end (§5's colour table, the fills, the frost); round 4
    measured the slider's three middle stops too, and each number
    follows its own fitted curve between the ends (§5, `along`).
    The 26.1 release notes name no API for it, and Apple's support pages
    call it a slider on iPhone while the 26.1 press called it a switch
    (liquid-glass-settings.md); the Mac shows which.
15. How sharp the sharp picture is.
    Measured on macOS 27 (round 4, the sizes scene at 2x): under Clear
    glass up to 44 tall the stripes keep their levels at their centres
    (249 and 153 light, 154 and 31 dark, Ljós 251 / 153 and 155 / 32),
    but one device pixel on each side of every edge moves a quarter of
    the way to the other side (232 and 159 light, 144 and 88 dark): a
    [¼, ½, ¼] blur, σ 0.707 device pixels, 0.354 points. A Gaussian of
    σ 0.4 points fits both appearances' profiles as well (error 20 light,
    11 dark). Ljós softens the sharp picture by that much on every path
    (`backdrop::SHARP_SOFTNESS`, four bilinear taps half a device pixel
    off at 2x, a quarter at 1x), so the mean over the stripes reads 200
    light and 98.5 dark at 2x (200.3 and 98.4 at 1x) against Apple's 198 and
    99 under a 64 × 24 pill and 202 and 94 under a 168 × 44 capsule.
    DECISION: this, not the flat level, was the small glass's gap: the
    levels already matched, and the stripes' mean moves only through the
    curve and the contrast fill the softened edge pixels go through.
    Mac round 5 read the 1x pictures (Apple's 2x shrunk to 1x) at 198 and
    201 light under the pill and the capsule, 98.3 and 99.8 dark, Ljós at
    201.2 and 95.8 under both: the plateaus matched again (153 / 251
    light, 32 / 155 dark), the edge pixels did not (Ljós 245 and 156
    light, 153 and 43 dark). A 1x pixel covers two device pixels at 2x,
    one moved a quarter and one not at all, so it moves an eighth: what a
    blur moves a whole pixel by grows with its sigma, not its square.
    Ljós's taps now sit 0.25 off at 1x (`backdrop::sharp_spread`, σ over
    √2 in device pixels; still half a pixel at 2x), and the model reads
    238 and 159 light, 151 and 56 dark at the edges, a mean of 200.3 and
    98.4 under both (Apple 198 and 201, 98.3 and 99.8).
