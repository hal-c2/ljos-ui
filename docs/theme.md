# The theme file

A theme file sets the roles of `Ljos.Design` (`Colors`, `Spacing`,
`Corners`, `Typography`, `Motion`) without a change to the QML and without Rust. This
page is the contract: every runtime that reads a theme (the desktop runner,
`ljos render`, `ljos audit`, the dev host, ljos-web) finds the same file and
reads it the same way. How the native runner applies it, and how a running
application takes a changed one, is in `ARCHITECTURE.md` section 12.1
(Theme files).

## Which file is read

1. A file named on the command line (`ljos run|render|audit --theme FILE`,
   or the host's `open_themed` with a path) is read in place of any other. A
   named file that is not there is an error.
2. Otherwise the file is `theme.json`, looked for in the entry's directory,
   then in each directory above it up to the project's, and the **nearest
   one is read**. A module's own theme beside its entry therefore wins over
   the project's.
3. **Nothing above the project is read.** The project is `--project DIR`,
   or the entry's directory when none is given (so a bare `ljos run
   app/Main.qml` reads only `app/theme.json`). An application with several
   roots looks from its first entry up to its first root.
4. No file: the module's own roles. A run that watches its files and found
   none watches `theme.json` at the project's root, so one written there is
   picked up.

Only one file is read; themes are not merged.
`ljos_design::theme::find(entry_dir, project)` is the search; a runtime
without a filesystem (the web) looks the same names up in what it was
given, in the same order.

## The format

A JSON object with at most one object per singleton, each mapping a role to
its value. Every key is optional; a role the theme does not give keeps the
module's value.

```json
{
  "Colors": {
    "seedHue": 280,
    "accent": { "light": "#6a1b9a", "dark": "plum" },
    "scrim": "#80000000"
  },
  "Spacing": { "md": 20 },
  "Corners": { "medium": 10, "large": 16 },
  "Typography": { "bodySize": 15 },
  "Motion": { "press": 90, "easeOut": [0.2, 0, 0, 1, 1, 1] }
}
```

| Singleton | Roles | Value |
|---|---|---|
| `Colors` | `seedHue` | a number, the hue the palette is made from |
| `Colors` | the colour roles below | a colour, or an object with any of `light`, `dark`, `lightHigh`, `darkHigh`, each a colour |
| `Spacing` | `unit`, `none`, `xxs`, `xs`, `sm`, `md`, `lg`, `xl`, `xxl`, `xxxl` | a whole number of pixels, at least 0 |
| `Corners` | `small`, `medium`, `large`, `full` | a whole number of pixels, at least 0 |
| `Typography` | `{step}Size`, `{step}LineHeight` | a whole number of pixels, at least 0 |
| `Typography` | `{step}Weight` | a whole number, 1 to 1000 |
| `Motion` | the durations, and `press` | a whole number of milliseconds, at least 0 |
| `Motion` | `easeOut`, `easeOutSoft`, `easeInOut`, `decelerate`, `drawer`, `linear` | a list of numbers, as `bezierCurve` takes |
| `Motion` | `enterScale`, `pressScale`, `gesture{Small,Panel,Screen}{Spring,Damping,Mass,Epsilon}` | a number, at least 0 |

`Spacing`'s steps are multiples of `unit` (`xxs` 1, `xs` 2, `sm` 3, `md` 4,
`lg` 6, `xl` 8, `xxl` 12, `xxxl` 16), so a theme that sets only `unit`
moves the whole scale; a step the theme sets itself keeps its value. The
other steps stay from 0 to 2147483647, the largest `int`, whatever set the
unit (a theme, devtools, an edit of the exported module), so none wraps or
is negative. `Typography`'s line heights do not follow
`unit`: they are on a baseline grid of their own, 4 px, and a theme changes
one with its `{step}LineHeight`.

`Corners`' roles are corner radii: `small` (4) for what sits inside
something else, `medium` (8) for a control, `large` (12) for a surface and
`full` (9999) for a pill, which a `Rectangle` takes as half its shorter
side whatever its size. They do not follow `unit`; a theme sets each on its
own. `Ljos.Controls`' `Theme.radius` is `Corners.medium`, and its small and
large corners are `Corners.small` and `Corners.large`, so a theme that rounds
the module rounds the controls too.

`Corners` was called `Shape` at first, and a singleton of that name hid the
`Shape` item from every file that imports `Ljos.Design` after
`QtQuick.Shapes` or `Ljos.Ui`. A theme file or Design Tokens with a
`"Shape"` group are still read for one release, as `Corners`, with a
warning that names the new key: `"Shape" is now "Corners": rename the
group to "Corners"`.

A `pressScale` the theme gives is the scale a control takes while it is
pressed. With reduced motion it is 1 whatever the theme gives, as the
module's own is, so the control keeps its size when pressed.

The colour roles: `canvas`, `surface`, `surfaceRaised`, `surfaceHover`,
`surfacePressed`, `surfaceSelected`, `separator`, `border`, `borderStrong`, `focusRing`,
`accent`, `accentHover`, `accentPressed`, `textOnAccent`, `text`,
`textMuted`, `textDisabled`, `link`, `danger`, `textOnDanger`, `warning`,
`textOnWarning`, `success`, `textOnSuccess`, `info`, `textOnInfo`, `scrim`,
`shadow`.

The type steps (`{step}`): `caption`, `body`, `bodyStrong`, `subtitle`,
`title`, `headline`, `display`.

The durations are `{kind}{Size}{Frequency}`: kind one of `enter`, `exit`,
`move`, `expand`, `collapse`, `sheetIn`, `sheetOut`, `gesture`, `loop`;
size `Small`, `Panel` or `Screen`; frequency `Rare`, nothing, or
`Frequent` (`enterSmall`, `moveScreenRare`, `sheetInPanelFrequent`).

`ljos_design::theme::roles()` is the list of record: the module's QML files
are generated from it and a test holds the two together, so a role added
there is a role here.

A colour is a string QML takes as a colour: `#rgb`, `#rrggbb`, `#aarrggbb`
(alpha first, as QML has it) or an SVG colour name. A single string sets
light and dark and leaves both high-contrast variants to the module; a
variant the object does not give is the module's own.

## What is refused

A theme with any of these is refused whole; every mistake is told as
`file:line:column: message`, and a running application keeps the theme it
had.

- JSON that cannot be read, or a key given twice.
- A singleton or role the module does not have (`Colors has no role
  "acent"`).
- A value of the wrong kind or out of range (`Colors.accent is a colour: a
  string such as "#6a1b9a"`).
- The user's settings, which are not the theme's to set: `Colors.dark`,
  `Colors.highContrast`, `Motion.reduced`. `Colors.table` and
  `Colors.roles` are not roles.
- A colour that breaks the contrast the palette promises. Each of the four
  variants is checked as the module checks its own palette (WCAG 2.2: 4.5:1
  for text at standard contrast, more at high contrast, 3:1 for marks and
  borders), against the palette at the application's seed hue, rounded to the
  30° step the module ships, with the theme's colours put in. Only a pair
  that includes one of the theme's colours is told, at that colour's line:
  `Colors.text on canvas is 1.61:1 in light; text needs 4.5:1`. A ground
  (`canvas`, `surface`, …) the theme gives must be opaque. A theme that
  gives no colour is not checked.

## Design Tokens

A design tool reads and writes Design Tokens, the JSON format of the W3C
Design Tokens Community Group (2025.10), not theme files.
`ljos design tokens export [theme.json] [--out FILE]` writes a theme's roles
as tokens and `ljos design tokens import FILE [--out theme.json]` reads them
back (`ljos_design::dtcg`). It is a door for design tools only: no runtime
reads Design Tokens.

The groups are the singletons and the tokens their roles:

| Role | Token |
|---|---|
| a colour | `color`, in sRGB with its `hex`; a group of `light`, `dark`, `lightHigh` and `darkHigh` tokens when the variants differ |
| `seedHue`, `enterScale`, `pressScale`, the gestures | `number` |
| `Spacing`, `Corners`, `Typography`'s sizes and line heights | `dimension` in `px` |
| `Typography`'s weights | `fontWeight` |
| `Motion`'s durations | `duration` in `ms` |
| `Motion`'s curves | `cubicBezier`; a curve of more than one segment is kept whole under `$extensions."dev.ljos".bezierCurve` |

Import reads what design tools write: a group's `$type`, references
(`"{palette.purple}"`) to any token of the file, a colour in another space
by its `hex` fallback, a duration in `s`, a dimension written `"20px"`. A
group that is not a singleton is read only as what a role refers to. A
token Ljós cannot read (a `rem`, a colour with no sRGB value, a reference
that names no token or comes back to itself) or a value the theme file
would refuse is told as the theme file tells it, `file:line:column:
message`, and nothing is written. A colour that breaks the contrast is told
as a warning and the theme written, for the author to change before an
application takes it. A theme taken to Design Tokens and back is the theme
it was.

## What a runtime does with it

Each role overrides the singleton's property, so whatever binds to it
follows, and taking the theme away restores the module's value. A colour
with variants follows `Colors.dark` and `Colors.highContrast` as the
module's own colours do. Nothing is made again: changing the theme keeps
all state.
