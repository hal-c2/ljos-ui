# macOS for Ljós: the style spec

What every file of `QtQuick.Controls.macOS` (compat, Qt's API) and of
`Ljos.Controls.macOS` (Ljós's dialect) draws alike. Written from:

- https://doc.qt.io/qt-6/qtquickcontrols-macos.html (what the style
  supports, its light and dark screenshots) and
  https://doc.qt.io/qt-6/qtquickcontrols-styles.html (how a style is
  chosen, the fallback); each control's page on doc.qt.io for its API;
- Apple's Human Interface Guidelines,
  https://developer.apple.com/design/human-interface-guidelines: "Color",
  "Dark Mode", "Accessibility", "Typography", "Layout", "Buttons", "Toggles",
  "Sliders", "Steppers", "Pop-up buttons", "Pull-down buttons", "Combo
  boxes", "Text fields", "Progress indicators", "Segmented controls", "Tab
  views", "Scroll views", "Boxes", "Menus", "Popovers", "Sheets", "Alerts",
  "Toolbars", "Lists and tables", "Outline views", "Focus and selection",
  "Motion".

Never Qt's style sources, nor the Qt installation's QML or images
(CLEAN_ROOM.md, docs/research/native-styles.md). Each new file starts with
a comment naming the pages it was written from.

## The look

DECISION: macOS 11 (Big Sur) to 15, the look the Qt docs' screenshots
show: flat, rounded push buttons with a hairline edge and a point of
shadow; the default button and every "on" state filled with the accent;
no gradients, no Liquid Glass. Qt draws the style with the platform's own
frameworks, only on macOS; Ljós draws it in QML on every platform.

## Two modules, one look

| | compat `QtQuick.Controls.macOS` | dialect `Ljos.Controls.macOS` |
|---|---|---|
| colours from | `control.palette`, through `Aqua.roles(control.palette)` | the item's `MacOSLook.scheme`: `MacOSTheme`, the app's, unless an item it is in sets an `Appearance` |
| measures from | `Aqua.metrics(Aqua.regular)` | `MacOSLook.scheme.metrics` (its `controlSize`) |
| motion | `Aqua.reducedMotion`, `Aqua.moveDuration` … (no Ljos.Design import) | `Motion.reduced`, `Motion.*` from `Ljos.Design` |
| parts | `QtQuick.Controls.macOS.impl` | the same parts, plus `Ljos.Controls.macOS.impl` (PopupEnter, PopupExit) |
| imports | `QtQuick`, `QtQuick.Templates as T`, `QtQuick.Controls.impl` (IconLabel…), `QtQuick.Controls.macOS.impl` | `QtQuick`, `QtQuick.Templates as T`, `QtQuick.Controls.impl` when it needs IconLabel, `Ljos.Design`, `Ljos.Controls.macOS` (for MacOSTheme, Icon), `QtQuick.Controls.macOS.impl`, `Ljos.Controls.macOS.impl` |

Every part takes a `look`: an object with the role names below. A compat
control declares

```qml
readonly property var look: Aqua.roles(control.palette)
readonly property var metrics: Aqua.metrics(Aqua.regular)
```

and passes `look: control.look`; a dialect control passes
`look: control.MacOSLook.scheme` and reads `control.MacOSLook.scheme.metrics`,
so an `Appearance` set on an item it is in reaches it. Read colours only
through `look.<role>` (compat) or `control.MacOSLook.scheme.<role>`
(dialect): never a literal colour in a control file, except `"transparent"`.

## Colour roles (AppKit's system colour names)

