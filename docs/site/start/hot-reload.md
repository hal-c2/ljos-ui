---
title: Hot Reload
description: Update interface files, scripts and images in a running application with ljos run --watch, understand what state is kept across saves, and ship signed production bundles.
section: start
order: 6
---

# Hot Reload

This page explains how `ljos run --watch` updates a running application when you save a file, how Ljós matches objects to preserve their state, what forces a remount or restart, and how production bundles work.

## Running with `--watch`

Start your application with `--watch` to enable hot reload:

```sh
ljos run --watch Main.ljos
```

The file watcher monitors `.ljos`, `.qml`, `.js`, `.mjs`, `.ts`, `.lts`, `qmldir` and `CMakeLists.txt` files, as well as image files under the project directory. After your editor finishes writing (following a 15 ms quiet window so multi-file saves batch into a single reload), Ljós recompiles the changed files and any files that reference their types, rebuilds the scene roots and transfers state from the old tree to the new one.

The old roots are destroyed only after all new roots have been created, so a reload applies as a whole or not at all.

When you also pass `--mcp=inspect,mutate`, a coding agent can trigger a reload explicitly with the `app_reload` tool or inspect the reload status in `app_status` (`/reload/watched`, `/reload/generation`, `/reload/last/outcome` and `/reload/warnings`).

The warnings are the compiler's on the files that are loaded, each with `file` (from the project's root, as in a reload's error), `line`, `column` and `message`. They come from the compiler alone, so a `console.log` can't add one. A reload that was applied replaces them and one that failed leaves them. Those the last reload made come first. A file compiled when a `Loader` asks for it has the compiler's own at once, and the reload's advice on `id`s once a reload compiles it again. At most 20 are listed in 8 KiB, and a `file` is never cut: `warnings_truncated` says when the list was cut and `warnings_omitted` how many are not in it.

## Running against another module directory

```sh
ljos run --watch --alias App.Media=mocks/Media Main.ljos
```

`--alias MODULE=DIR` (repeatable) imports `MODULE` from `DIR` rather than from the module's own directory, for example a stand-in that answers as the real module would. The directory must describe the module in a `qmldir` or `CMakeLists.txt`; otherwise Ljós refuses it and names both. Its files are watched like the project's. While the application runs, an agent can switch with `app_alias` (`{"module": "App.Media", "dir": "mocks/Media"}`, or `"dir": null` to go back); the switch reloads, the objects made from the module are made anew and the rest of the state is kept. `app_status` lists the aliases in force under `/reload/aliases`.

## A theme file

A `theme.json` beside the entry sets the roles of `Ljos.Design` without changing any `.ljos` or `.qml` file; `--theme FILE` names another file:

```json
{
  "Colors": { "accent": { "light": "#6a1b9a", "dark": "#9c4dc4" } },
  "Spacing": { "md": 20 },
  "Typography": { "bodySize": 15 }
}
```

A colour is one string for light and dark, or an object with any of `light`, `dark`, `lightHigh` and `darkHigh`; a variant it leaves out is the module's own. Under `--watch` an edit of the file sets the roles again and makes nothing again, so the application keeps its state. A file that cannot be read, names a role the module does not have, or makes text too faint to read (below WCAG's 4.5:1) is refused with its file and line, and the theme before stays. Removing the file gives the module's own values back. The roles and their values are listed in ARCHITECTURE.md section 12.1.

## How objects are matched across a save

Ljós identifies each object across a reload by its `ObjectKey` (`(ComponentId, key)`), choosing the key in this priority order:

1. `id` (the identifier inside the component);
2. `objectName` (if it is a string literal);
3. `(TypeId, sibling_index_among_same_type)` as a structural fallback.

If you insert a new sibling of the same type above an existing item that has neither an `id` nor an `objectName`, its sibling index shifts. Both `ljos check` and the reload compiler warn when a stateful item lacks an `id` or `objectName` so you can give it a stable identity.

## What is kept across a save

When an object matches its counterpart from before the save, Ljós carries its live state across:

- **Script-assigned properties:** Any property you assigned from a signal handler, JavaScript function or `Component.onCompleted` keeps its assigned value, even if the literal default in the file changed.
- **Bindings and handlers:** Property bindings and signal handler bodies always come from the newly saved file and re-evaluate against the preserved state.
- **Focus and text editing:** A focused `TextInput` or `TextField` keeps keyboard focus, its `text`, `cursorPosition` and text selection.
- **Controls and views:** Checked states, slider values, `SwipeView` and `TabBar` `currentIndex`, `ScrollView` and `Flickable` scroll positions (`contentX`, `contentY`), `StackView` navigation depth and open `Popup` or `Dialog` instances stay in place.
- **Dynamic items and loaders:** `Repeater` delegates, `ListModel` rows modified at run time and active `Loader` items preserve the state of their children.
- **Running timers:** A running `Timer` keeps its elapsed time towards its next trigger rather than starting its interval over from zero.
- **Pictures:** When you save an image file (such as a `.png` or `.jpg`) under the project, the image cache drops the old entry after the quiet window and every `Image`, `BorderImage` and `AnimatedImage` using that file or resource URL reloads the picture without reloading the object tree.
- **Rust state:** Native Rust types that implement `Migrate { VERSION, snapshot, migrate }` or register properties with `register_reload_state` carry their state across reloads. If `migrate` fails, the object remounts with its default values and reports the failure.

