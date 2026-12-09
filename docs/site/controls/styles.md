---
title: Styles
description: Select a built-in style at startup or in a file, configure Material and Universal attached properties, or replace control parts.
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

Ljós keeps Qt's style modules (Material, Universal, Fusion, macOS) as each style's own API; if a file imports one by name—such as `import QtQuick.Controls.Material`—it always uses that style regardless of the startup setting or platform default.

Each style brings its own default control sizes:

- **Fusion**: `Button` is `80 × 24` with `padding: 4`
- **Material**: `Button` is `64 × 52` and `TextField` is `120 × 56`
- **Universal**: `Button` is `32 × 32`
- **macOS**: `Button` is `64 × 21` empty or with a short one-line label, and grows with larger content; it is a small rounded rectangle, and a flat button has no plate until held down, checked or highlighted, which is the shape of a toolbar item

## Material and Universal attached properties

When you use the Material or Universal style, you can configure themes and colours on any item, window, or control using attached properties. Those properties propagate down the item tree to child controls, update derived colours automatically when the theme changes, and reset to their inherited value when assigned `undefined`.

For `Material`:

- `Material.theme`: `Material.Light` (`0`), `Material.Dark` (`1`), or `Material.System` (`2`), which follows the platform's colour scheme
- `Material.accent`, `Material.primary`, and `Material.foreground`: inherited down the item tree (including named colours such as `Material.Teal` `8` or hex colour strings)
- `Material.elevation`: stays local to the control it is set on and is not inherited by child controls

Material is one of Qt's styles, and Ljós keeps Qt's style modules as each style's own API, so this example is Qt's QML. Write it as `Main.qml` and run `ljos check` on its directory:

```qml
import QtQuick
import QtQuick.Controls.Material

Pane {
    Material.theme: Material.Dark
    Material.accent: Material.Teal

    Column {
        spacing: 12

        Button {
            text: "Accent button"
            highlighted: true
        }

        Switch {
            text: "Notifications"
        }
    }
}
```

Both the `Button` and the `Switch` inherit the dark theme and teal accent attached to the enclosing `Pane`, which paints the dark theme's background behind them. You can also set `Material.primary` and `Material.foreground` on a container; a `Pane` with `Material.theme: Material.Light` paints the light background the dark foreground is read on, whatever the reader's scheme. This example is also Qt's QML, using Material's own module:

```qml
import QtQuick
import QtQuick.Controls.Material

Pane {
    width: 300
    height: 120
    Material.theme: Material.Light
    Material.primary: "#123456"
    Material.foreground: "#234567"

    Column {
        padding: 12
        spacing: 8

        Label {
            text: "Takes the foreground colour"
        }

        Button {
            text: "Inherits the primary colour"
        }
    }
}
```

For `Universal`, `Universal.theme` accepts `Universal.Light`, `Universal.Dark` (`1`), or `Universal.System` (the platform's colour scheme), and `Universal.accent` sets the accent colour. Universal is one of Qt's styles, kept as its own API, so this example is Qt's QML:

```qml
import QtQuick
import QtQuick.Controls.Universal

Pane {
    id: pane
    property bool dark: true
    Universal.theme: dark ? Universal.Dark : Universal.Light

    Column {
        spacing: 12

        Button {
            text: pane.dark ? "Switch to light" : "Switch to dark"
            onClicked: pane.dark = !pane.dark
        }

        Label {
            text: pane.dark ? "Dark theme inherited" : "Light theme inherited"
        }
    }
}
```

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