| role | what | light | dark |
|---|---|---|---|
| `accent` | the accent: default button, on states, selection, focus | palette.accent / #007aff | #0a84ff |
| `accentText` | text and marks on the accent | white (black on a very light accent) | white |
| `accentPressed` | the accent held down | darker 15 % | lighter 18 % |
| `label` | a control's or a label's text | black 85 % | white 85 % |
| `secondaryLabel` | a subtitle, a shortcut, a group box title's helper | black 50 % | white 55 % |
| `tertiaryLabel` | a hint | black 26 % | white 25 % |
| `quaternaryLabel` | a borderless button held down, a hover | black 10 % | white 10 % |
| `text`, `placeholderText` | typed text, a field's placeholder | black, black 25 % | white, white 25 % |
| `link` | a link | #0068da | #419cff |
| `windowBackground` | a window, a page, a pane | #ececec | #323232 |
| `underPageBackground` | a sidebar, a group box's well | #e3e3e3 | #282828 |
| `controlBackground` | a text field's, a list's, a table's ground | #ffffff | #1e1e1e |
| `alternatingContentBackground` | every other row | #f4f5f5 | #262626 |
| `control`, `controlText` | a push button's plate and text | #ffffff, label | #656565, label |
| `controlPressed` | the plate held down | `palette.mid` | `Aqua.pressed(control)` |
| `disabledControlText` | a disabled control's text | black 25 % | white 25 % |
| `separator`, `grid` | a separator line, a table's grid | black 10 %, #e6e6e6 | white 10 %, #1a1a1a |
| `bezelStroke`, `bezelShadow`, `bezelHighlight` | a plate's hairline edge, the shadow 0.5 below it, a dark plate's top light | black 14 %, black 8 %, none | none, black 30 %, white 8 % |
| `fieldStroke` | a text field's edge | black 18 % | white 12 % |
| `well` | an unfilled track (switch off, slider, progress) | black 6 % | white 10 % |
| `knob` | a switch's and a slider's knob | #ffffff | #d9d9d9 |
| `selectedContentBackground` | a selected row while its view has focus | accent (palette.highlight in compat) | |
| `unemphasizedSelectedContentBackground` | a selected row without focus | #dcdcdc | #464646 |
| `selectedText`, `selectedTextBackground` | text on a selected row, the shading under selected text | white, accent 35 % | |
| `keyboardFocusIndicator` | the focus ring | accent 50 % | |
| `menuBackground`, `menuStroke` | a menu's and a popup's material, its edge | #f5f5f5 at 96 %, black 12 % | #2b2b2b at 96 %, white 20 % |
| `toolTipBackground`, `toolTipText` | a tooltip | palette.toolTipBase / #f7f7f7 | #2e2e2e |
| `scrollerKnob`, `scrollerTrack` | a scroll bar's knob, a legacy scroller's track | black 50 %, base 90 % | white 50 % |
| `destructive`, `success`, `warning` | system red, green, orange | #ff3b30, #28cd41, #ff9500 | #ff453a, #32d74b, #ff9f0a |
| `shadow` | a menu's or a popover's drop shadow | black 20 % | black 50 % |
| `dark`, `highContrast` | appearance flags | | |

In the dialect only: `control.MacOSLook.scheme.destructiveText` (white).

## Measures (`Aqua.metrics(size)`, points = logical pixels)

| key | mini | small | regular | large |
|---|---|---|---|---|
| buttonHeight / buttonRadius / buttonPadding / buttonMinWidth | 15/4/6/40 | 17/5/8/48 | **21/6/12/64** | 28/7/14/80 |
| fieldHeight / fieldRadius | 16/4 | 19/5 | **22/6** | 28/7 |
| checkBox / checkRadius / radio | 10/2/10 | 12/3/12 | **14/3.5/14** | 16/4/16 |
| switchWidth × switchHeight | 26×15 | 32×18 | **38×22** | 38×22 |
| sliderTrack / sliderKnob / tickLength | 3/12/3 | 4/15/4 | **4/20/5** | 5/24/6 |
| stepperWidth × stepperHeight | 9×15 | 11×19 | **13×22** | 15×26 |
| progressTrack / spinner | 4/10 | 4/16 | **6/32** | 6/32 |
| segmentHeight | 15 | 18 | **22** | 28 |
| fontSize / iconSize | 9/12 | 11/14 | **13/16** | 13/20 |

