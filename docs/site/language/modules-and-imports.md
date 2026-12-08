---
title: Modules and Imports
description: Import modules, directories, and TypeScript or JavaScript files, configure qmldir and singletons, and register native Rust types.
section: language
order: 5
---

# Modules and Imports

After reading this page, you will be able to import built-in modules, local directories, and JavaScript files, use namespace aliases, define singletons with `pragma Singleton` and `qmldir`, and understand how Ljós discovers modules and native Rust types.

## Importing modules, directories, and scripts

Every `.ljos` or `.qml` file declares the modules, directories, and scripts it uses with `import` statements at the top of the file:

```ljos group=imports
import Ljos.Ui
import Ljos.Core
import Ljos.Controls as Controls
import "parts"
import "rules.ts" as Rules

Item {
    id: root
    width: 240
    height: 120
    property Controls.AbstractButton heldControl: actionButton
    property int applied: 0

    Column {
        spacing: 8

        Controls.Button {
            id: actionButton
            text: t`Apply`
            display: Controls.AbstractButton.TextOnly
            onClicked: root.applied += 1
        }

        Badge {
            text: Rules.label(root.applied)
        }
    }
}
```

`Badge` is `parts/Badge.ljos`, a component of the imported directory:

```ljos file=parts/Badge.ljos group=imports
import Ljos.Ui

Rectangle {
    property alias text: label.text
    width: label.width + 16
    height: label.height + 8
    radius: 4
    fill: palette.alternateBase

    Text {
        id: label
        color: palette.windowText
        anchors.centerIn: parent
    }
}
```

`Rules.label` is a function of `rules.ts`, a typed TypeScript module. It imports `t` and `plural` from `@ljos/core`, because they are not in scope on their own in a `.ts` module:

```ts file=rules.ts group=imports
import { t, plural } from "@ljos/core";

export function label(count: number): string {
    return count === 0 ? t`Not applied yet` : plural(count, { one: "Applied # time", other: "Applied # times" });
}
```

Ljós supports four forms of `import`:

- **Module imports** (`import Ljos.Ui`, `import Ljos.Controls`, `import Ljos.Design`, or, in a `.qml` file, Qt's QML modules such as `import QtQuick`, `import QtQuick.Controls` and `import QtQuick.Layouts`): bring the types and singletons of a named module into scope. Adding `as <Namespace>` qualifies those types and their enumerations under `<Namespace>` (for example, `Controls.AbstractButton` or `Controls.AbstractButton.TextOnly`).
- **Directory imports** (`import "parts"` or `import "look"`): bring all `.ljos` and `.qml` component files (and any `pragma Singleton` files or `qmldir` declarations) in that relative directory into scope.
- **TypeScript imports** (`import "filter.ts" as Logic`): load a `.ts` module, check it, and expose what it exports under the qualifier `Logic`. Its types are checked against every call the `.ljos` file makes.
- **JavaScript imports** (`import "legacy.js" as Legacy`): load a `.js` file and expose its top-level functions and variables under the qualifier `Legacy`. Prefer a typed `.ts` module; because a `.js` script has no types, a `.ljos` file importing one needs `pragma Scripts: JavaScript` unless a matching `.d.ts` file sits beside it.

Enumeration keys can be read from any imported type, whether or not the script is inside an instance of that type (`Align.HCenter`, `Font.Bold`), or through the module's import namespace (`Controls.ScrollBar.AlwaysOn`, `Controls.ScrollBar.Policy.AlwaysOff`).

## Module discovery and `qmldir`

When building a project graph, Ljós discovers modules from `qmldir` files and from CMake `qt_add_qml_module` definitions. <!-- check: verify exact `qt_add_qml_module` arguments read by module discovery -->

A `qmldir` file in a module or directory lists the module's types and singletons:

```text
module MyProject.Style
singleton Theme 1.0 Theme.ljos
Card 1.0 Card.ljos
```

Note that `qmldir` directives `depends`, `import`, `optional import`, `prefer`, `plugin`, and `typeinfo` are not implemented yet.

When resolving a relative URL with `url(path)` or loading an asset from a component, Ljós resolves the address against the file where the call or component is written, following RFC 3986 (removing `.` and `..` segments and keeping a trailing slash on directory paths).

A `url` property keeps a relative address as it is written, as in Qt 6. What uses it resolves it from its own file. So `Avatar { source: "red.png" }`, written in `Main.ljos` for an `Avatar` of `Ljos/Components/`, makes the component's `Image` look for `Ljos/Components/red.png`. Resolve the address where you write it, with `url("red.png")` (`Ljos.Core`; `Qt.resolvedUrl("red.png")` in Qt's QML), so that it names the file beside `Main.ljos`. A component that hands a `url` on to its items can say this in its documentation.

## Singletons

A singleton is a `.ljos` or `.qml` file that begins with `pragma Singleton` and is registered with a `singleton` line in `qmldir` (or imported from a directory):

```ljos file=Theme.ljos group=theme
// Theme.ljos
pragma Singleton
import Ljos.Ui
import Ljos.Core

Object {
    enum Mode { Light, Dark }
    property int base: 4
    property int twice: base * 2
    property color accent: "#336699"
    function scaled(n: int): int { return n * base }
}
```

```ljos group=theme
// Main.ljos
import Ljos.Ui

Item {
    width: 200
    height: 100
    property int marginSize: Theme.scaled(3)
    property int darkKey: Theme.Mode.Dark

    Rectangle {
        anchors.fill: parent
        anchors.margins: parent.marginSize
        fill: Theme.accent
    }
}
```

A singleton is created lazily the first time a file reads it. By default, one instance is shared across the engine; if a file singleton reads a per-window native singleton, Ljós creates one instance per window.

## Native Rust modules and `ljostypes.json`

Applications can expose native Rust types to `.ljos` and `.qml` files using `#[derive(LjosObject)]`, `#[ljos_impl]`, and `ljos::module!`. Properties declared on a Rust type are `final`, and `Object` is its implied base type (`objectName`).

During ahead-of-time compilation, `TypeOracle` resolves types from three sources:

1. Ljós's built-in type table.
2. An optional table of the upstream modules' types, which `ljos check --port` compares against (see [Bringing existing QML](porting-from-qt.md)).
3. Your application's native Rust types, read either directly from `MetaObject`s in an `EngineOracle` or from a `ljostypes.json` file.

Running your application with `LJOS_TYPES=write` writes out `ljostypes.json`, which you can pass to `ljos::build::compile_dir_with_types` (or let `ljos::build::compile_dir` pick up) so that unknown properties or handlers on your native Rust types are caught as compile errors at build time. `ljos run` reads the same file to [preview a project without its Rust](../rust/native-types.md#previewing-without-your-rust).

## See also

- [The Ljós language](overview.md)
- [Components and dynamic objects](components.md)
- [TypeScript and JavaScript](javascript.md)
- [Bringing existing QML](porting-from-qt.md)
