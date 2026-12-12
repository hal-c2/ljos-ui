---
title: Styles
description: Select a built-in style at startup or in a file, set an item's Appearance in every look, configure Material's and Universal's own attached properties, or replace control parts.
section: controls
order: 5
---
# Styles

Use styles to switch the look and metrics of your controls across the whole application or within individual files, or to customise specific controls by setting attached theme properties or replacing their visual parts.

## Selecting a style

Every control (`Button`, `SpinBox`, `ComboBox`, and the rest) is present in all five built-in style modules:

- `QtQuick.Controls.Basic`
- `QtQuick.Controls.Fusion`
- `QtQuick.Controls.Material`
- `QtQuick.Controls.Universal`
- `QtQuick.Controls.macOS`

A `.ljos` file imports `Ljos.Controls`. When a `.qml` file (Qt's QML) imports the unstyled `QtQuick.Controls` module, Ljós chooses the active style at startup in this order:

1. The `-style` command-line option
2. The `QT_QUICK_CONTROLS_STYLE` environment variable
3. The `[Controls] Style=` key in the configuration file that `QT_QUICK_CONTROLS_CONF` names, else in your program's own `qtquickcontrols2.conf`, beside your main file or at the top of your project
4. The platform style, which is Fusion on Linux

`ljos run` and a built program (`ljos::build`, `mise run bundle`) read your own `qtquickcontrols2.conf` as a Qt build compiles it in: a built program carries it. Its `[Material]` group's settings, such as `Theme=Dark` and `Accent=Red`, are what the program starts with, and a `QT_QUICK_CONTROLS_MATERIAL_*` variable comes before the file's setting.

Ljós keeps Qt's style modules (Material, Universal, Fusion, macOS) for Qt's QML; if a file imports one by name—such as `import QtQuick.Controls.Material`—it always uses that style regardless of the startup setting or platform default.

Each style brings its own default control sizes:

- **Fusion**: `Button` is `80 × 24` with `padding: 4`
- **Material**: `Button` is `64 × 52` and `TextField` is `120 × 56`
- **Universal**: `Button` is `32 × 32`
- **macOS**: `Button` is `64 × 21` empty or with a short one-line label, and grows with larger content; it is a small rounded rectangle, and a flat button has no plate until held down, checked or highlighted, which is the shape of a toolbar item

## Appearance, in every look

You can set a theme and its colours on any item, window, or control with attached properties. What an item sets is the theme of the item and of everything in it, so the controls below it are drawn with it and follow it when it changes; an item that sets nothing takes the theme of the item it is in, and the window's is the global one.

In Ljós's API, every module of the controls gives every item an `Appearance`, and every look draws it, so a file that sets only `Appearance` changes look by its import alone:

- `Appearance.dark`: `true` for the dark theme, `false` for the light one; unset, it follows the platform's colour scheme
- `Appearance.accent`: the colour the theme's roles are derived from, as Material's accent is
- `Appearance.highContrast`: the look's colours of more contrast, where it has them
- `Appearance.surface` and `Appearance.onSurface`: the ground and the colour on it, set outright, which stay set for everything in the item, whatever theme a part of it takes

Each look draws these its own way:

- **Material** builds a scheme of its own from them, and adds what is Material's alone (below).
- **Universal** draws `dark` as its dark theme, the accent as its accent, the surface as its background and the colour on it as its foreground.
- **Fluent, Windows, iOS and macOS** draw the item with a scheme of the look's own: the accent is Fluent's and macOS's accent, Windows' highlight and iOS's tint, and the surface and the colour on it are the ground a `Pane` paints and a `Label`'s colour.
- **Basic and Fusion** draw with `palette`: a control's colours nobody set are the style's for the item's light or dark and accent, and its `window` and `windowText` are the surface and the colour on it. A palette colour you set wins, and `highContrast` changes nothing there.

Material adds:

- `Material.surfaceContainer` and `Material.elevation`: what is Material's alone, the colour bars are drawn in and how high an item stands
- `Material.scheme`: the scheme the item is drawn with, read-only, for an item of your own to take its colours from (`Material.scheme.primary`)

`Material.dark`, `Material.seed`, `Material.surface` and `Material.onSurface` are still read and written, and `ljos check` warns where a file writes one, naming the `Appearance` member it is.

Write this as `Main.ljos` and run `ljos check` on its directory:

```ljos
import Ljos.Ui
import Ljos.Layout
import Ljos.Controls.Material

Pane {
    Appearance.dark: true
    Appearance.accent: "#009688"

    Column {
        spacing: 12

        Button {
            text: "Accent button"
            primary: true
        }

        Switch {
            text: "Notifications"
        }
    }
}
```

Both the `Button` and the `Switch` take the dark theme and teal accent set on the enclosing `Pane`, which paints the dark theme's surface behind them. You can also set a role outright on a container, as a tool bar's `surfaceContainer` or the text's `onSurface`; a `Pane` with `Appearance.dark: false` paints the light surface the text is read on, whatever the reader's scheme:

```ljos
import Ljos.Ui
import Ljos.Layout
import Ljos.Controls.Material

Pane {
    width: 300
    height: 120
    Appearance.dark: false
    Material.surfaceContainer: "#123456"
    Appearance.onSurface: "#234567"

    Column {
        padding: 12
        spacing: 8

        Label {
            text: "Takes the on-surface colour"
        }

        ToolBar {
            width: 200

            Label {
                text: "On the surface container"
            }
        }
    }
}
```

Qt's attached `Material.theme`, `Material.accent`, `Material.foreground`, `Material.background`, `Material.primary` and `Material.elevation` are `Appearance.dark`, `Appearance.accent`, `Appearance.onSurface`, `Appearance.surface`, `Material.surfaceContainer` and `Material.elevation`, and a highlighted Material `Button` is a `primary` one: `ljos migrate` writes a file of Qt's Material style in Ljós's API so. A file that sets `Material.roundedScale`, `Material.System` or another member Ljós has nothing like yet, sets `Material.theme` to anything but `Material.Dark` and `Material.Light` (a value held elsewhere may be `Material.System`), or reads `Material` in a script, is kept as Qt's QML and says why.

### Universal

`Ljos.Controls.Universal` is Qt's Universal look in Ljós's API. Set its theme and colours with `Appearance`, as in every look:

```ljos
import Ljos.Ui
import Ljos.Layout
import Ljos.Controls.Universal

Pane {
    id: pane
    property bool night: true
    Appearance.dark: night
    Appearance.accent: "#3e65ff"

    Column {
        spacing: 12

        Button {
            text: pane.night ? "Switch to light" : "Switch to dark"
            onClicked: pane.night = !pane.night
        }

        Label {
            text: "Takes the theme of the pane"
            color: Universal.baseHighColor
        }
    }
}
```

Universal's read-only colours, such as `Universal.baseHighColor` and `Universal.altHighColor`, follow the appearance the item is in. A file that reads them is tied to Universal; one that sets only `Appearance` moves to another look by its import.

Qt's attached `Universal.theme`, `Universal.accent`, `Universal.foreground` and `Universal.background` are `Appearance.dark`, `Appearance.accent`, `Appearance.onSurface` and `Appearance.surface`, and a named colour such as `Universal.Cobalt` is its hex (`"#3e65ff"`): `ljos migrate` writes a file of Qt's Universal style in Ljós's API so. A file that sets `Universal.theme: Universal.System`, which Ljós's theme has nothing like yet, is kept as Qt's QML. In Qt's QML, `QtQuick.Controls.Universal` stays as Qt draws it: light where no item sets its theme.

## Customising parts and writing a custom style

You can customise an individual control without writing a full style:

- **Palettes and fonts**: Colours and fonts set or bound on a control (including controls instantiated later by a `Loader`) propagate to the items inside it and update whenever a binding changes.
- **Replacing `background`, `contentItem`, or `padding`**: Assigning your own item to `background` or `contentItem` replaces that part of the active style. If you assign it when the control is declared, the style's default part is never created; if you swap a `contentItem` later, the previous item is hidden and its `parent` is cleared.

To build a custom style for your application, create a `qmldir` module containing QML files named after the controls you want to restyle—for example, a `Button.qml` whose root item is `T.Button` from `QtQuick.Templates`. When your custom style is selected, its `Button` replaces the one in `QtQuick.Controls`, and any control your module does not define is taken from its fallback style (which defaults to Basic). To name another fallback style, set the `QT_QUICK_CONTROLS_FALLBACK_STYLE` environment variable or `FallbackStyle=` in the `[Controls]` group of the configuration file.

## Limits

- There are no Windows or iOS styles; on Linux the platform style is Fusion.
- The macOS style differs from Qt's: Qt ships it only on macOS, drawn with native frameworks, and falls back to Fusion for the controls it does not support yet. Ljós compiles it on every platform, draws `Button` itself and takes every other control from Basic. An `icon.name` naming an SF Symbol, or a freedesktop icon Qt maps to one, shows the symbol in any application run on macOS or iOS, with or without a window; on a Linux desktop a freedesktop name shows the desktop icon theme's picture, and a name shows nothing on other platforms or in `ljos render`'s pictures; give the button an `icon.source` for those, or let its `text` be its tooltip and accessible name, as a toolbar item does. A program that chooses no style on macOS still gets Basic, where Qt's default there is its macOS style: Ljós's draws only `Button` so far, so it is used only when a program imports it or names it in `QT_QUICK_CONTROLS_STYLE`.
- Material's `variant` and `shade()` are not available, and the built-in styles draw Basic's shapes in each style's metrics and colours rather than the full Material or Fluent visual effects.

## See also

- [Controls Overview](./overview.md)
- [Buttons and Toggles](./buttons-and-toggles.md)
