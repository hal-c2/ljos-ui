# Material 3 for Ljós: the style spec

What every file of `QtQuick.Controls.Material` (compat, Qt's API) and of
`Ljos.Controls.Material` (Ljós's dialect) draws alike. Written from:

- https://doc.qt.io/qt-6/qtquickcontrols-material.html (the attached API,
  the colours, the variants) and each control's page on doc.qt.io;
- Material 3's public guidelines, https://m3.material.io: colour roles
  (styles/color/roles), the baseline scheme, shape (styles/shape/
  corner-radius-scale), elevation (styles/elevation/tokens), states
  (foundations/interaction/states/state-layers), motion
  (styles/motion/easing-and-duration/tokens-specs) and each component's
  specs page (components/<name>/specs);
- the numbers `features/controls/material-*.feature` measured on qml6 as a
  black box (Qt 6.11.2). Those win over the guidelines in the compat style:
  a file keeps every number and every child order those features check.

Never Qt's style sources (CLEAN_ROOM.md, docs/research/native-styles.md).

## Two modules, one look

| | compat `QtQuick.Controls.Material` | dialect `Ljos.Controls.Material` |
|---|---|---|
| colours from | the attached `Material.*` of the control (it propagates) | the attached `Material.scheme` of the control (it propagates; `MaterialTheme` where no item sets one) |
| primary colour (M3 `primary`) | `control.Material.accent` | `control.Material.scheme.primary` |
| top app bar colour | `control.Material.primary` (`Material.toolBarColor`) | `control.Material.scheme.surfaceContainer` |
| surface / text | `Material.background` / `Material.foreground` | `surface` / `onSurface` |
| neutral roles | `M3.surfaceContainer(dark)` … (`Ljos.Controls.Material.impl`'s singleton) | `control.Material.scheme.surfaceContainer` … |
| parts | Qt's names in `QtQuick.Controls.Material.impl`, Ljós's own in `Ljos.Controls.Material.impl` | the same parts (they take plain values) |

In compat, `dark` is `control.Material.theme === Material.Dark`.

**Compat colours are Qt's first.** Qt 6.11's Material style draws with its
attached colours (`foreground` #dd000000, `secondaryTextColor` #89000000,
`hintTextColor` #60000000, `dividerColor`, `frameColor`, `dialogColor`,
`background` #fffbfe / #1c1b1f, `buttonColor()`), and the parity features
measured some of its fills (a switch's off track #e7e0ec, a pressed
button's layer #10000000, a highlighted row #1e000000). Where an attached
colour or a measured value says, the compat file uses it; the baseline
neutrals below fill only what neither says. The dialect is M3 throughout.

## Colour roles (M3 baseline, m3.material.io/styles/color/static/baseline)

| role | light | dark |
|---|---|---|
| surface (Qt's background) | #FFFBFE | #1C1B1F |
| surfaceContainerLowest | #FFFFFF | #0F0D13 |
| surfaceContainerLow | #F7F2FA | #1D1B20 |
| surfaceContainer | #F3EDF7 | #211F26 |
| surfaceContainerHigh | #ECE6F0 | #2B2930 |
| surfaceContainerHighest | #E6E0E9 | #36343B |
| onSurface | #1D1B20 | #E6E0E9 |
| onSurfaceVariant | #49454F | #CAC4D0 |
| outline | #79747E | #938F99 |
| outlineVariant | #CAC4D0 | #49454F |
| error / onError | #B3261E / #FFFFFF | #F2B8B5 / #601410 |
| inverseSurface / inverseOnSurface | #322F35 / #F5EFF7 | #E6E0E9 / #322F35 |
| scrim, shadow | #000000 | #000000 |

`onPrimary` is `M3.on(primary)`: white or black, whichever reads better.
Tonal roles of the primary colour (`primaryContainer`, `secondaryContainer`,
their `on…`) are derived in the dialect's `MaterialTheme` (`tone()`); the
compat style uses Qt's attached colours and these neutrals, and needs a
tonal role only where it says so (`M3.container(accent, dark)`).

## States (m3.material.io/foundations/interaction/states/state-layers)

A state layer is the content colour (the ink: `onSurface`, `onPrimary`,
the accent for a selected control) laid over the container at:

| state | opacity |
|---|---|
| hovered | 0.08 |
| focused (a key brought it) | 0.10 |
| pressed | 0.10, plus the ripple |
| dragged | 0.16 |

Use `StateLayer` (`M3.hoverOpacity` …). Disabled: container `onSurface` at
0.12, content `onSurface` at 0.38 (`M3.disabledContainer(dark)`,
`M3.disabledContent(dark)`); a control without a container (a text button,
a check box) is drawn at opacity 0.38 instead.

The ripple (`Ripple`) spreads from where the press was (`pressX`, `pressY`
of `T.AbstractButton`; the middle for a key press) over the shape, in the
ink at 0.10, and fades out after release. Under reduced motion
(`Ljos.Design`'s `Motion.reduced`) it does not spread: it fades in whole.

Focus: compat keeps Qt's look (no ring; the state layer at 0.10). The
dialect draws M3's focus indicator too: a 3 px ring in `secondary`, 2 px
outside the shape (`FocusRing`).

## Shape (m3.material.io/styles/shape/corner-radius-scale)

`Material.RoundedScale` values are the radius in pixels already:
NotRounded 0, ExtraSmallScale 4, SmallScale 8, MediumScale 12, LargeScale 16,
ExtraLargeScale 28, FullScale 255 = half the height (`M3.radius(scale, h)`).
A control's `Material.roundedScale` unset (0 and never set) means its own
default from the table below; compat reads
`control.Material.roundedScale` and uses the default when it is
`Material.NotRounded` only where the table says "scale" (DECISION: Qt says
roundedScale is "control-specific"; a set NotRounded and an unset value read
alike, so a control whose default is rounded stays rounded unless its scale
is set to another value). Dialect: `MaterialTheme.shapeExtraSmall` …

| control | default shape |
|---|---|
| Button, RoundButton, ToolButton (icon), DelayButton | full (pill); radius 20 at height 40 |
| Card / Pane with elevation, Frame | medium 12 (Frame: extra small 4, outlined) |
| Dialog | extra large 28 |
| Drawer | large 16 on the open side |
| Menu, ComboBox popup, ToolTip (plain) | extra small 4 |
| TextField / TextArea / ComboBox / SpinBox filled | extra small top corners only |
| … outlined | extra small 4 |
| Chip-like (TabButton indicator) | full, 3 px high indicator |
| CheckBox box | 2 |
| Switch track, Slider handle, RadioButton | full |

## Elevation (m3.material.io/styles/elevation/tokens)

Levels 0–5 are 0, 1, 3, 6, 8, 12 dp. `Material.elevation` is in dp
(Qt's example uses 6). `ElevationShadow { elevation: dp; radius: r }` draws
it: a key shadow and an ambient shadow, both of `shadow` (#000).

| surface | elevation |
|---|---|
| Button (elevated / default compat) | 1, 3 while hovered… compat: Qt's, see Button.qml |
| Menu, ComboBox popup | 3 (level 2) |
| Dialog, Drawer (modal) | 6 (level 3) |
| ToolTip rich | 3 |
| ToolBar on scroll | 3 |
| Pane, Frame | `Material.elevation`, default 0 |

## Metrics (m3.material.io/components/*/specs)

Normal variant (touch). In Dense (`Material.variant` Dense, desktop) the
attached sizes are Qt 6.11.2's, and what has none takes M3 density −2: 8 px
less (DECISION: the docs say only "smaller control heights and smaller font
sizes"). Prefer the attached sizes where they exist (the native type makes
them follow the variant): `Material.touchTarget` 48 (dense 44),
`Material.buttonHeight` 40 (32), `Material.delegateHeight` 48 (40),
`Material.textFieldHeight` 56 (44).

| control | measures |
|---|---|
| Button | height 40 (+6 top and bottom inset = 52 touch), padding 24 sides (16 on the icon side, 12 flat), 14 top/bottom, icon 18, spacing 8, label large (14 px, weight 500) |
| RoundButton / FAB | 56 (FAB), 40 (icon button); icon 24 |
| ToolButton | 40 icon button, state layer circle |
| CheckBox | box 18, stroke 2, radius 2; state layer circle 40; row 48 |
| RadioButton | outer 20, stroke 2, dot 10; state layer circle 40 |
| Switch | track 52 × 32, outline 2; handle 16 off, 24 on, 28 pressed; icon 16 |
| Slider | compat: Qt's measured 13 px handle, 4 px track (material-metrics.feature); dialect: M3 2024 — track 16 high, handle a 4 × 44 bar, 6 px gap round it |
| ProgressBar | track 4, radius 2; indeterminate: two bars |
| TextField / TextArea | height 56, padding 16 sides; filled: active line 1 (2 focused); outlined: border 1 (2 focused); label 16 px floating to 12 px |
| ComboBox | as a text field, 56, arrow 24 |
| SpinBox | as a text field, with − and + icon buttons 40 |
| ItemDelegate etc. | height 48 (dense 40; M3 list item 56 one-line: compat keeps Qt's 48), padding 16 |
| MenuItem | height 48, padding 12 (M3 menu item 48 / dense 32) |
| Menu | min width 112, max 280, radius 4, surfaceContainer, elevation 3, padding 8 top/bottom |
| Dialog | surfaceContainerHigh, radius 28, padding 24, title 24 px headline small, min width 280, max 560 |
| Drawer | width 360 max, surfaceContainerLow, radius 16 on the open side |
| ToolTip | plain: inverseSurface, inverseOnSurface, 12 px, height 24, padding 8 sides, radius 4 |
| TabBar | height 48 (with icon and text 64); indicator 3 px, primary, full radius |
| ToolBar | height 64 (dense 56), primary in compat |
| PageIndicator | dot 8, spacing 8 |
| BusyIndicator | 48, stroke 4, primary |
| ScrollBar | 4 thick idle, 8 hovered; onSurfaceVariant at 0.38 |

## Typography (m3.material.io/styles/typography/type-scale-tokens)

Body large 16/24, body medium 14/20, label large 14/20 weight 500, label
medium 12/16 weight 500, title medium 16/24 weight 500, headline small 24/32.
Compat keeps the control's `font` (Ljós's style_font gives Material's);
only a part with a size of its own (a dialog title, a floating label) sets
`font.pixelSize`.

## Motion (m3.material.io/styles/motion/easing-and-duration)

Short 1–4 = 50, 100, 150, 200 ms; medium 1–4 = 250–400 ms. Standard easing
[0.2, 0, 0, 1]; emphasized decelerate [0.05, 0.7, 0.1, 1]; emphasized
accelerate [0.3, 0, 0.8, 0.15] (`M3.standard` …, as `easing.bezierCurve`
lists ending `1, 1`). State layers fade in 50 ms (short1), out 150. A
switch handle moves in 200 ms standard. Under `Motion.reduced` nothing moves
or grows: a handle is at its end at once while its colours still fade; the
ripple fades in whole; a popup fades only.

## Writing a file

- One file per control; a comment at the top names its sources (the doc.qt.io
  page of the control, the m3.material.io page), as
  `crates/ljos_controls/qml/QtQuick/Controls/macOS/Button.qml` does.
- Compat: Qt QML over `QtQuick.Templates as T`, delegates as
  `contentItem: Component { … }`, `background: Component { … }` (Ljós's form,
  as in `crates/ljos_controls/qml/QtQuick/Controls/Fusion/*.qml`), `import
  QtQuick.Controls.Material`, `import QtQuick.Controls.Material.impl` for
  the parts Qt's module has, and `import Ljos.Controls.Material.impl` for
  Ljós's own.
  Start from the partial file in `crates/ljos_controls/qml/QtQuick/Controls/
  Material` when there is one and keep what its features measure.
- The parts: `QtQuick.Controls.Material.impl` has only names Qt's module
  of the same name has (`BusyIndicatorImpl`, `Ripple`, `CheckIndicator`,
  `RadioIndicator`, `SwitchIndicator`, `SliderHandle`), with Qt's
  properties, so a file written for Qt finds there what it finds on Qt and
  nothing more. A part only Ljós's Material draws with (`M3`,
  `StateLayer`, `ElevationShadow`, `TextContainer`,
  `FloatingPlaceholder`, `FocusRing` …) is in `Ljos.Controls.Material.impl`
  (`own_types::what_qt_says_of_a_type_ljos_has` in `ljos_cli` checks the
  first against Qt's table).
- The parts here take plain values (colours, bools, numbers), never a
  `control`: inside a part's component that name would be the part's own.
- Dialect: the same properties and signals as the control's file in
  `crates/ljos_controls/qml/Ljos/Controls`, drawn with `MaterialTheme`,
  `Motion` from `Ljos.Design`; every control has M3's focus ring.

## The dialect (`Ljos.Controls.Material`)

- Colours, shapes, sizes, type sizes: the control's `Material.scheme`, a
  `MaterialScheme` (`crates/ljos_styles/qml/Ljos/Controls/Material/MaterialScheme.ljos`).
  It is the scheme of the nearest item that sets a member of
  `Appearance` (`Appearance.dark`, `.accent`, …) or a role of Material's,
  else `MaterialTheme`, the singleton scheme seeded from
  `Ljos.Design`'s `Colors.accent`, light or dark from `Colors.dark`. Every
  M3 role is a property of the same name (`scheme.primary`,
  `.secondaryContainer`, `.surfaceContainerHigh`, `.onSurfaceVariant`,
  `.outline` …); `MaterialTheme.dense` takes 8 px off each height
  (`buttonHeight`, `fieldHeight`, `menuItemHeight` …). A control reads
  `control.Material.scheme.<role>`, never `MaterialTheme` itself, so a
  theme set on an item reaches it.
- Parts: `import Ljos.Controls.Material.impl` for `StateLayer`,
  `ElevationShadow`, `TextContainer`, `FloatingPlaceholder`, `M3` (motion
  tokens and easing), `FocusRing`, `PopupSurface`, `PopupEnter`; `import
  QtQuick.Controls.Material.impl` for `Ripple` and the indicators.
  `Ljos.Controls.impl`'s `PopoverBase` and `PopupShade` may be
  reused where their look is neutral.
- Every control keeps exactly the properties and signals of its file in
  `crates/ljos_controls/qml/Ljos/Controls` (read it first), and its
  template (`QtQuick.Templates as T`).
- Button roles (DECISION): `primary` → M3 filled button (`primary` /
  `onPrimary`); `destructive` → filled in `error` / `onError`; `subtle` →
  text button (no container, `primary` label); none of these → filled tonal
  button (`secondaryContainer` / `onSecondaryContainer`). The same mapping
  holds for RoundButton (FAB: `primaryContainer`), ToolButton (standard icon
  button: no container, `onSurfaceVariant`), SplitButton and DelayButton.
- Icons: `Icon` (Lucide's strokes, sized `MaterialTheme.iconSize`): Material
  Symbols are not bundled.
- Motion: `Ljos.Design`'s `Motion.reduced` stops every move and grow;
  colours still fade.
