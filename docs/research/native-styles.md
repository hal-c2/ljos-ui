# Native-look styles: iOS, macOS, Material, Windows, FluentWinUI3

Status: plan for the branch that adds them. ARCHITECTURE.md wins where the
two differ; once the branch lands, what is built moves there and into
DIALECT.md §4.16.

## Goal

Every control of Qt Quick Controls in each of the five styles Qt documents
as platform or design-system styles, in two forms:

1. **Compat**: `QtQuick.Controls.iOS`, `.macOS`, `.Material`, `.Windows`,
   `.FluentWinUI3`, with Qt's API (attached `Material.*`, the style's
   enums, its environment variables and `qtquickcontrols2.conf` keys), so a
   Qt program that imports one runs and looks like it.
2. **Ljós's dialect**: `Ljos.Controls.iOS`, `Ljos.Controls.macOS`,
   `Ljos.Controls.Material`, `Ljos.Controls.Windows` and
   `Ljos.Controls.Fluent`, each with exactly the API of `Ljos.Controls`
   (`primary`, `destructive`, `subtle`, `chevron`, `iconName`, `Card`,
   `Popover`, `SplitButton`, `EmptyState`, … DIALECT.md §4.16), so a file
   moves between Ljós's own look and a platform's look by its import alone,
   and a style's own settings are a typed singleton (`MaterialTheme.accent`,
   `FluentTheme.accent`) instead of attached properties.

Sources (the only ones; CLEAN_ROOM.md):

- https://doc.qt.io/qt-6/qtquickcontrols-ios.html
- https://doc.qt.io/qt-6/qtquickcontrols-macos.html
- https://doc.qt.io/qt-6/qtquickcontrols-material.html
- https://doc.qt.io/qt-6/qtquickcontrols-windows.html
- https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html
- https://doc.qt.io/qt-6/qtquickcontrols-styles.html and each control's and
  attached type's page on doc.qt.io, and the screenshots on those pages.
- The design systems' public guidelines: Material 3 (m3.material.io),
  Apple's Human Interface Guidelines (developer.apple.com/design), Fluent 2
  and the WinUI 3 design pages (fluent2.design, learn.microsoft.com).
- Running Qt as a black box (`qml6`, screenshots) and its `.qmltypes`,
  read locally and never committed (ARCHITECTURE.md D1).

**Never** read, copy or paraphrase Qt's style QML, images or C++ — that
includes the files a Qt installation puts on this machine
(`/usr/lib/qt6/qml/QtQuick/Controls/**/*.qml`, its `.png`/`.svg`/`.9.png`
assets). Only the `.qmltypes` files there may be read.

## Where it lives

DECISION: an opt-in crate in this workspace, `crates/ljos_styles`, not a
separate repository. It is built by the same build script machinery as
`ljos_controls` (QML compiled to IR at build time, no parser at run time,
principle 5), shares the workspace's pinned versions, and is left out of
an app's build unless asked for, as `ljos_quick3d` is. A separate
repository would have to pin `ljos_compiler`, `ljos_ir` and `qt_types`
across repositories for no gain.

```
crates/ljos_styles/
  Cargo.toml        features: material, macos, ios, windows, fluentwinui3;
                    `all` turns on every one; default: none
  build.rs          compiles qml/<enabled styles> into OUT_DIR/styles.bin
                    (as ljos_controls/build.rs does) and turns
                    manifests/*.toml into OUT_DIR/manifest.rs
  manifests/        <style>.toml, one per style, written from the docs
  qml/QtQuick/Controls/<Style>/       compat files (Qt's API)
  qml/QtQuick/Controls/<Style>/impl/  parts the style's files share
  qml/Ljos/Controls/<Name>/           dialect files (Ljos.Controls' API)
  src/lib.rs        `register(engine)`: adds the pack, registers each
                    enabled style's modules and native types
  src/<style>.rs    the style's native types (attached objects, singletons)
  tests/coverage.rs every control a manifest lists has a file or a stated
                    fallback; every dialect module has every Ljos.Controls name
crates/ljos_style_sync/   bin: reads the docs, writes manifests/*.toml
mise-tasks/styles/sync     `mise run styles:sync [--check]`
.github/workflows/styles-sync.yml  weekly `--check`; opens an issue on drift
features/controls/styles/<style>.feature
```

The facade crate `ljos` gets features `styles-material`, `styles-macos`,
`styles-ios`, `styles-windows`, `styles-fluentwinui3` and `styles` (all),
and calls `ljos_styles::register` after `ljos_controls::register` when one
is on. `ljos_shell` turns on the platform's own style for its target
(iOS on iOS, macOS on macOS, Material on Android, Windows and
FluentWinUI3 on Windows).

`ljos_controls` keeps its partial Material and macOS styles, so a program
built without `ljos_styles` still has them. When `ljos_styles` registers
Material or macOS, its files replace those types in the modules
(the later registration wins; the infra lead makes sure the engine does
that, adding a replacing registration if it does not). The native
`Material` attached type stays in `ljos_controls/src/style.rs` and grows
the rest of Qt's API there (`variant`, `containerStyle`, `roundedScale`,
`elevation`, `shade()`, the full colour set), since the partial style uses
it too.

Without the crate, `import QtQuick.Controls.iOS` (and Windows,
FluentWinUI3, and every `Ljos.Controls.<Name>`) says the module is not
installed and which feature brings it, as an opt-in module does.

