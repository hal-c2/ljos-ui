---
title: Your First App
description: Write a Ljós file, check it from the command line, open it in a window with ljos run and update it live with --watch.
section: start
order: 4
---

# Your First App

In this guide you will write a small Ljós application, check, audit and format it from the command line, open it in a window with `ljos run`, and edit it while it runs with `--watch`.

## Start with `ljos new`

`ljos new` makes a directory with an application that runs:

```sh
ljos new counter
cd counter
ljos run
```

A window opens with a button that counts its clicks. The directory holds the window (`Main.ljos`), a test of it (`Main.test.ts`), the application's settings (`Cargo.toml`) and a `.gitignore`. The rest of this guide writes a window of its own, so you see each part of the file.

## Write a Ljós file

Replace what is in `Main.ljos` with this, and delete `Main.test.ts`, which tests the window you replaced:

```ljos
import Ljos.Ui
import Ljos.Core
import Ljos.Layout
import Ljos.Controls

Rectangle {
    id: root
    width: 300
    height: 200
    fill: palette.base

    property int count: 0

    Column {
        anchors.centerIn: parent
        spacing: 12

        Text {
            id: label
            color: palette.text
            text: t`Count: ${root.count}`
            font.size: 20
            align: Text.AlignHCenter
        }

        Button {
            id: bumpButton
            text: t`Increment`
            onClicked: root.count += 1
        }
    }
}
```

## Check and format the file

Before opening a window, run `ljos check` on the directory to verify that your file compiles cleanly and passes the accessibility and design lints:

```sh
ljos check .
```

```text
1 files, 0 errors, 0 warnings
```

Run `ljos audit` on the entry file to check the drawn scene as well:

```sh
ljos audit Main.ljos
```

`ljos audit` opens `Main.ljos` without a window and checks colour contrast, text size, target size, focus and layout across light and dark schemes, high contrast, larger text and a small window. It exits with status `1` on an error.

You can also format the file in place using `ljos fmt`:

```sh
ljos fmt Main.ljos
```

`ljos fmt` lays out `.ljos` and `.qml` files with one member per line and four spaces per indentation level while keeping your comments intact. In a `.ljos` file it indents your code by how it nests and leaves the rest of each line as you wrote it, as it does for `.lts` and `.ts` modules.

## Run the application

Open `Main.ljos` in a window with `ljos run`:

```sh
ljos run Main.ljos
```

Without `--size`, `ljos run` opens the window at the root item's own `width` and `height` (`300` by `200` logical pixels here). If a root item leaves a dimension at `0`, that side defaults to `800` by `600`. You can override the window size from the command line with `--size`:

```sh
ljos run --size 400x300 Main.ljos
```

Click the **Increment** button a few times. Each click updates `root.count`, and the `Text` binding updates `` t`Count: ${root.count}` `` immediately.

## Edit live with `--watch`

Stop the previous run and start `ljos run` again with `--watch`:

```sh
ljos run --watch Main.ljos
```

Click **Increment** until the counter reads `Count: 3`. Leave the window open, then edit `Main.ljos` in your editor to change the background colour, the heading text and add a second button:

```ljos
import Ljos.Ui
import Ljos.Core
import Ljos.Layout
import Ljos.Controls

Rectangle {
    id: root
    width: 300
    height: 200
    fill: palette.button

    property int count: 0

    Column {
        anchors.centerIn: parent
        spacing: 12

        Text {
            id: label
            color: palette.buttonText
            text: t`Total clicks: ${root.count}`
            font.size: 20
            font.weight: Font.Bold
            align: Text.AlignHCenter
        }

        Button {
            id: bumpButton
            text: t`Increment`
            onClicked: root.count += 1
        }

        Button {
            id: resetButton
            text: t`Reset`
            onClicked: root.count = 0
        }
    }
}
```

As soon as you save `Main.ljos`:

- The window stays open and changes its background from `palette.base` to `palette.button`.
- `root.count` keeps its value (`3`), because it was assigned by a script handler (`onClicked: root.count += 1`) and `root` is matched across the reload by its `id`.
- `label.text` re-evaluates its new binding and shows `"Total clicks: 3"` in bold.
- The new **Reset** button appears below **Increment**.

If you make a syntax mistake while editing and save the file, the running application stays alive and shows an error banner with the file, line and column. When you fix the mistake and save again, the banner clears and the new code applies in place.

## Render a picture without a window

You can also draw the project to a PNG image headlessly with `ljos render`:

```sh
ljos render . --out preview.png --settle 0
```

This renders `Main.ljos` using the bundled font for deterministic output and writes `preview.png` at `300` by `200` pixels.

## Build a program

`ljos bundle` builds the directory into one program that needs neither `ljos` nor your files. It needs Rust, from [rustup](https://rustup.rs), and the first build compiles the toolkit:

```sh
ljos bundle
./target/bundle/counter
```

That program is made as small as it can be, which takes minutes each time. While you are still trying things out, `ljos bundle --profile trial` builds a larger one in seconds, once it has compiled the toolkit for it.

## See also

- [Command-line reference](./cli.md)
- [Hot reload](./hot-reload.md)
- [Testing](./testing.md)
- [Observer](./observe.md)
