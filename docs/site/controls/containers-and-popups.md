---
title: Containers and Popups
description: Group and navigate content with Pane, Frame, GroupBox, Page, ScrollView, TabBar, SwipeView, StackView, Popup, Dialog, Drawer, Menu, and ToolTip.
section: controls
order: 4
---
# Containers and Popups

Use container controls to group items, add headers or scroll bars, and switch between pages; use popups, dialogs, drawers, menus, and tool tips to show transient surfaces above the window.

## `Pane`, `Frame`, `GroupBox`, `Page`, and `ScrollView`

`Pane` provides a padded surface with a `#ffffff` background in the Basic style. When empty, its implicit size equals its padding (`24 × 24` from `padding: 12`), and any items declared inside it become children of its `contentItem` (`contentWidth`, `contentHeight`).

`Frame` is also as large as its padding when empty, with a transparent background and a `1` px border (`#bdbdbd`) that follows `palette.mid`. `GroupBox` builds on `Frame`: without a `title`, it draws like a plain frame; when `title` is set, it displays the title at `x: 12` in a replaceable `label` item and starts the frame below the title.

Write this as `Main.ljos` and run `ljos check` on its directory:

```ljos
import Ljos.Ui
import Ljos.Core
import Ljos.Layout
import Ljos.Controls

Column {
    padding: 12
    spacing: 12

    Pane {
        padding: 12

        Label {
            text: t`A pane around its content`
        }
    }

    Frame {
        Label {
            text: t`A frame draws a line round its content`
        }
    }

    GroupBox {
        title: t`Options`

        Column {
            spacing: 6

            CheckBox {
                text: t`Show hidden files`
            }
        }
    }
}
```

`Page` places its `header` at the top and its `footer` at the bottom, both stretched to the page's width, with `contentItem` between them inside the padding and spacing (plus a `title` property). An empty `Page` has size `0 × 0`, and hiding `header` gives its vertical space back to the content.

`ScrollView` has size `0 × 0` when empty. When given one child item, its internal `Flickable` fills the view inside the padding. `ScrollBar.vertical` runs down the right edge and `ScrollBar.horizontal` runs along the bottom edge, each sized to the share of content currently in view; switching a scroll bar off via its attached policy removes it so it takes no room.

## `Popup`, `Dialog`, and `Drawer`

`Popup` is the base for transient overlays. It starts closed (`visible: false`), sizes itself to its content plus padding, and positions itself relative to the top-left corner of the parent item that declared it, moving if that parent moves. Calling `open()` or setting `visible: true` emits `aboutToShow` and then `opened`; calling `close()` or setting `visible: false` emits `aboutToHide` and then `closed` (calling `open()` when already open or `close()` when already closed does nothing). A popup with an `enter` or `exit` transition is `opened` when its enter transition has run and `closed` when its exit transition has finished; with reduced motion, a transition that would move the popup fades it instead.

By default (`closePolicy`), a non-modal popup closes when the user presses outside it or presses Escape. If two popups are stacked, pressing on the lower popup closes only the top one; pressing beside a `modal: true` popup does not close a non-modal popup underneath it.

`Dialog` adds a bold `title` header and a `standardButtons` footer (such as `Dialog.Ok` and `Dialog.Cancel`), starting with `title: ""`, `standardButtons: 0`, and `result: 0`. If a dialog has neither a title nor buttons, neither bar is shown; when closed, neither bar contributes to its size. Calling `accept()` sets `result` to `1`, emits `accepted`, closes the dialog, and emits `closed`; `reject()` does the same with `rejected`, and `done(result)` closes the dialog with any integer `result` you pass.

```ljos
import Ljos.Ui
import Ljos.Core
import Ljos.Controls

Item {
    width: 300
    height: 200

    Dialog {
        id: confirm
        title: t`Delete the file?`
        standardButtons: Dialog.Ok | Dialog.Cancel
        modal: true

        Label {
            text: t`This cannot be undone.`
        }

        onAccepted: result.text = t`Deleted`
        onRejected: result.text = t`Kept`
    }

    Button {
        text: t`Delete`
        onClicked: confirm.open()
    }

    Text {
        id: result
        color: palette.windowText
        y: 60
    }
}
```

`Drawer` is a popup that slides in from a window edge (`edge`: `Edge.Top` `1`, `Edge.Left` `2`, `Edge.Right` `4`, or `Edge.Bottom` `8`). Its `position` runs from `0` (hidden) to `1` (fully open), and it is modal by default, dimming the window behind it unless `modal` is false. When `interactive` is true, dragging from within `dragMargin` of the edge pulls the drawer in: releasing a closed drawer before `position` reaches `0.3` snaps it shut, releasing at or past `0.3` opens it, and releasing an open drawer above `0.7` keeps it open.

## `TabBar`, `SwipeView`, and `StackView`

`TabBar` divides its width evenly among its `TabButton` children (which are checkable and auto-exclusive), starts with the first button current (`currentIndex: 0`), and updates `currentIndex` whenever a tab button is clicked or checked.

In `Ljos.Controls` each tab is as wide as its text instead, from the start of the strip, so a strip of tabs reads as a row of words; give a `TabButton` a `width` and it keeps it.

