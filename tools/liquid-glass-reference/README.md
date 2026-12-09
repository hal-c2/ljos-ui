<!-- Sources: docs/research/liquid-glass.md §5 and §10; scenes.json; run.sh; diff.py;
     https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:);
     https://developer.apple.com/documentation/screencapturekit -->
# Liquid Glass reference

A SwiftUI app that draws Apple's Liquid Glass in fixed scenes, the same
scenes in Ljós, and a script that puts the two side by side and measures
the open unknowns of `docs/research/liquid-glass.md` §10. It has run on macOS 27
with Xcode 27 (PR #942, the `shots/pr-942-mac` branch); "What is left" at the
end names what it still cannot do.

| File | What |
|---|---|
| `Package.swift`, `Sources/GlassReference/` | the SwiftUI app (`swift run glass-reference`) |
| `Sources/ActiveLook/` | a library `run.sh` loads into `ljos run` for a titled scene: its window draws the active look, and takes the Liquid Glass slider |
| `scenes/*.ljos` | the same scenes in Ljós's dialect; `Glass.ljos` holds the §5 tier numbers. `SidebarScene.qml` is QML, a window as an application makes it |
| `scenes.json` | the geometry all three share (sizes, glass rectangles, the ramp's grid, the bars) |
| `diff.py` | pairs the pictures, writes diff pictures and a Markdown report; a `*.diff.png` it wrote is never paired, so `--out` may be an input directory |
| `test_diff.py` | the pairing's test, no Pillow needed: `python3 -I test_diff.py` |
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
| `controls` | 480×360 | Button(.glass), `.glassProminent`, a pop-up Picker(.menu), Toggle, Slider, segmented Picker, a toolbar of glass buttons | looks: ΔE of the whole picture |
| `heights` | 400×200 | glass buttons at mini, small, regular, large, extraLarge | §10.12 heights (printed) |
| `hues` | 960×720 | 24 hues (HSV saturation 0.5) at values 0.8 and 0.5, each under a 72-point square of glass | §10.6 the saturation's luma, small Tinted's saturation |
| `sidebar` | 720×440 | a titled window: `NavigationSplitView` (a sidebar list, its toggle in the toolbar, a detail column) against a window backdrop, a tinted sidebar, a hairline and an opaque canvas in Ljós, both over a window of the colour bars | an application's split view: the sidebar's width and tint, the toolbar band, the traffic lights' inset, the hairlines |

Every scene but `sidebar` is borderless, its picture the scene alone. `sidebar` is
about the window's own chrome, so both apps draw it in a real titled window and
the picture is the window as the screen shows it over the colour bars, which a
borderless window of Apple's app puts just behind it. Ljós's is opened with
`ljos run` (not `ljos render`, which has no window, title bar or window
backdrop) and taken by Apple's app with `--window-of PID`.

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
4. **Look at it first.** `swift run glass-reference --scene variants` (no `--snapshot`) stays open. `--appearance light|dark|system` picks the look. The same scene in Ljós: `ljos run scenes/VariantsScene.ljos` from this directory. Press the interactive rectangle in Apple's window: that is §10.13, for a person.
5. **The normal run.** `./run.sh`. It takes every scene in both apps, light then dark, and writes `out/default/report.md` (also printed). The pictures are in `out/default/{apple,ljos,diff}/`. Each diff picture is three panels: Apple | Ljós | ΔE × 8. Nothing on the Mac changes and no window takes focus: Apple's app is told the appearance (`--appearance`) and draws its active look without being activated, and Ljós renders a copy of the scenes with `dark: true`. For `sidebar` a Ljós window opens too, for about three seconds per appearance at the bottom right, never activated; `Sources/ActiveLook` gives it the active look. `TINT=1 TAG=tinted ./run.sh` is the Liquid Glass slider at Tinted (`-NSGlassTintAmount 1`, for Apple's app alone; 0, the default, is Clear), and `TINT=0.25 TAG=tint-0.25 ./run.sh` any tint between. Ljós takes it as `LJOS_GLASS_TINT`, which `ljos render` reads as the shell does, so the controls follow it; `Glass.ljos` has it written in as its `tintAmount`.
6. **The settings runs.** The accessibility settings have no per-app switch: each flips one thing in System Settings by hand and runs again into its own directory with `TAG` and one appearance (`LOOKS=light`). Put every setting back afterwards. `ljos render` reads none of them (of the settings it reads only `LJOS_LIQUID_GLASS`, `LJOS_GLASS_LOOK` and `LJOS_GLASS_TINT`), so its pictures stay the plain glass.

   | Run | Flip in System Settings | Command | Settles |
   |---|---|---|---|
   | Reduce transparency | Accessibility → Display → **Reduce transparency** on | `TAG=reduce-transparency LOOKS=light ./run.sh` | §10.10: the solid colour (the "mean RGB inside" rows; the stripes' contrast should be 0) |
   | Increase contrast | Accessibility → Display → **Increase contrast** on | `TAG=increase-contrast LOOKS=light ./run.sh` | §10.11: open `stripes-light.png` of Apple's, zoom to the glass's edge, read the border's width and colour with Digital Color Meter |
   | Reduce motion | Accessibility → Display → **Reduce motion** on | `TAG=reduce-motion LOOKS=light ./run.sh` | nothing in a picture; this run is for §10.13 by eye: press the interactive rectangle |

   Clear and Tinted need no settings run: see `TINT` in step 5.
7. **§10.14, by hand.** `defaults read -g > /tmp/before.txt`, move the Clear/Tinted slider in System Settings, `defaults read -g > /tmp/after.txt`, then `diff /tmp/before.txt /tmp/after.txt`. A changed key is the answer; no change means an app cannot read it. Do the same with `defaults read com.apple.universalaccess` and `defaults read com.apple.WindowManager`.
8. **The control heights, §10.12.** `out/default/report.md` is not where they are: `run.sh` prints the `SIZE button.glass controlSize=… W H` lines of both apps after the scenes. Apple's give the five sizes of macOS 26, and Ljós's the same five, each Button's own `controlSize`.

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

Take Apple's numbers from the report, change the spec, then change `Glass.ljos` and the style's tier numbers in the same commit, and run again until the ΔE falls.

| Scene and row | §10 unknown | The number to update in §5 |
|---|---|---|
| `stripes`, `sizes`: effective blur σ | 1 | `LiquidGlass.blurFor`, the blur by the shorter side; Clear's "a third" if `variants` shows another ratio |
| `edge`: lens reach, peak | 2 | **lensing** and **edge** columns |
| `edge`: R minus B centroid | 3 | **dispersion** column (0 for a tier that shows none) |
| `ramp`: offset, gain; `variants` and `stripes`: mean luminance and RGB inside | 5, 6 | the **fill, Clear → Tinted (light / dark)** column; the **brightness**, **knee** and **contrast fill** columns |
| `colors`: the saturation | 6 | the **saturation (Clear → Tinted)** column |
| `ramp`: label flip | 7 | the flip threshold of `contentIsDark` (§6 table), and its hysteresis once measured by hand; on macOS 27 it never flips (`adaptsToContent: false`) |
| `sizes`, `stripes`: darkening bands | 8 | the **shadow (blur, alpha)** column and "×1.5 over dark content" (draw dark text on the stripes' white to measure that) |
| `container`: share and verdict | 9 | the `BackdropGroup` spacing the style passes for `GlassEffectContainer(spacing: 20)` |
| `reduce-transparency` run | 10 | `fallbackColor` per tier and appearance |
| `increase-contrast` run | 11 | the border width and colour |
| `heights` lines | 12 | the control heights in §5 ("slightly taller": by how much) |
| `sidebar`: every row | none | not the glass's numbers but an application's: the sidebar width, tints, band height and inset an application on Ljós uses to look like a Mac app (the scene's own numbers are such an application's) |
| `variants` by hand | 13 | the materialize curve and the interactive scale and glow decay: record the screen, count frames |
| `defaults` diff | 14 | §7: whether the Clear/Tinted slider is readable |
| 4 (rim: light direction, width, does it follow the pointer) | | not measured here: read it off the diff pictures of `stripes` and `edge` (is the bright rim top-left?) and move the pointer over Apple's window by hand |

## DECISIONs

- Pictures are taken by **ScreenCaptureKit** (`SCScreenshotManager`) on the window alone, in sRGB: `CGWindowListCreateImage` is gone from the macOS 15 SDK and `cacheDisplay` does not capture what the window server composes. It costs the Screen Recording permission (step 3). The display must be on: behind a locked screen macOS turns it off whatever `caffeinate -dimsu` asserts, and the stream then fails to start ("audio/video capture failure"). `run.sh` wakes it with `caffeinate -u` (no input) before each capture and tries twice; awake, a locked session's window is captured as usual.
- The window is **borderless**, so pictures are exactly the scene; `controls` therefore has a toolbar of glass buttons in a `GlassEffectContainer`, not an `NSToolbar`.
- **ΔE is CIE76** (plain Lab distance), luminance is Y' = 0.299 R + 0.587 G + 0.114 B.
- **Pillow only** beyond the standard library; no numpy: the loops are small.
- `Glass.ljos` **copies the §5 numbers** instead of reading `MacOSTheme.glass`, so the primitive is measured; `controls` is the scene that draws the style. Change both together.
- The appearance is **told to each app** (`--appearance`, a dark copy of the scenes), never flipped in System Settings: the run leaves the Mac as it was.
- The tint is laid over as the fill at **0.95** in Ljós, as Apple's `.tint(.blue)` measures on macOS 27 (§10.5). Its blue follows the appearance and is the one Apple's tinted glass draws, solved back through 0.95: `#0076e9` light, `#0a96ff` dark. systemBlue (`#007aff`, `#0a84ff`) through 0.95 misses Apple's by up to about 20 levels.
- Labels follow the appearance (`dark`), not `contentIsDark`, in `ramp` and `variants`: Apple's macOS glass never flips them (§10.7).
- A **titled scene is captured from the screen** (`SCContentFilter(display:including:)`, the window and the bars' window behind it, cut to the window's frame), not as a window alone: its glass and rounded corners show what lies behind, which must be the same for both apps and not the desktop. Both apps are taken by the same code.
- **ActiveLook**, a library loaded into `ljos run` with `DYLD_INSERT_LIBRARIES`, replaces the same AppKit methods `SceneWindow` overrides, on `NSWindow` and `NSApplication` themselves, and puts `ACTIVE_LOOK_GLASS_TINT` into the argument domain as `NSGlassTintAmount`. Without it a window that is not active draws its glass flat, and `ljos run` cannot take `-NSGlassTintAmount` among its own arguments. It is for taking pictures only.
- No `--scene-file`: a one-off comparison is a scene added to all three places, as `sidebar` was; a scene taken from a file would have no geometry in `scenes.json` for `diff.py` to measure.

## What is left

Found on the first run (macOS 27, Xcode 27), and how the kit deals with each:

1. **Glass in a window that is not active is drawn flat**: no lens, no rim, `.tint` turned grey, and stock controls lose the accent. A background launch is never activated (macOS 14's cooperative activation), and activating would take the user's keyboard, so `SceneWindow` and `SceneApplication` say they are key, main and active through AppKit's private hooks. Checked once against a truly active window: within 2 levels.
2. **The Liquid Glass slider is readable**: `defaults read -g NSGlassTintAmount` (a number, 0 Clear to 1 Tinted); §10.14 is settled. Passing it as an argument sets it for one app.
3. `ljos render` has no system appearance: the scenes carry `dark` themselves, and the controls set `MacOSTheme.glass` and `MacOSTheme.dark` (written in by each pass as Glass.ljos's are). The Liquid Glass slider is the one setting it takes, as `LJOS_GLASS_TINT` (`HostPrefs::from_environment`, the shell's reader): `run.sh` passes `TINT` to it, and writes it into Glass.ljos's `tintAmount`.
4. The committed type table (`ljos.txt`) has no `Ljos.Controls.macOS`: `--example` compiles against the engine instead. A Qt type table generated by `mise run setup` from Qt 6.11.1 makes the styles fail to build (`BackdropEffect` unknown, `ScrollBar.vertical` FINAL); build with it moved aside.
5. Reduce Transparency, Increase Contrast and Reduce Motion still need a person to flip them (step 6), and `ljos render` reads none of them.
6. Apple's window is drawn at 2x on a Retina display, so `run.sh` has `ljos render` draw at 2x too (`--scale 2`; `LJOS_SCALE=1` for the old 1x pictures), and diff.py box-filters both to the scene's size. At 1x every thin stripe and edge fell on whole pixels where Apple's is averaged from two.
7. The stripes' σ stops at about 4 px; the `colors` scene's bar edges (inside a 200×150 shape) measure the larger blur instead.
8. **`sidebar`, first run** (macOS 27.0.1, Clear): Apple's `NavigationSplitView` sidebar in a titled window is **opaque**: `#eeeeee` light and `#2a2828` dark, nothing of the bars behind showing; it is 144 pt wide at this window size, with no hairline of its own; the toolbar band is 52 pt with a line under it over the detail (`#f2f2f2` light, `#2d2c2c` dark) and the detail canvas `#ffffff` / `#252424`; the close button's centre is at (26, 26). Ljós's window as the scene makes it (and an application on Ljós made it): the bars show through the sidebar (ΔE about 50 across it), 256 pt, a 44 pt band, and the close button at (16, 16), because without a toolbar AppKit keeps the plain title bar's 28 pt height. A root `Window` whose `title` is empty also shows the application's title in that band (`ljos run` names it after the file).