Other constants on `Aqua`: `spacing` 8 (between related controls),
`spacingSmall` 4, `windowMargin` 20, `focusRingWidth` 3,
`focusRingAlpha` 0.5, `menuRadius` 6, `menuItemRadius` 4, `menuInset` 5
(highlight inset from the menu edge), `menuItemHeight` 22,
`popoverRadius` 10, `sheetRadius` 10, `boxRadius` 5, `toolTipRadius` 4,
`scrollerKnob` 7, `scrollerKnobHover` 11, `scrollerTrack` 15,
`scrollerFadeDelay` 1000, `scrollerFade` 300; durations `moveDuration`
100, `pressDuration` 100, `enterDuration` 150, `exitDuration` 100.
Functions: `alpha(c, a)`, `mix(a, b, t)`, `over(top, under)`,
`luminance(c)`, `on(c)`, `pressed(c, dark)`.

Text uses the control's font at `metrics.fontSize` (13); a group box's or a
section's title is the same size, semibold; a tooltip's and a small
caption's text is 11.

## States

- **Disabled**: text `disabledControlText`; plates, marks and tracks at
  opacity 0.5 (`dimmed: true` on a part). No hover change.
- **Hover**: macOS does not light a push button under the pointer. A
  borderless (flat/subtle) button and a toolbar button show a
  `quaternaryLabel` plate while hovered; a menu item and a list row are
  highlighted with `accent` (menus) or `quaternaryLabel` (lists).
- **Pressed** (`down`): plate `controlPressed`, accent `accentPressed`,
  borderless `quaternaryLabel`. No scale change.
- **On / checked / highlighted / default**: filled with `accent`, text and
  marks `accentText`.
- **Keyboard focus** (`visualFocus`): `FocusRing` outside the shape,
  3 wide, `keyboardFocusIndicator`, following the shape's radius; it
  settles in from 6 out unless motion is reduced. Never a border change.
- **Selected row**: `selectedContentBackground` with `selectedText` while
  the view has focus, `unemphasizedSelectedContentBackground` with
  `label` when not.

## Motion

