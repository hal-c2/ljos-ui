---
title: Components and Dynamic Objects
description: Define reusable components in files or inline, enforce required properties, load items with Loader, and create or destroy objects from JavaScript.
section: language
order: 4
---

# Components and Dynamic Objects

After reading this page, you will be able to define file components and inline components, mark properties as `required`, load and swap components with `Loader`, and create or destroy objects dynamically from JavaScript.

## File components and `.ui.ljos` forms

Every `.ljos` or `.qml` file whose name starts with an upper-case letter and that has a root object defines a component type named after the file. A file holding only `export component` declarations has no root object and defines no type of its own name. Other files in the same directory—or in a directory that imports it—can instantiate that type by name. When an instance of a file component logs a warning about itself, the message names the file's component type (`QML MyCol: ...`).

Form files ending in `.ui.ljos`, such as `PanelForm.ui.ljos`, define a component named by the part before `.ui.ljos` (`PanelForm`), as the `.ui.qml` files visual design tools write do. A companion `Panel.ljos` file can use `PanelForm` as its root element and attach bindings and signal handlers to the objects exposed through aliases on the form:

```ljos file=PanelForm.ui.ljos group=panel
// PanelForm.ui.ljos
import Ljos.Ui

Item {
    property alias actionButton: button
    property int level: 1

    Rectangle {
        id: button
        width: 80
        height: 32
        fill: palette.accent
    }
}
```

```ljos group=panel
// Panel.ljos
import Ljos.Ui

PanelForm {
    level: 2
    actionButton.fill: palette.link
}
```

A file built on another one can declare a property under a name the other file already uses. The object then has both properties. Code in the first file keeps reading and writing its own; the second file, and everything that uses it, gets the new one. That holds for a name the first file uses for a property. A function or a signal of the first file is replaced instead: whatever the second file declares under its name, a property too, is what both files find.

## Inline components

You can declare reusable components inside a `.ljos` file using the `component <Name>: <BaseType> { ... }` syntax. Inline components can extend built-in types or file components, declare their own properties and default aliases, and be instantiated anywhere in the file or tested with `instanceof`:

```ljos
import Ljos.Ui
import Ljos.Layout

Item {
    id: root
    width: 200
    height: 100

    component Tile: Rectangle {
        width: 40
        height: 40
        fill: palette.accent
    }

    Row {
        spacing: 8
        Tile {}
        Tile { fill: palette.link }
    }
}
```

## Required properties

A component can mark any property as `required`:

```ljos
import Ljos.Ui
import Ljos.Core

Rectangle {
    fill: palette.window
    required property string title
    required property int count

    width: 120
    height: 40

    Text {
        color: palette.windowText
        anchors.centerIn: parent
        text: t`${parent.title} (${parent.count})`
    }
}
```

When a component has required properties, every caller that instantiates it must supply them. In a `ListView` or `Repeater` delegate, required properties receive the corresponding model roles (`index`, `modelData`, or named roles from a `ListModel`). When creating an object dynamically with `Component.createObject(parent, props)`, omitting a required property causes `createObject` to return `null`, puts the `Component` into `Component.Error` status until a subsequent `createObject` call succeeds, and reports the missing property in `errorString()` and the log.

## `Component` and `Loader`

An inline `Component { ... }` block wraps an object tree as a factory without instantiating it immediately. A `Loader` instantiates a single item from either a `component` or a `source` URL, and destroys the item when `active` becomes `false` or `component` is reset to `undefined`:

```ljos
import Ljos.Ui
import Ljos.Core

Item {
    id: root
    width: 200
    height: 100
    property string events: ""

    Component {
        id: badge
        Rectangle {
            width: 60
            height: 24
            fill: palette.accent
            Component.onCompleted: root.events += "made "
            Component.onDestruction: root.events += "gone "
        }
    }

    Loader {
        id: loader
        component: badge
        onLoaded: root.events += "loaded "
    }

    function unload(): void {
        loader.active = false
    }
}
```

Key behaviours of `Loader` and `Component`:

- Every local file component or inline `Component` is loaded whole, so its `progress` is `1`.
- Setting `asynchronous: true` on a `Loader` defers creating its item until after the enclosing file has finished completing; while waiting, `loader.status` is `Loader.Loading` (`2`) and `loader.item` is `null`, before transitioning to `Loader.Ready` (`1`) and emitting `loaded`.
- When a `Loader` switches from one component to another, it destroys the old item first and creates the new one, emitting `onItemChanged` once from the old item to the new item without reporting an empty intermediate item (although reading `loader.item` from inside the new item's `Component.onCompleted` sees `null`).
- When `loader.active` is set to `false`, the loaded item is destroyed and `onItemChanged` and `onStatusChanged` fire before `onActiveChanged`.
- `loader.setSource(url, properties)` loads a component from `url` with initial property values, which may include `bind(() => ...)` expressions (`bind` is `Ljos.Core`'s; Qt writes `Qt.binding`).

## Creating and destroying objects from JavaScript

You can create objects imperatively in three ways:

1. Call `createObject(parent, properties)` on an inline `Component` or on a component returned by `Component.load(url)` (Qt's QML writes `Qt.createComponent(url)`).
2. Call `incubateObject(parent, properties)` on a `Component`, which returns an incubator whose `.object` holds the created instance.
3. Call `Component.createFromText(sourceText, parent, place)` to compile and instantiate source text at run time (Qt's QML writes `Qt.createQmlObject(qmlText, parent, url)`).

```ljos
import Ljos.Ui
import Ljos.Core
import Ljos.Layout

Item {
    id: root
    width: 240
    height: 120
    property int baseSize: 16

    Component {
        id: labelComp
        Text {
            color: palette.windowText
            text: t`Dynamic`
            font.italic: true
        }
    }

    Column {
        id: column
        anchors.fill: parent
    }

    Component.onCompleted: {
        labelComp.createObject(column, {
            "font.size": 20,
            text: bind(() => t`Size ${root.baseSize}`)
        })
    }
}
```

Initial property maps passed to `createObject` and `incubateObject` accept top-level properties, dotted value-type members (`"font.size": 20`; `font.pixelSize` in Qt's QML), grouped properties (`"border.width": 4`), and attached properties (`"Layout.fillWidth": true`, `"Accessible.name": "Open panel"`). Passing `bind(...)` for a top-level property installs a live binding in `setSource`, `createObject`, and `incubateObject`. For a dotted value-type member such as `"font.size"`, `createObject` evaluates the `bind` once at creation, whereas `incubateObject` keeps the member bound to the expression.

A `.ljos` file has no `destroy()`, and `ljos check` reports one. Give an object that has to go away to something that removes it: a view makes one object for each row of its model and removes the object with its row, and a `Loader` removes its object when `active` becomes `false`. In Qt's QML, and in a file with `pragma Scripts: JavaScript`, call `object.destroy()` (or `object.destroy(delayMs)`). Destruction runs `Component.onDestruction` handlers on child objects before their parent.

A script can only destroy what is its to destroy. The root of a file, a `Loader`'s `item`, a view's delegates and shared objects such as `Qt.application` belong to whatever made them: `destroy()` on one throws `Invalid attempt to destroy() an indestructible object`, and the object stays.

## See also

- [The Ljós language](overview.md)
- [Properties and bindings](properties-and-bindings.md)
- [Modules and imports](modules-and-imports.md)
- [TypeScript and JavaScript](javascript.md)