Style chosen at start: Qt's documented order, unchanged (import, `-style`,
`QT_QUICK_CONTROLS_STYLE`, the conf file, then the platform's). The
platform's default becomes Qt's documented one where the style is
registered: iOS on iOS, macOS on macOS, Material on Android, Windows on
Windows, Fusion on Linux; where it is not registered, today's fallback
stays. DECISION: no FluentWinUI3 default on Windows 11. The styles page's
table says Windows, the FluentWinUI3 page names no platform it is the
default on, and the style is chosen when the program compiles, not per
Windows release; a program that wants it imports it or sets
`QT_QUICK_CONTROLS_STYLE`.

## The manifest (automation)

A manifest is what the docs say about a style, in a form code reads. It is
written by `ljos_style_sync` from doc.qt.io and committed (it comes from
documentation, not from a Qt installation, so D1 allows it). Everything
that follows from it is generated at build time or checked by a test, so a
new Qt release's additions show up as a failing check, not as a silent gap:

- `ljos_style_sync --check` (weekly in CI) fetches the pages again and
  fails with the difference: a new control, attached property, enum value,
  environment variable or conf key.
- `build.rs` turns each manifest's attached properties and enums into the
  native type's property table (`OUT_DIR/manifest.rs`), so a new property
  with a plain value (a colour, a number, an enum with a stated default) is
  there after `styles:sync` with no code written; one with behaviour is
  listed as `behaviour = "hand"` and a test names it until code covers it.
- `tests/coverage.rs` fails for a control a manifest lists that has no file
  and no `fallback`.

Schema (TOML; `ljos_style_sync` owns the serde types and is its reference):

```toml
style = "Material"                 # Qt's name, as imported
module = "QtQuick.Controls.Material"
dialect_module = "Ljos.Controls.Material"
qt_version = "6.11"                # the docs' version the manifest was read from
sources = ["https://doc.qt.io/qt-6/qtquickcontrols-material.html"]
platforms = ["all"]                # where Qt ships it: "all", "macos", "ios", "windows"
default_on = ["android"]           # where Qt makes it the default
fallback_style = "Basic"           # what Qt says draws a control the style has none of

[[controls]]
name = "Button"
supported = true                   # false: the docs say the style has none
fallback = ""                      # a style to borrow from when unsupported
notes = ""                         # what the docs say of it in this style

[[attached]]                       # an attached type (Material.*), if any
name = "Material"
[[attached.properties]]
name = "accent"
type = "color"                     # QML type as the docs write it
default = "Material.Pink"          # as the docs state it; "" when unstated
inherits = true                    # the docs say it propagates to children
readonly = false
since = "6.0"
behaviour = "data"                 # "data": a stored value; "hand": needs code
[[attached.methods]]
name = "color"
signature = "color color(enumeration predefined, enumeration shade)"

[[enums]]
owner = "Material"
name = "Color"
values = ["Red", "Pink", "Purple"] # in the docs' order

[[environment]]
name = "QT_QUICK_CONTROLS_MATERIAL_THEME"
values = "Light, Dark, System"
[[conf]]
group = "Material"
key = "Theme"
values = "Light, Dark, System"
```

## Who does what

Every lead works in its own worktree off this branch, owns only the files
listed for it, commits in logical steps, and **compiles and runs nothing**
(no cargo, no `mise run` that builds, no tests): this branch is code only,
checked later. Running a script that writes files (fetching a doc page,
generating a table) is fine; building the generated code is not.

| Lead | Owns |
|---|---|
| infra | `crates/ljos_styles/{Cargo.toml,build.rs,src/lib.rs,tests/}`, registration and replacement, the platform default, facade and shell features, ARCHITECTURE.md and DIALECT.md |
| automation | `crates/ljos_style_sync/`, `crates/ljos_styles/manifests/`, `mise-tasks/styles/`, `.github/workflows/styles-sync.yml` |
| material-native | the `Material` attached type in `crates/ljos_controls/src/style.rs` and its tests |
| material | `qml/QtQuick/Controls/Material/`, `qml/Ljos/Controls/Material/`, `features/controls/styles/material.feature` |
| macos | the same for macOS |
| ios | the same for iOS, plus `src/ios.rs` if the docs give it native types |
| windows | the same for Windows (`Ljos/Controls/Windows`), plus `src/windows.rs` if any |
| fluent | the same for FluentWinUI3 (`Ljos/Controls/Fluent`), plus `src/fluent.rs` if any |

A style lead's files:

- **Compat**, `qml/QtQuick/Controls/<Style>/<Control>.qml`: one file per
  control in Basic's set (`crates/ljos_controls/qml/QtQuick/Controls/Basic`)
  that the style's docs list as supported, written like
  `crates/ljos_controls/qml/QtQuick/Controls/Fusion/*.qml` (Qt QML over
  `QtQuick.Templates as T`, the parts in `impl/`). A control the docs say
  the style lacks is a manifest `fallback`, not a file.
- **Dialect**, `qml/Ljos/Controls/<Name>/<Control>.qml`: one file per name
  `crates/ljos_controls/qml/Ljos/Controls/qmldir` lists, each with the same
  properties and signals as its `Ljos.Controls` file (read those), drawn in
  the style; plus `<Name>Theme.qml`, a singleton of the style's roles and
  sizes (the `Theme.qml` pattern), and a `qmldir`. The comments say which
  guideline each measure comes from.
- **Behaviour first**: `features/controls/styles/<style>.feature`, starting
  with a `# Sources:` block, scenarios for what the docs promise (the style
  is chosen by import, by `QT_QUICK_CONTROLS_STYLE`, by the conf file;
  each attached property; the dialect module has every `Ljos.Controls`
  name; a few sizes the guidelines state), tagged as features/README.md
  says. The ledger runs them on Ljós; scenarios checked against `qml6`
  later gain `@qt-parity`, Ljós's own ones `@ljos-only`.