Short, and none that moves under reduced motion: a switch's knob slides
`moveDuration` (at once when reduced), a menu and a popup fade in
`enterDuration` and out `exitDuration` (`PopupFade`, `PopupFadeOut`; the
dialect's `PopupEnter`, `PopupExit`, timed by `Motion`), a popover also
grows from 0.95 unless reduced, the scroller fades after
`scrollerFadeDelay` over `scrollerFade`. The indeterminate progress bar
sweeps; reduced, it pulses its opacity. The spinner turns its 12 spokes;
reduced, it pulses.

## Parts (`QtQuick.Controls.macOS.impl`)

| part | properties | draws |
|---|---|---|
| `Aqua` (singleton) | above | measures, roles, helpers |
| `FocusRing` | `shapeRadius`, `ringColor`, `ringWidth`, `shown`, `spread` | the focus ring, placed outside its parent; make it a child of the shape |
| `Bezel` | `look`, `radius`, `down`, `filled`, `fillColor`, `borderless`, `hovered`, `focusShown` | a push button's plate with shadow, hairline, top light and focus ring; size it from the parent |
| `Glyph` | `name`, `size`, `color`, `stroke` (read-only) | small marks on a 16 grid: `check`, `dash`, `chevron-up`, `chevron-down`, `chevrons-up-down`, `chevrons-up-down-glass` (a glass pop-up button's, 1.5 stroke), `chevron-left`, `chevron-right`, `disclosure`, `disclosure-open` |
| `CheckMark` | `look`, `checkState`, `down`, `focusShown`, `dimmed`, `radius` | a checkbox square, 14 |
| `RadioMark` | `look`, `checked`, `down`, `focusShown`, `dimmed` | a radio circle, 14 |
| `SwitchMark` | `look`, `checked`, `down`, `focusShown`, `dimmed`, `mirrored`, `position` | a switch capsule with its knob, 38×22 |
| `SliderTrack` | `look`, `horizontal`, `mirrored`, `thickness`, `fillFrom`, `fillTo`, `tickCount`, `tickLength`, `knobSize`, `dimmed` | a slider's groove, accent fill (none with tick marks), ticks below |
| `SliderKnob` | `look`, `down`, `focusShown`, `ticked`, `horizontal`, `size`, `cross`, `dimmed` | a round knob (a capsule `size` along and `cross` across with Liquid Glass), or an upright capsule pointing at the ticks |
| `StepperArrows` | `look`, `upPressed`, `downPressed`, `upEnabled`, `downEnabled`, `dimmed`, `radius` | a stepper's two halves, 13×22 |
| `PopUpArrows` | `look`, `pullDown`, `down`, `filled`, `glass`, `radius` | the accent square with ⌃⌄ (pop-up) or ⌄ (pull-down / combo box), 16×16; `glass`: a glass pop-up button's 7 × 10.5 chevrons, as dark as the text |
| `PopUpPlate` | `look`, `down`, `hovered`, `focusShown` | a pop-up button's plain plate and focus ring while Liquid Glass is on; size it from the parent |
| `FieldBezel` | `look`, `radius`, `focusShown`, `dimmed` | a text field's ground, edge and focus ring, 120×22 |
| `ProgressTrack` | `look`, `position`, `indeterminate`, `mirrored`, `thickness`, `running`, `dimmed` | a progress bar's track and fill |
| `Spinner` | `look`, `running`, `size` | the 12-spoke spinning indicator |
| `MenuSurface` | `look`, `radius`, `menu` | a menu's, popup's or popover's panel with its shadow; `menu: false` uses `windowBackground` (a dialog, a sheet) |
| `Segment` | `look`, `selected`, `down`, `focusShown`, `radius`, `separatorAfter`, `mirrored` | one segment of a segmented control (a tab); `accentFilled` says the selection is the accent (Liquid Glass) |
| `PopupFade`, `PopupFadeOut` | `grows` | enter and exit transitions |

`impl/README.md` is this file. A worker may add a part only if no part
above draws it, keep it in the same pattern, and add it to `impl/qmldir`.

## How each control looks (HIG)

The measures below are the flat ones. While Liquid Glass is on, the
controls read `Aqua.glassMetrics(size)` instead, macOS 26's as measured
on macOS 27 (`features/controls/styles/macos-glass-controls.feature`):
buttons 13/20/24/28/36 high from mini to extra large with no minimum
width beyond their height (large and up capsules), a 54×24 switch with a
32×20 capsule knob, a 6-point slider track with a 20×16 capsule knob,
24-high segmented controls whose selection is the accent, and a pop-up
button that is a `PopUpPlate` with one 12-point chevron.

- **Button**: push button, 21 high, radius 6, min width 64, padding 12.
  Default/highlighted/checked = accent fill (the dialect's `primary`).
  `flat` = borderless (dialect `subtle`): no plate until hovered or down.
  Destructive (dialect): text `destructive`; primary + destructive fills
  `destructive`. Exemplar: `QtQuick/Controls/macOS/Button.qml`.
- **RoundButton**: a circular bezel (HIG "Buttons", circular style),
  21 or its icon + 2×5; **ToolButton**: borderless toolbar button, 28×24
  plate on hover/down, icon 16 in `secondaryLabel` unless checked (accent).
- **CheckBox / RadioButton**: mark 14 then 6 spacing then the label; the
  label never highlights. **Switch** (both modules; Qt's compat borrows Fusion's):
  capsule 38×22, accent when on, `well` when off, white knob with shadow.
- **Delegates** (ItemDelegate, CheckDelegate, RadioDelegate,
  SwitchDelegate, SwipeDelegate): a list row, 24 high, padding 8/10,
  `selectedContentBackground` when highlighted, `quaternaryLabel` when
  down; trailing mark for check/radio/switch.
- **TextField / TextArea**: `FieldBezel`, padding 4 vertical, 6 side,
  placeholder `placeholderText`; a TextArea in a ScrollView has no bezel.
- **SpinBox / DoubleSpinBox**: a text field followed by 2 spacing and
  `StepperArrows` (13×22).
- **ComboBox**: non-editable = pop-up button: a `Bezel` plate with the text
  and `PopUpArrows` at its trailing end (accent square). Editable = combo
  box: a `FieldBezel` with a 16-wide accent `PopUpArrows` (`pullDown`)
  joined at the end. Its list is a `Menu`-like `MenuSurface`, rows 22,
  highlight accent with `accentText`, a check `Glyph` before the current
  item.
- **Slider**: `SliderTrack` 4 thick, `SliderKnob` 20 round; with
  `snapMode`/`stepSize` showing ticks the knob points. **Dial**: a 32 round
  bezel with a 3×6 accent dot marker. **RangeSlider** (both modules): two
  knobs, accent between.
- **ProgressBar**: `ProgressTrack` 6 thick, radius 3. **BusyIndicator**
  (both modules): `Spinner` 32. **DelayButton** (both modules): a push
  button whose accent fill grows with `progress`.
- **ScrollBar**: overlay scroller: knob 7 (11 hovered/pressed), radius
  half, `scrollerKnob`, visible while active then fades; `policy:
  AlwaysOn` = legacy: a 15 track `scrollerTrack` with a separator line.
  **ScrollIndicator**: the knob only, never interactive.
- **TabBar / TabButton**: segmented control: a `well` strip radius 5,
  22 high, `Segment`s; selected segment raised (TabBar draws the strip and
  each TabButton a `Segment` on it, in both modules; a compat TabButton
  outside a TabBar brings its own strip).
- **GroupBox**: HIG box: title 13 semibold above, then a rounded
  (`boxRadius` 5) `underPageBackground`-ish well `Aqua.alpha(label, 0.05)`
  with `separator` edge, padding 12. **Frame**: the same well, no title.
- **Pane / Page / ApplicationWindow**: `windowBackground`. **Page** header
  and footer get a `separator` line. **ToolBar**: `windowBackground`, 38
  high, `separator` bottom line (top for a footer).
- **Menu**: `MenuSurface`, padding 5 vertical (`menuInset`), item rows 22
  with a `menuItemRadius` highlight inset 5 at each side, `accent` with
  `accentText`; checks at the leading side in a 18 column; shortcuts
  trailing in `secondaryLabel`; submenu `chevron-right`; **MenuSeparator**:
  1 line `separator`, 11 high with margins 10. **MenuBar**: 24 high,
  `windowBackground`; **MenuBarItem**: highlighted = `accent` plate radius
  4.
- **Popup / Dialog / Drawer**: `MenuSurface` with `menu: false` and
  `sheetRadius`; a modal shade `Qt.rgba(0,0,0, dark ? 0.4 : 0.2)`. Dialog
  title 13 bold centred, buttons trailing (DialogButtonBox: push buttons,
  the accept one `highlighted`, spacing 12, padding 20).
- **ToolTip**: `toolTipBackground`, `separator` edge, radius 4, text 11,
  padding 4/6, no arrow; fade in/out.
- **SplitView**: a 1-wide `separator` divider (thin style), 9-wide grab
  area; **StackView/SwipeView**: slides `enterDuration` unless reduced
  (cross-fade).
- **Calendar (DayOfWeekRow, MonthGrid, WeekNumberColumn)**: text 11–13,
  today in `accent`, `secondaryLabel` for other-month days.
- **HeaderView delegates**: `controlBackground` with a `separator`
  trailing and bottom line, text 11 semibold `secondaryLabel`.
- **Table/TreeView delegates**: rows 24, alternating
  `controlBackground`/`alternatingContentBackground`, selection as above,
  tree `disclosure`/`disclosure-open` Glyph 13.
- **SelectionRectangle**: `accent` handles 10 round with a white edge.

## What the compat style supports

Qt's page: "The macOS style is under development, and some controls are
not yet supported. Those controls are: BusyIndicator, DelayButton,
PageIndicator, RangeSlider, Switch, TabBar and Tumbler. Those will fall
back to use the Fusion Style." The manifest says so: those seven are
unsupported, with Fusion as their fallback. DECISION (GLASS-R8): Ljós
draws five of them itself, as the dialect does, so a file looks the same
under either import: `QtQuick/Controls/macOS/` has BusyIndicator,
DelayButton, RangeSlider, Switch and TabBar, and `register_compat` takes
a file of the style's own over the manifest's fallback (a partial file of
`ljos_controls`' is still passed over, as Qt does). PageIndicator and
Tumbler have no file and come from Fusion. Every other control in
Basic's set has a file.

The dialect has every name `Ljos.Controls` has: no fallback.
