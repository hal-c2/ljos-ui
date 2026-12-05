# Liquid Glass — observable optics research (for clean-room Rust/egui imitation)

Sources: Apple HIG, Apple developer docs (SwiftUI/UIKit/AppKit), the
"Adopting Liquid Glass" overview, WWDC25 sessions 219/356/323/284/310, the
Apple newsroom release, and prose-only third-party commentary. No
third-party implementation code was read. `UNKNOWN:` = not found in allowed
sources. No `ESTIMATE` entries were needed — every number below is sourced.

---

## 1. What Liquid Glass is

**Lensing, not scattering.** "Where as previous materials scattered light,
this new set of materials dynamically bends, shapes, and concentrates light
in real time." Liquid Glass is "a new digital meta-material that dynamically
bends and shapes light," not a recreation of a physical material. The named
mechanism is **"Lensing"**: warping/bending of light through a transparent
object, used as a cue for presence/motion/form while content shows through.
[WWDC25 219, https://developer.apple.com/videos/play/wwdc2025/219/]

**Materialize/dematerialize = lensing modulation, not opacity fade.**
"Instead of fading, Liquid Glass objects materialize in and out by gradually
modulating the light bending and lensing." Confirmed in UIKit guidance:
"Always prefer setting the effect property over the alpha to ensure that the
glass dematerializes or materializes with the appropriate animation."
[WWDC25 219; WWDC25 284, https://developer.apple.com/videos/play/wwdc2025/284/]

**Motion response.** Liquid Glass "responds to interaction by instantly
flexing and energizing with light," with "an inherent gel-like flexibility."
Resting state stays "visually quiet," activating on touch. On device
lock/unlock, "lights move in space, causing light to travel around the
material, defining its silhouette"; in some cases "the lighting responds to
device motion." [WWDC25 219]

**Touch-point illumination/glow propagation.** "The material illuminates
from within as a form of feedback. Starting right under your fingertips, the
glow spreads throughout the element and onto any Liquid Glass elements
nearby." [WWDC25 219]

**Adaptive shadows.** Shadow opacity responds to what's behind: increases
over text, decreases over a solid light background. Shadows also become
"more prominent" as content scrolls underneath for extra separation.
[WWDC25 219]

**Light/dark adaptivity per layer.** "Unlike previous materials that had a
fixed light or dark appearance, each layer continuously adapts based on
what's behind it... it can also independently switch between light and
dark." Small elements (symbols/labels) flip fully light↔dark against their
background; larger elements (menus, sidebars) tonally adapt but **do not**
flip light↔dark. [WWDC25 219]
AppKit confirms the mechanism: toolbar glass can switch light/dark "if the
scrolled content is especially bright or dark," communicated to content via
the standard `NSAppearance` system. [WWDC25 310, https://developer.apple.com/videos/play/wwdc2025/310/]

**"Lift" on scroll/interaction.** "As content begins to scroll underneath a
glass element, the effect gently dissolves the content into the background,
lifting the glass visually above the moving content." Over dark content the
glass flips dark and the effect "switches to apply a subtle dimming
instead." Navigation controls specifically: formerly blended in at rest;
"Liquid Glass helps lift them, creating more separation." [WWDC25 219; WWDC25 356, https://developer.apple.com/videos/play/wwdc2025/356/]

**Size-dependent thickness/refraction.** "When glass flexes and morphs to
larger sizes... its material characteristics change to simulate a thicker,
more substantial material. It casts deeper, richer shadows, has more
pronounced lensing and refraction effects, and a softer scattering of
light." UIKit restates: "A larger size is more opaque. A smaller size is
clearer, and switches between light and dark mode automatically." [WWDC25 219; WWDC25 284]

**Chromatic bleed into shadow.** On larger elements (sidebars), "light from
colorful content nearby can subtly spill onto its surface... the light
reflects, scatters, and bleeds into the shadow as well." Exact dispersion
angle/wavelength values: UNKNOWN — no numbers published. [WWDC25 219]

**Specular highlights.** "Light sources inside of this environment shine on
the material producing highlights that respond to geometry." Called "the
highlights layer" (implying separate highlight/shadow/tint layers, not
individually enumerated beyond these three). Exact rim brightness/location/
tilt-response numbers, and any iOS-vs-macOS numeric difference: UNKNOWN —
described only qualitatively. [WWDC25 219]

**Tint — hue/brightness/saturation mapped to content.** "Selecting a color
generates a range of tones that are mapped to content brightness underneath
the tinted element... changing its hue, brightness and saturation depending
on what's behind without deviating too much from the intended color."
Compatible with all other glass behaviors. [WWDC25 219]
HIG: apply tint "sparingly," to a control's background rather than its
symbols/text, and "avoid applying tint color to more than one or two
controls on the screen at once"; small elements default to monochrome; color
should convey meaning, not be decorative. [HIG Color, https://developer.apple.com/design/human-interface-guidelines/color; WWDC25 323, https://developer.apple.com/videos/play/wwdc2025/323/]

**Dimming layer for legibility.** "To provide enough legibility for symbols
or labels, it needs a dimming layer to darken the underlying content."
`Glass.clear` is "highly translucent... needs a dimming layer" — example
applies `.background(.black.opacity(0.3))` behind `.glassEffect(.clear)`.
[WWDC25 219; https://developer.apple.com/documentation/swiftui/glass/clear]

**Accessibility effect on optics.** Increased Contrast: "makes elements
predominantly black or white and highlights them with a contrasting
border." Reduced Motion: "decreases the intensity of some effects and
disables any elastic properties for the material." [WWDC25 219]

**Small vs. large summary:** small controls/symbols fully flip light↔dark,
default monochrome, thinner material/lighter shadow; large surfaces (menus,
sidebars) tonally adapt without flipping, carry ambient color spill, and get
"thicker" material with deeper shadow and softer scattering. [WWDC25 219; HIG Color]

---

## 2. Variants

SwiftUI `Glass` struct — exact API and defaults:
- `Glass.regular` — the default. [https://developer.apple.com/documentation/swiftui/glass/regular]
- `Glass.clear` — "highly translucent... needs a dimming layer." [https://developer.apple.com/documentation/swiftui/glass/clear]
- `Glass.identity` — "content remains unaffected." [https://developer.apple.com/documentation/swiftui/glass/identity]
- `interactive(_ isEnabled: Bool = true) -> Glass`. [https://developer.apple.com/documentation/swiftui/glass/interactive(_:)]
- `tint(_ color: Color?) -> Glass`. [https://developer.apple.com/documentation/swiftui/glass/tint(_:)]
- `glassEffect(_ glass: Glass = .regular, in shape: some Shape = DefaultGlassEffectShape()) -> some View` — default `.regular` in a **Capsule**; bounds include the view's padding. [https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:)]

No separate "prominent" case on `Glass` itself — prominence is a *button
style*: `PrimitiveButtonStyle.glass` ("applies a Liquid Glass effect based on
the button's context"; in tvOS applies regardless of focus) and
`PrimitiveButtonStyle.glassProminent` ("similar to the `borderedProminent`
style"). [https://developer.apple.com/documentation/swiftui/primitivebuttonstyle/glass, .../glassprominent]

UIKit: `UIButton.Configuration.glass()` / `.prominentGlass()` (tinted with
app tint color) [WWDC25 284]; the Adopting Liquid Glass overview also names
`clearGlass()`/`prominentClearGlass()` configuration constructors.
[https://developer.apple.com/documentation/technologyoverviews/adopting-liquid-glass]
Custom views: `UIGlassEffect`: `init(style:)`, `enum Style`, `isInteractive:
Bool`, `tintColor: UIColor?`. [https://developer.apple.com/documentation/uikit/uiglasseffect]

AppKit: `NSGlassEffectView.Style` has only `.clear` and `.regular` — no
`.identity`/`.interactive` case; interactivity is the separate
`effectIsInteractive: Bool` property. [https://developer.apple.com/documentation/appkit/nsglasseffectview/style-swift.enum; https://developer.apple.com/documentation/appkit/nsglasseffectview]
Control prominence on AppKit is `tintProminence`, four cases: `automatic`,
`none`, `secondary` (subdued), `primary` (most prominent) — also usable on
sliders for the track-fill color. [WWDC25 310]
Button material: the **glass bezel style** replaces the standard button
backing with Liquid Glass, compatible with the existing `bezelColor`
property. [WWDC25 310]

---

## 3. Containers and morphing

**Why containers exist.** "The glass material reflects and refracts light,
picking colors from nearby content... achieved by sampling content from an
area larger than itself. However, glass can not sample other glass, so
having nearby glass elements in different containers will result in
inconsistent behavior." A shared container lets elements share their
sampling region — and in AppKit this "also improves the performance...
since it only needs one sampling pass for the entire group." [WWDC25 323, https://developer.apple.com/videos/play/wwdc2025/323/; WWDC25 310]

**`GlassEffectContainer<Content>`** (SwiftUI): `init(spacing: CGFloat?,
content:)`. "Higher spacing = sooner blending" — spacing is a merge
threshold, not a fixed gap. [https://developer.apple.com/documentation/swiftui/glasseffectcontainer]
UIKit: `UIGlassContainerEffect.spacing` — "as long as there is space between
them, they appear as two separate views... closer, they start merging like
small droplets of water." AppKit: `NSGlassEffectContainerView.spacing`
controls when shapes "meld together based on their proximity." [WWDC25 284; WWDC25 310]

**Documented default spacing values:**
- `NSGlassEffectContainerView.spacing` default = **0** — "sufficient for
  batch processing... while avoiding distortion and merging effects for
  other views in close proximity." [https://developer.apple.com/documentation/appkit/nsglasseffectcontainerview/spacing]
- `UIGlassContainerEffect.spacing` default: UNKNOWN — property documented,
  no default numeric value stated. [https://developer.apple.com/documentation/uikit/uiglasscontainereffect]
- SwiftUI `GlassEffectContainer(spacing:)` example code uses `10.0`, but this
  is example code, not a stated default. [https://developer.apple.com/documentation/swiftui/view/glasseffecttransition(_:)]

**Morph via shared identity.** `glassEffectID(_ id: (some Hashable &
Sendable)?, in namespace: Namespace.ID) -> some View` — matching ids across a
state change morph instead of cut. "When expanding my badges, I get this
wonderful fluid morphing!" [https://developer.apple.com/documentation/swiftui/view/glasseffectid(_:in:); WWDC25 323]

**Union.** `glassEffectUnion(id:namespace:) -> some View` — "All Liquid
Glass effects with the same shape and Liquid Glass variant will be combined
into a single shape." [https://developer.apple.com/documentation/swiftui/view/glasseffectunion(id:namespace:)]

**Transition customization.** `glassEffectTransition(_ transition:
GlassEffectTransition) -> some View`, used with `glassEffect(_:in:)` and
`GlassEffectContainer` together to control add/remove transitions (example:
pencil↔note icon swap inside `GlassEffectContainer(spacing: 10.0)`).
[https://developer.apple.com/documentation/swiftui/view/glasseffecttransition(_:)]

**Materialize/dematerialize in custom UIKit views.** "Glass appears using a
special materialize animation." Avoid `UIVisualEffectView` alpha < 1 —
causes an offscreen render-combine pass that makes effects look wrong or
disappear; set the `effect` property to `nil`/non-nil instead of animating
alpha. [WWDC25 284; https://developer.apple.com/documentation/uikit/uivisualeffectview]

**AppKit container semantics.** `NSGlassEffectContainerView` has
`contentView` and `spacing`; grouped elements "fluidly join and separate
using a liquid visual effect," and "the adaptive appearance of the glass is
shared across the grouped elements" for a uniform look. [WWDC25 310; https://developer.apple.com/documentation/appkit/nsglasseffectcontainerview]

---

## 4. Shapes and sizes

**Three shape types (exact definitions).** "Fixed shapes have a constant
corner radius. Capsules use a radius that's half the height of the
container. And concentric shapes calculate their radius by subtracting
padding from the parent's [radius]." [WWDC25 356]

**Capsule is the default** for `glassEffect(_:in:)`'s shape param and for
custom-view glass in UIKit ("by default, the glass is in a capsule shape").
Bordered buttons default to capsule "harmonious with the curved corners of
the new design." [https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:); WWDC25 284; WWDC25 323]

**Concentricity.** "By aligning radii and margins around a shared center,
shapes can comfortably nest within each other... views are mathematically
centered when it makes sense — and subtly offset when it doesn't." A corner
is *concentric* relative to a container's corner "when the corner's radius
shares a common center with the containing shape's rounded corner radius."
[WWDC25 356; https://developer.apple.com/documentation/swiftui/concentricrectangle]

**`ConcentricRectangle` (SwiftUI).** Default `init()`: every corner
individually concentric with the container. Corner styles (`Edge.Corner.
Style`): concentric, `concentric(minimum:)` (forces a non-zero radius — a
far corner's calculated radius "may be zero," hence this fallback), `fixed(
_:)`, or squared. Works automatically against system views, or a custom
`containerShape(_:)` conforming to `RoundedRectangularShape` (`Circle`,
`Rectangle`, `RoundedRectangle`, `Capsule`); otherwise falls back to an inset
`ContainerRelativeShape`. [https://developer.apple.com/documentation/swiftui/concentricrectangle]
Session name for the general-purpose corner API: `containerConcentric`,
passed to a rectangle's `corner` parameter, so "the shape will automatically
match its container across different displays and window shapes." [WWDC25 323]
UIKit equivalent: `.containerRelative` `cornerConfiguration` — radius
increases approaching the container's corner, decreases moving away, to
maintain concentricity automatically. [WWDC25 284]
Worked example (Notes format sheet): fixed-radius top corners + concentric
bottom corners — `ConcentricRectangle(uniformTopCorners: .fixed(24.0),
uniformBottomCorners: .concentric)`. [https://developer.apple.com/documentation/swiftui/concentricrectangle]

**macOS control sizes.** Mini through large, plus new **extra-large** in
macOS Tahoe ("ideal for showcasing the most prominent actions"). Mini/small/
medium retain rounded-rectangle shape (density); large and extra-large use
capsule shape. Mini/small/medium are "slightly taller" than previous macOS
releases (no exact point delta published) for label breathing room and
larger click targets. Compatibility escape hatch:
`prefersCompactControlSizeMetrics` on `NSView` restores old heights for
dense layouts (inspectors, popovers). [WWDC25 310; WWDC25 356]
Exact point values for "slightly taller" heights or capsule button heights:
UNKNOWN — direction stated, no numbers in any allowed source found.

**macOS window corner radius.** "Windows now have a softer, more generous
corner radius, which varies based on the style of window. Windows with
toolbars now use a larger radius... designed to wrap concentrically around
the glass toolbar elements, scaling to match the size of the toolbar.
Titlebar-only windows retain a smaller corner radius." No exact point values
given for either radius. [WWDC25 310]
Layout-avoidance API: `NSView.LayoutRegion` — an area like the safe area but
with built-in corner avoidance, with optional horizontal/vertical "corner
adaptation" insets. [WWDC25 310]

**Scroll edge effect — soft vs. hard.** "Soft is the default... especially
on iOS and iPadOS... works well for interactive elements... using Liquid
Glass. Hard is mostly used on macOS. It creates a stronger, more opaque
boundary—ideal for interactive text, controls without backgrounds, or
pinned table headers." Avoid mixing/stacking the two; one effect per view,
though split-view panes may each have their own (kept consistent in
height). [WWDC25 356]
API: `scrollEdgeEffectStyle(_ style: ScrollEdgeEffectStyle?, for edges:
Edge.Set) -> some View`; "by default, a scroll view renders an automatic
edge effect." Described elsewhere as "a subtle blur and fade effect applied
to content under system toolbars"; apps should remove custom
darkening/backgrounds behind bars, which interferes with it; dense UIs can
tune sharpness with this modifier. [https://developer.apple.com/documentation/swiftui/view/scrolledgeeffectstyle(_:for:); WWDC25 323]

**Background extension effect.** `backgroundExtensionEffect() -> some View`:
duplicates the view into mirrored copies placed around it on any
safe-area edge, with a blur applied on top; clips to prevent the copies
from overlapping each other. Intended for single-instance hero/background
content extending under a sidebar/inspector. [https://developer.apple.com/documentation/swiftui/view/backgroundextensioneffect()]
UIKit: `UIBackgroundExtensionView`; AppKit: `NSBackgroundExtensionView`.
[https://developer.apple.com/documentation/technologyoverviews/adopting-liquid-glass]

---

## 5. Per-control usage list

**IS glass:** toolbars/nav bars (float above content; iOS/iPadOS/macOS)
[WWDC25 323, 284, 310] · tab bars, with `tabBarMinimizeBehavior`
(e.g. `.onScrollDown`) to recede on scroll [WWDC25 323] · sidebars
(floating pane; remove any `NSVisualEffectView` from a sidebar — "the
legacy sidebar material is no longer necessary") [WWDC25 323, 310] ·
inspectors (edge-to-edge, more subtle layering than sidebars) [WWDC25 323,
310] · sheets (partial-height sheets inset by default with a glass
background, transitioning to opaque/anchored at full height; "increased
corner radius") [WWDC25 323; Adopting Liquid Glass overview] · menus,
alerts, popovers, dialogs, action sheets — all "flow smoothly out of liquid
glass controls," with dialogs/sheets able to morph out of their presenting
button via a navigation zoom transition; action sheets now originate from
the triggering element, not the screen bottom, and allow background
interaction [WWDC25 323; Adopting Liquid Glass overview] · search fields
(own glass surface) [WWDC25 323] · standard controls: buttons, toggles,
segmented pickers, sliders (thumb + fill), tab accessories [WWDC25 323,
284] · custom developer views via `glassEffect`/`UIGlassEffect`/
`NSGlassEffectView`.

**NOT glass / "no glass on glass":**
- Glass cannot sample other glass directly — independent glass surfaces
  must share a container, never nest/overlap uncontained. [WWDC25 323, 310]
- AppKit: "Non-interactive items like custom titles and status indicators
  should avoid the glass material" (example: informational toolbar text
  "almost looks like a button" with glass backing) — remove via
  `NSToolbarItem.isBordered = false`. [WWDC25 310]
- Don't add custom backgrounds behind bars/sheets/toolbars —
  `UIBarAppearance`/`backgroundColor` "interferes with the glass
  appearance"; remove `presentationBackground` customizations on sheets.
  [WWDC25 284, 323]
- Don't group a symbol-only control with a text button in one background —
  risks being read as a single button. [WWDC25 356]
- Liquid Glass is explicitly distinct from `UIBlurEffect` and is "designed
  to be an interactive layer" — "limit Liquid Glass to the most important
  elements of your app." [WWDC25 284]
- AppKit: apply the material directly to the control, never to an inner
  child view, and never place `NSGlassEffectView` as a background sibling.
  [WWDC25 356, 310]

**Toolbar grouping (UIKit, exact rule).** Items auto-group: image buttons
share a background with other image buttons; multi-item button groups share
backgrounds; text buttons, system Done/Close, and prominent-style buttons
get **separate** glass backgrounds. `UIBarButtonItem.fixedSpace(_:)` /
SwiftUI `ToolbarSpacer` force a group break; `sharedBackgroundVisibility`
removes an item from grouping with no background at all. [WWDC25 284, 323]
AppKit groups automatically by control-view type; override with
`NSToolbarItemGroup` or spacers. [WWDC25 310]

**Platform-scoped caveats (confirmed via context, not general facts):**
tvOS — glass appears on focus only, on Apple TV 4K 2nd-gen+ (older devices
keep current appearance); watchOS — "changes are minimal... appear
automatically even if you don't build against the latest SDK." [Adopting
Liquid Glass overview — Platform considerations, https://developer.apple.com/documentation/technologyoverviews/adopting-liquid-glass]
The HIG's visionOS button-size table (Mini 28pt/Small 32pt/Regular 44pt/
Large 52pt/Extra-large 64pt) and tvOS tab-bar dimensions (68pt height/46pt
top edge) are platform-specific, **not** general Liquid Glass constants —
flagged here to avoid misattribution. [HIG Buttons/Tab bars, https://developer.apple.com/design/human-interface-guidelines/buttons, .../tab-bars]

---

## 6. Legibility and adaptivity

**Vibrancy.** "SwiftUI automatically uses a vibrant text color that adapts
to maintain legibility against colorful backgrounds... the tint also uses a
vibrant color that adapts to the content behind it." UIKit: "Tinted glass
color automatically adapts to a vibrant version." [WWDC25 323, 284]

**Symbol/text light-dark switching (from §1).** Small elements fully flip
light↔dark against their background for max contrast; large elements adapt
tone only. [WWDC25 219]

**Monochrome icons.** "Icons use monochrome rendering in more places,
including in toolbars... reduces visual noise, emphasizes your app's
content, and maintains legibility." Tint only to convey meaning. Menus
should favor symbols for recognition, but use one symbol to introduce a
group of related text actions rather than icon variants per action.
[WWDC25 323, 356]

**Interactive scaling/bouncing/shimmering.** "Glass reacts to user
interaction by scaling, bouncing, and shimmering, matching the effect
provided by toolbar buttons and sliders" — enabled via `.interactive`
(SwiftUI) / `isInteractive` (UIKit/AppKit). [WWDC25 323]

**Dimming/modality.** Pair glass with a dimming layer for interrupting/
modal tasks; parallel tasks instead get "natural separation" without
dimming. Dragging a sheet upward: glass "subtly recedes, becoming more
opaque and gently growing in size to signal a deeper level of engagement."
[WWDC25 356]

**Accessibility, exact stated effects.** Increased Contrast → predominantly
black/white elements with a contrasting border. Reduced Motion → reduced
effect intensity, elastic properties disabled. [WWDC25 219]
Reduced Transparency's specific mechanical effect on glass (e.g. opacity
floor): UNKNOWN — named as relevant in HIG Materials' general accessibility
guidance, no Liquid-Glass-specific numeric/mechanical description found.
[HIG Materials, https://developer.apple.com/design/human-interface-guidelines/materials]

**Small vs. large (legibility framing).** Small: full light/dark flip,
monochrome default, most reliant on dimming/vibrancy. Large: tonal
adaptation only, ambient tint spill allowed, thicker material/deeper shadow,
legibility handled via scroll-edge effects and dimming rather than a hard
flip. [WWDC25 219]

---

## 7. Flutter / other cross-platform — prose only, no code read

**Tracking issue.** Flutter's own docs list native iOS 26 Liquid Glass
support as not yet implemented, citing flutter/flutter issue **#170310**
directly as the tracking issue. [https://docs.flutter.dev/platform-integration/ios/ios-latest, https://github.com/flutter/flutter/issues/170310]
A secondary community write-up describes #170310 as requesting a Liquid
Glass widget set with OS-version adaptive styling and fallbacks, reporting
300+ reactions — this count is unverified against the live issue.
[https://dev.to/subhanumajumder/is-ios-26s-liquid-glass-as-big-a-deal-for-flutter-as-were-making-it-out-to-be-55k2]

**Why it's hard — prose from third-party package docs (doc text only; their
shader/widget code was not read):**
- Shader-based glass is computationally heavy and "may not perform well
  across hardware"; one package ships a `FakeGlass` mode that skips shaders
  for plain backdrop filters, and notes the shader path needs Impeller
  because Skia doesn't support it. [liquid_glass_renderer docs, https://pub.dev/documentation/liquid_glass_renderer/latest/]
- Shape geometry gets rasterized into GPU textures for shader sampling;
  packages report memory spikes during shape-change animation because
  Flutter can't dispose those textures promptly, citing engine issue
  **flutter/flutter#138627**. [just_liquid_glass, https://pub.dev/packages/just_liquid_glass; glass_mt, https://pub.dev/packages/glass_mt]
- "A fragment shader inside a backdrop filter is handed the whole screen
  rather than the element's texture" — no direct access to just the
  element's own geometry — hence a shader-free `BackdropFilter` tier plus a
  separate custom-shader "liquid" tier. [fluid_glass, https://pub.dev/packages/fluid_glass]
- Stacking one shader-based glass filter atop another backdrop filter can
  read a **stale previous-frame backdrop** on physical iPhones, cited as
  engine issue **flutter/flutter#187820**; one package treats "one capture
  per layer" as a hard rule. [glass_forge, https://pub.dev/packages/glass_forge]
- One package recommends composing Flutter's built-in blur filter in the
  filter chain instead of a hand-written multi-tap blur in a custom shader,
  since the built-in pass is faster. [fresnel_shader, https://pub.dev/packages/fresnel_shader]
- One package recommends grouping glass shapes sharing settings into a
  single rendering layer, since many separate layer objects are expensive —
  a cross-platform analogue of Apple's own container sampling-sharing
  requirement (§3). [glass_mt, https://pub.dev/packages/glass_mt]

---

## All URLs used

1. https://developer.apple.com/design/human-interface-guidelines/materials
2. https://developer.apple.com/design/human-interface-guidelines/color
3. https://developer.apple.com/design/human-interface-guidelines/toolbars
4. https://developer.apple.com/design/human-interface-guidelines/tab-bars
5. https://developer.apple.com/design/human-interface-guidelines/sidebars
6. https://developer.apple.com/design/human-interface-guidelines/sheets
7. https://developer.apple.com/design/human-interface-guidelines/buttons
8. https://developer.apple.com/design/human-interface-guidelines/sliders
9. https://developer.apple.com/design/human-interface-guidelines/toggles
10. https://developer.apple.com/design/human-interface-guidelines/steppers
11. https://developer.apple.com/design/human-interface-guidelines/popovers
12. https://developer.apple.com/design/human-interface-guidelines/menus
13. https://developer.apple.com/design/human-interface-guidelines/layout
14. https://developer.apple.com/documentation/technologyoverviews/liquid-glass
15. https://developer.apple.com/documentation/technologyoverviews/adopting-liquid-glass
16. https://developer.apple.com/documentation/swiftui/glass
17. https://developer.apple.com/documentation/swiftui/glass/regular
18. https://developer.apple.com/documentation/swiftui/glass/clear
19. https://developer.apple.com/documentation/swiftui/glass/identity
20. https://developer.apple.com/documentation/swiftui/glass/interactive(_:)
21. https://developer.apple.com/documentation/swiftui/glass/tint(_:)
22. https://developer.apple.com/documentation/swiftui/glasseffectcontainer
23. https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:)
24. https://developer.apple.com/documentation/swiftui/view/glasseffectid(_:in:)
25. https://developer.apple.com/documentation/swiftui/view/glasseffectunion(id:namespace:)
26. https://developer.apple.com/documentation/swiftui/view/glasseffecttransition(_:)
27. https://developer.apple.com/documentation/swiftui/view/backgroundextensioneffect()
28. https://developer.apple.com/documentation/swiftui/view/scrolledgeeffectstyle(_:for:)
29. https://developer.apple.com/documentation/swiftui/concentricrectangle
30. https://developer.apple.com/documentation/swiftui/primitivebuttonstyle/glass
31. https://developer.apple.com/documentation/swiftui/primitivebuttonstyle/glassprominent
32. https://developer.apple.com/documentation/uikit/uiglasseffect
33. https://developer.apple.com/documentation/uikit/uiglasscontainereffect
34. https://developer.apple.com/documentation/uikit/uivisualeffectview
35. https://developer.apple.com/documentation/appkit/nsglasseffectview
36. https://developer.apple.com/documentation/appkit/nsglasseffectview/style-swift.enum
37. https://developer.apple.com/documentation/appkit/nsglasseffectview/contentview
38. https://developer.apple.com/documentation/appkit/nsglasseffectcontainerview
39. https://developer.apple.com/documentation/appkit/nsglasseffectcontainerview/spacing
40. https://developer.apple.com/videos/play/wwdc2025/219/ (Meet Liquid Glass)
41. https://developer.apple.com/videos/play/wwdc2025/356/ (Get to know the new design system)
42. https://developer.apple.com/videos/play/wwdc2025/323/ (Build a SwiftUI app with the new design)
43. https://developer.apple.com/videos/play/wwdc2025/284/ (Build a UIKit app with the new design)
44. https://developer.apple.com/videos/play/wwdc2025/310/ (Build an AppKit app with the new design)
45. https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/
46. https://docs.flutter.dev/platform-integration/ios/ios-latest
47. https://github.com/flutter/flutter/issues/170310
48. https://dev.to/subhanumajumder/is-ios-26s-liquid-glass-as-big-a-deal-for-flutter-as-were-making-it-out-to-be-55k2
49. https://pub.dev/documentation/liquid_glass_renderer/latest/
50. https://pub.dev/packages/just_liquid_glass
51. https://pub.dev/packages/glass_mt
52. https://pub.dev/packages/fluid_glass
53. https://pub.dev/packages/glass_forge
54. https://pub.dev/packages/fresnel_shader