`SwipeView` lays out its pages side by side (horizontal and `interactive: true` by default, with configurable `orientation`), sizing each page to the view. Setting `currentIndex` or swiping past the threshold moves to the target page, whereas a short swipe springs back. Binding `currentIndex` between a `TabBar` and a `SwipeView` keeps them in step:

```ljos
import Ljos.Ui
import Ljos.Core
import Ljos.Layout
import Ljos.Controls

Column {
    width: 300
    spacing: 0

    TabBar {
        id: bar
        width: parent.width
        currentIndex: swipe.currentIndex

        TabButton {
            text: t`Inbox`
        }
        TabButton {
            text: t`Sent`
        }
    }

    SwipeView {
        id: swipe
        width: parent.width
        height: 120
        currentIndex: bar.currentIndex

        Pane {
            Label {
                text: t`Inbox page`
            }
        }
        Pane {
            Label {
                text: t`Sent page`
            }
        }
    }
}
```

`StackView` manages a stack of pages (`depth`), starting on `initialItem`. You navigate with `push()`, `pop()`, `replace()`, and `clear()`. When you `push()` a page, the incoming page is activated before the outgoing page is deactivated, and pushing multiple pages at once instantiates them lazily as needed. When you `pop()` a page, the leaving page is deactivated first and destroyed if the stack created it from a component; calling `pop()` when only one page remains leaves that last page in place. A page is an item: a `Window` is none, and pushing one warns and leaves the stack as it was.

## `Menu`, `MenuBar`, and `ToolTip`

`Menu` starts with `count: 0` and collects declared `MenuItem` or `MenuSeparator` children in order. You can also modify it at run time with `addItem()`, `moveItem()`, and `takeItem()` (which removes and returns the item). Moving the pointer over an enabled `MenuItem` makes it current (disabled items and separators never become current), and resting the pointer on a sub-menu item opens the sub-menu after a brief pause. A `Menu` with more items than fit in the window is no taller than the window and scrolls. Right-clicking an item that has an attached `ContextMenu.menu` requests that menu at the click position.

`MenuBar` creates a `MenuBarItem` for each `Menu` added to it (`addMenu()`, `removeMenu()`, `count`), matching the height of its items and opening a menu as soon as the pointer presses its `MenuBarItem` (Escape or pressing outside closes it).

A `MenuBar` and a `DialogButtonBox` are `Container`s, as a `TabBar` and a `SwipeView` are: `insertItem()`, `moveItem()`, `takeItem()`, `currentIndex` and `contentModel` work on their items. The items of a `DialogButtonBox` are in the order the platform shows the buttons in, by `buttonLayout` and the role of each.

On macOS a `MenuBar` is the system's menu bar: it takes no room in its window, and the active window's bar is the one shown. Items titled "About…", "Settings…" or "Preferences…", and "Quit" or "Exit", move to the application menu. macOS lists the application's windows in the menu titled "Window". When that title is translated, say which menu it is with `SystemMenu.role` from `import Ljos`; such a menu is shown even when it has no items of its own:

```ljos
import Ljos.Controls
import Ljos.Core
import Ljos

Menu {
    title: t`Window`
    SystemMenu.role: SystemMenu.WindowRole
}
```

`SystemMenu.NoRole` keeps a menu titled "Window" from listing the windows. Elsewhere the attached property does nothing.

`Ljos.Platform.Menus` (Qt's `Qt.labs.platform`) has a `MenuBar` of the system's own, with `Menu`, `MenuItem` and `MenuSeparator`, for any window, a plain `Window` too. On macOS it is the system's menu bar, showing the active window's bar. A `MenuItem` takes `text`, `shortcut` (`Ctrl` is Command, `Meta` is Control), `enabled`, `visible`, `checkable`, `checked` and `role`, and emits `triggered` when chosen there. `MenuItem.AboutRole`, `PreferencesRole` and `QuitRole` move an item to the application menu whatever its text, and `NoRole` keeps it in its menu. Its `Menu` takes `SystemMenu.role` as well, to say which menu lists the windows. Where the system has no menu bar of its own, as on Linux and Windows, the bar shows nothing.

```ljos
import Ljos.Ui
import Ljos.Core
import Ljos.Controls

Item {
    width: 300
    height: 200

    Menu {
        id: fileMenu

        MenuItem {
            text: t`New`
            onTriggered: status.text = t`New chosen`
        }
        MenuItem {
            text: t`Open`
            onTriggered: status.text = t`Open chosen`
        }
    }

    Button {
        text: t`File`
        onClicked: fileMenu.open()
    }

    Text {
        id: status
        color: palette.windowText
        y: 60
    }
}
```

`ToolTip` displays short help text centered above its parent. Calling `show()` sets `text` and opens the tool tip; if `delay` is set, it waits before appearing (calling `hide()` during the delay cancels it), and if `timeout` is set, it closes automatically once the timeout expires.

## Notes

- `ToolTip` uses a single shared instance per window, and the attached `ToolTip` property reports that shared state while waiting for its `delay`.
- Where nothing sets them, the attached `ToolTip.delay` is `0` and `ToolTip.timeout` is `-1`, which is none, as in Qt 6.11. Qt 6.12 has `-1` and `10000`.
- When a popup closes, its item is hidden inside the window overlay rather than removed from the overlay tree.

## See also

- [Controls Overview](./overview.md)
- [Windows](./windows.md)
- [Accessibility](./accessibility.md)
