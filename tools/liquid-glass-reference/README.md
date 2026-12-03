<!-- Sources: docs/research/liquid-glass.md §5 and §10; scenes.json; run.sh; diff.py;
     https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:);
     https://developer.apple.com/documentation/screencapturekit -->
# Liquid Glass reference

A SwiftUI app that draws Apple's Liquid Glass in nine fixed scenes, the same
nine scenes in Ljós, and a script that puts the two side by side and measures
the open unknowns of `docs/research/liquid-glass.md` §10. **All of it is written
and none of it has been run**: see "What to expect to break" at the end.

| File | What |
|---|---|
| `Package.swift`, `Sources/GlassReference/` | the SwiftUI app (`swift run glass-reference`) |
| `scenes/*.qml` | the same scenes in Ljós's dialect; `Glass.qml` holds the §5 tier numbers |
| `scenes.json` | the geometry all three share (sizes, glass rectangles, the ramp's grid, the bars) |
| `diff.py` | pairs the pictures, writes diff pictures and a Markdown report |
| `run.sh` | runs everything on a Mac |

The scenes (window sizes in logical pixels; every scene fills its window with
its own opaque backdrop, because glass composites what is behind it):

| Scene | Size | Shows | Settles |
|---|---|---|---|
| `stripes` | 400×300 | 4 px black/white stripes under a medium glass rectangle | §10.1 blur |
| `edge` | 400×300 | a white band ending 4 px before the glass's left edge | §10.2 lens, §10.3 dispersion |
| `ramp` | 400×300 | a grey ramp 0..255 with 23 small glass capsules, each labelled | §10.5 fill, §10.6 brightness, §10.7 flip |
| `colors` | 400×300 | eight mid-saturation bars under glass | §10.6 saturation |
| `container` | 400×300 | two capsules 10 px apart in `GlassEffectContainer(spacing: 20)`, and two in spacing 4 | §10.9 bridge |
| `sizes` | 640×300 | a mini-button-sized, a toolbar-group-sized and a sheet-sized glass shape | §5's tier table, §10.1, §10.8 shadow |
| `variants` | 400×300 | `.regular`, `.clear`, `.regular.tint(.blue)`, `.regular.interactive()` | §10.5 Clear and tint alphas, §10.13 |
| `controls` | 480×360 | Button(.glass), `.glassProminent`, Menu, Toggle, Slider, segmented Picker, a toolbar of glass buttons | looks: ΔE of the whole picture |
| `heights` | 400×200 | glass buttons at mini, small, regular, large, extraLarge | §10.12 heights (printed) |

## What you need

- A Mac on **macOS 26** (Tahoe) or later: the glass API starts there.
- **Xcode 26** or its command line tools (`xcode-select --install`), for Swift 6.2: `swift --version`.
- **Python 3** with **Pillow**: `python3 -m pip install --user pillow`.
- Ljós built from this branch: `mise run setup` once, then `mise run build --release`. The binary is `target/release/ljos`; `run.sh` looks there, then on `PATH`, or take `LJOS=/path/to/ljos`.
- A display you can leave alone while it runs: each scene opens a real window for two seconds. Do not touch the mouse or keyboard; a Retina display is fine (pictures are brought to logical pixels).

## Steps

1. **List the scenes.** `cd tools/liquid-glass-reference && swift run glass-reference --list`. The first build downloads nothing and takes a minute.
2. **Build Ljós.** From the repository root: `mise run build --release`.
3. **Allow screen capture, once.** The app takes its own picture with ScreenCaptureKit, which needs the permission. Run one snapshot by hand: `swift run glass-reference --scene stripes --snapshot /tmp/s.png`. macOS asks; allow your terminal under *System Settings → Privacy & Security → Screen & System Audio Recording*, then **quit the terminal and open it again**. Open `/tmp/s.png`: the scene, with glass in the middle, no desktop behind it.
4. **Look at it first.** `swift run glass-reference --scene variants` (no `--snapshot`) stays open. `--appearance light|dark|system` picks the look. The same scene in Ljós: `ljos run scenes/VariantsScene.qml` from this directory. Press the interactive rectangle in Apple's window: that is §10.13, for a person.
5. **The normal run.** `./run.sh`. It flips System Settings to Light, takes every scene in both apps, flips to Dark, does it again, puts the setting back, and writes `out/default/report.md` (also printed). The pictures are in `out/default/{apple,ljos,diff}/`. Each diff picture is three panels: Apple | Ljós | ΔE × 8. The first time the script flips the appearance, macOS asks to let the terminal control System Events: allow it, or run with `FLIP_SYSTEM=0` and flip by hand (`FLIP_SYSTEM=0 LABEL=light ./run.sh`, then again with dark and `LABEL=dark`).
6. **The settings runs.** Each flips one thing in System Settings and runs again into its own directory with `TAG`. Use `FLIP_SYSTEM=0` and `LABEL=light` (a settings run is one appearance; do a second with dark if the first shows a difference). Put every setting back afterwards. Both apps read the Mac's own setting, so there is nothing to tell Ljós.

   | Run | Flip in System Settings | Command | Settles |
   |---|---|---|---|
   | Reduce transparency | Accessibility → Display → **Reduce transparency** on | `TAG=reduce-transparency FLIP_SYSTEM=0 LABEL=light ./run.sh` | §10.10: the solid colour (the "mean RGB inside" rows; the stripes' contrast should be 0) |
   | Increase contrast | Accessibility → Display → **Increase contrast** on | `TAG=increase-contrast FLIP_SYSTEM=0 LABEL=light ./run.sh` | §10.11: open `stripes-light.png` of Apple's, zoom to the glass's edge, read the border's width and colour with Digital Color Meter |
   | Reduce motion | Accessibility → Display → **Reduce motion** on | `TAG=reduce-motion FLIP_SYSTEM=0 LABEL=light ./run.sh` | nothing in a picture; this run is for §10.13 by eye: press the interactive rectangle |
   | Clear | Appearance → Liquid Glass → **Clear** | `TAG=clear FLIP_SYSTEM=0 LABEL=light ./run.sh` | §10.5 Clear: the `ramp` offset and gain, the `stripes` contrast |
   | Tinted | Appearance → Liquid Glass → **Tinted** (and move its slider to a known end; write down which) | `TAG=tinted FLIP_SYSTEM=0 LABEL=light ./run.sh` | §10.5 Tinted, and §7's "adds 0.20 to the fill alpha" |

   `LJOS_LIQUID_GLASS=0|1` and `LJOS_GLASS_LOOK=tinted` are read by Ljós too; set them on the command line when Ljós does not follow the system by itself.
7. **§10.14, by hand.** `defaults read -g > /tmp/before.txt`, move the Clear/Tinted slider in System Settings, `defaults read -g > /tmp/after.txt`, then `diff /tmp/before.txt /tmp/after.txt`. A changed key is the answer; no change means an app cannot read it. Do the same with `defaults read com.apple.universalaccess` and `defaults read com.apple.WindowManager`.
8. **The control heights, §10.12.** `out/default/report.md` is not where they are: `run.sh` prints the `SIZE button.glass controlSize=… W H` lines of both apps after the scenes. Apple's give the five sizes of macOS 26; Ljós's has the regular one for now.

## Reading the report

Per scene and appearance there are two tables.

**ΔE** (CIE76 in sRGB). *inside the glass* is the shape's own pixels; *outside* is the rest of the picture, shadows and halo included. 0 is identical; about 2.3 is just visible; anything above 10 you see at once. Open the diff picture to see *where*: a bright ring means the rim or the lens differs, a flat patch means the fill or the blur does. Mean says how far, max says how bad the worst pixel is; read the mean first, because the rim's anti-aliasing alone sets the max.

**Measures**, with Apple's number, Ljós's, and the §10 unknown it settles. The number you copy into the spec is Apple's; Ljós's is what to bring in line.

| Row | Meaning | Caveat |
|---|---|---|
| *stripe contrast kept* | the period-8 part of the stripes that survives, 1 = untouched | the glass's fill also lowers it |
| *effective blur σ px* | the gaussian σ that would leave that contrast: σ = √(−ln r · 64 / 2π²) | read it as an **effective** σ. "≥ 4.14 (stripes gone)" means the blur is above what 4 px stripes can show; the `edge` scene's reach then bounds it. The small tier's lens zone covers all of its 24 px height, so its σ reads high |
| *3rd harmonic / gaussian's prediction* | about 1 when the blur is gaussian | only shown when the contrast is above 0.7 (otherwise the harmonic is below the 8-bit noise) |
| *lens reach px* | how many px inside the left edge the picture is lifted by the white 4 px outside | includes the blur's own bleed; compare the two apps, not the number to a lens radius |
| *R minus B lift centroid px* | red's and blue's lift sit at different depths: dispersion | 0 means none; the sign says which colour reaches farther |
| *glass grey = gain · beneath + offset* | a straight line through the ramp capsules | for white fill α over no brightness change: α ≈ offset / 255 and gain ≈ 1 − α. A large *rms residual* means the glass is not a straight mapping (the lens or a curve): say so in the spec |
| *label flip (grey beneath)* | the grey under a capsule where its label changes from light text to dark | the resolution is the gap named in brackets (10 levels); the hysteresis needs a person (below) |
| *chroma kept*, *the saturation* | how much of the bars' colour survives; divided by the ramp's gain it is the saturation boost | two apps' numbers compare; the absolute one is only as good as the gain |
| *share of the gap's height that is glass*, *verdict* | the container's bridge: 1 = glass fills the gap top to bottom; < 0.2 = apart | spacing 20 should bridge and spacing 4 not; if both bridge or neither, the merge distance is not what it seems |
| *darkening N–M px outside the left edge* | the shadow: levels below the stripes' own mean | zero means no shadow on that band; bigger magnitude is darker |

**Hysteresis (§10.7) is the one thing a still picture cannot give.** Run `swift run glass-reference --scene ramp`, and drag a window of a light page and then a dark page under a capsule by hand while watching its label; note the grey it flips at going up and going down.

## What each scene updates in `docs/research/liquid-glass.md`

Take Apple's numbers from the report, change the spec, then change `Glass.qml` and the style's tier numbers in the same commit, and run again until the ΔE falls.

| Scene and row | §10 unknown | The number to update in §5 |
|---|---|---|
| `stripes`, `sizes`: effective blur σ | 1 | the tier table's **blur** column, one value per tier; Clear's "a third" if `variants` shows another ratio |
| `edge`: lens reach, peak | 2 | **lensing** and **edge** columns |
| `edge`: R minus B centroid | 3 | **dispersion** column (0 for a tier that shows none) |
| `ramp`: offset, gain; `variants` and `stripes`: mean luminance and RGB inside | 5, 6 | **fill (light / dark)** alphas; the **brightness** bullet; **Clear halves fill**; **Tinted adds 0.20** |
| `colors`: the saturation | 6 | the **Saturation** bullet (1.6 light, 1.4 dark) |
| `ramp`: label flip | 7 | the flip threshold of `contentIsDark` (§6 table), and its hysteresis once measured by hand |
| `sizes`, `stripes`: darkening bands | 8 | the **shadow (blur, alpha)** column and "×1.5 over dark content" (draw dark text on the stripes' white to measure that) |
| `container`: share and verdict | 9 | the `BackdropGroup` spacing the style passes for `GlassEffectContainer(spacing: 20)` |
| `reduce-transparency` run | 10 | `fallbackColor` per tier and appearance |
| `increase-contrast` run | 11 | the border width and colour |
| `heights` lines | 12 | the control heights in §5 ("slightly taller": by how much) |
| `variants` by hand | 13 | the materialize curve and the interactive scale and glow decay: record the screen, count frames |
| `defaults` diff | 14 | §7: whether the Clear/Tinted slider is readable |
| 4 (rim: light direction, width, does it follow the pointer) | | not measured here: read it off the diff pictures of `stripes` and `edge` (is the bright rim top-left?) and move the pointer over Apple's window by hand |

## DECISIONs

- Pictures are taken by **ScreenCaptureKit** (`SCScreenshotManager`) on the window alone, in sRGB: `CGWindowListCreateImage` is gone from the macOS 15 SDK and `cacheDisplay` does not capture what the window server composes. It costs the Screen Recording permission (step 3).
- The window is **borderless**, so pictures are exactly the scene; `controls` therefore has a toolbar of glass buttons in a `GlassEffectContainer`, not an `NSToolbar`.
- **ΔE is CIE76** (plain Lab distance), luminance is Y' = 0.299 R + 0.587 G + 0.114 B.
- **Pillow only** beyond the standard library; no numpy: the loops are small.
- `Glass.qml` **copies the §5 numbers** instead of reading `MacOSTheme.glass`, so the primitive is measured; `controls` is the scene that draws the style. Change both together.
- The system appearance is flipped through **System Events** so both apps see the same thing.
- The tint is blue at **alpha 0.35** in Ljós (Apple publishes none); Apple's is `.tint(.blue)`.

## What to expect to break

Least sure first:

1. `ControlsScene.qml` and `HeightsScene.qml` name controls as the dialect doc lists them (`TabBar` for the segmented picker, `ComboBox` for the menu, `highlighted` for the prominent button). If the macOS style names them differently, `ljos render` says so in `out/default/ljos/controls-light.log`; fix the name, not the diff.
2. Whether `ljos render` follows the system's light/dark (the macOS style reading it) when it has no window. If every dark Ljós picture looks light, the style is not reading it: run the dark pass with the dark palette set in the scene, or tell the lead.
3. `Glass.qml`'s `palette.window.hslLightness`, `match` inside bindings, and `rgba(…)` as the dialect doc spells them. `BackdropEffect` and `BackdropGroup` do not exist until the lead's branch has them.
4. `Package.swift` with `.macOS("26.0")` and Swift 6.2, `SCStreamConfiguration.colorSpaceName` and `ignoreShadowsSingleWindow`; `Glass.regular.tint(.blue).interactive()` and `.extraLarge` as Xcode 26 spells them. A compile error names the line.
5. The stripes' σ stops at about 4 px (above that, the stripes are gone): the larger tiers' blur may need the `edge` scene instead.
6. `diff.py` was exercised only on synthetic pictures made on Linux (a gaussian blur with Pillow), where it read the stripes' σ, the ramp's line and the flip back correctly; the SwiftUI app, `run.sh` and the QML have never run.