For example, if you run this file, click the area to set `label.text = "clicked"`, and then save a change to `label`'s default `text` and `font.size`:

```ljos
import Ljos.Ui
import Ljos.Core

Item {
    width: 200
    height: 100

    Text {
        id: label
        color: palette.windowText
        text: t`initial`
        font.size: 14
    }

    PointerArea {
        Accessible.role: Accessible.Button
        Accessible.name: t`Change label`
        activeFocusOnTab: true
        Keys.onSpacePressed: label.text = "clicked"
        Keys.onReturnPressed: label.text = "clicked"
        anchors.fill: parent
        onClicked: label.text = "clicked"
        Rectangle {
            anchors.fill: parent
            fill: "transparent"
            border.color: palette.highlight
            border.width: 2
            visible: parent.activeFocus
        }
    }
}
```

After saving `text: "updated"` and `font.size: 24` on `label`, `label.text` remains `"clicked"` (because script-assigned values win over literal defaults), while `label.font.size` updates to `24`.

## Lifecycle signals and resetting state

- `Component.onCompleted` does **not** run again on an object that was preserved across a reload. It only runs on newly added objects.
- `Component.onReloaded` is a development-only signal handler that runs on preserved objects after each reload when you need custom refresh logic:

```ljos
import Ljos.Ui
import Ljos.Core

Item {
    id: root
    property int reloads: 0
    Component.onReloaded: root.reloads += 1
}
```

- Adding `pragma LjosReload: reset` at the top of a file forces that component to remount from scratch on reload instead of preserving its state:

```ljos
pragma LjosReload: reset
import Ljos.Ui

Item {
    id: root
    property int count: 0
}
```

## What is not kept or forces a restart

- **Removed or re-typed objects:** If you delete an item from a file or change its type (for example, changing a `Rectangle` with `id: box` into an `Item` with `id: box`), the old object is destroyed (`Component.onDestruction` runs) and the new object is mounted fresh (`Component.onCompleted` runs).
- **Syntax and compile errors:** If a save fails to parse or compile, the watcher waits one additional quiet window in case your editor wrote the file in parts. If the file still fails to compile, the running scene is untouched, `Runtime.lastError` is set, and an error banner shows the diagnostic until a valid save clears it.
- **What forces a full restart:** Changing a singleton's shape, adding a new native Rust module or a failed JavaScript module fallback requires restarting the process. Ordinary JavaScript modules (`.js`, `.mjs`) reload through generation-tagged specifiers.

## Production bundles

The parser and hot-reload watcher live behind the `dev` feature of `ljos_shell`; a release shell built without `dev` links no parser at all.

For shipped applications, [`ljos bundle DIR`](./cli.md#ljos-bundle) compiles the QML into a pack the program carries and, by default, shakes the program: it keeps only the types, style files and dependencies the QML reaches. The program carries what it kept, and its build writes the same as `kept.json` beside the pack.

An update of a shaken program's QML must reach only what the program kept. Make it for the program, and ask whether it fits before you ship it:

```sh
ljos update new-qml --for ./my-app --out my-app.update
# fits ./my-app (shaken as types): reaches QtQuick
# wrote my-app.update (…)
```

`--for` takes the installed program's binary or its `kept.json`; `ljos bundle new-qml --update-for ./my-app` does the same. An update that reaches a type, style file or dependency the program was built without prints `does not fit`, names what is missing and the `--keep` (of a type or a style file) or `--with` that would keep it, exits with status 2 and writes nothing. The program checks again before it runs an update (`ljos::App::update`, `packed-app --update FILE`): it refuses one that does not fit with an error naming what is missing, and keeps running the pack it was built with. A program its users may change, built with the compiler or with `--shake none`, keeps everything and takes any update. An update made by another release of Ljós, whose pack or compiled QML the program does not read, is refused, and the refusal names both releases.

The planned production bundle adds a signed manifest (an `ed25519` signature, a BLAKE3 hash per file, the `rquickjs` bytecode version) and A/B slots that promote a new bundle only after a healthy start. These are not built yet. Bundles contain only compiled QML, JavaScript and assets, never native machine code, so they stay within Apple App Store and Google Play rules for interpreted updates.

## See also

- [Your first app](./first-app.md)
- [Command-line reference](./cli.md)
- [MCP servers for agents](./mcp.md)
