---
title: Windows
description: Manage top-level surfaces, visibility states, size limits, headers, footers, and close events with Window and ApplicationWindow.
section: controls
order: 6
---
# Windows

Use `Window` (`Ljos.Ui`) for a plain top-level window surface, or `ApplicationWindow` (`Ljos.Controls`) when you want a top-level window that provides a `header`, a `footer`, and automatic `font` and `palette` inheritance for controls inside it.

## `Window`, visibility, and size limits

A `Window` starts hidden (`visible: false`, `visibility: Window.Hidden` `0`), with size `0 × 0`, an empty `title`, and a white (`#ffffff`) background `color`. Its `visible` and `visibility` properties stay synchronised across the `Window.Visibility` states:

- `Window.Hidden` (`0`)
- `Window.AutomaticVisibility`
- `Window.Windowed` (`2`)
- `Window.Minimized` (`3`)
- `Window.Maximized` (`4`)
- `Window.FullScreen` (`5`)

You can change visibility by setting `visible` or `visibility`, or by calling `show()`, `hide()`, `showNormal()`, `showMaximized()`, `showFullScreen()`, and `showMinimized()`. Showing a hidden window puts it in `Windowed` state, except that hiding a maximized window and showing it again restores its maximized state. `Window.AutomaticVisibility` leaves it to `visible`: it makes a shown window `Windowed`, and does not show a hidden one. A hidden window whose `visibility` you set to `Window.Hidden` stays hidden when you set `visible` to `true`, until you give it another `visibility` or call `show()`. Calling `showNormal()` returns a maximized, minimized, or full-screen window to its windowed size.

Hiding a window changes nothing inside it: its items keep reading the `visible` and `enabled` they were given. An item's animations ask for no frames while its window is hidden, but a `Timer` runs on, so give one that is only of use on the screen `running: page.Window.visibility !== Window.Hidden`, where `page` is an item of the window.

`minimumWidth`, `maximumWidth`, `minimumHeight`, and `maximumHeight` clamp the window's dimensions: setting a minimum larger than the current size grows the window, and setting a maximum smaller than the current size shrinks it, while limits that already contain the current size leave it unchanged.

Write this as `Main.ljos` and run `ljos check` on its directory:

```ljos
import Ljos.Ui
import Ljos.Core

Window {
    width: 320
    height: 200
    visible: true
    title: t`Notes`
    color: palette.window
    minimumWidth: 200
    minimumHeight: 120

    Text {
        anchors.centerIn: parent
        text: t`Hello from a window`
        color: palette.windowText
    }
}
```

## `ApplicationWindow`

`ApplicationWindow` extends a top-level window with layout slots for a `header` at the top and a `footer` at the bottom, both stretched across the width of the window. Any child items you declare inside an `ApplicationWindow` become children of its `contentItem`, which fills the space between the bars. Hiding the `footer` (or `header`) gives its room back to the content.

Every control inside an `ApplicationWindow` inherits the window's `font` and `palette`, and the window background is filled with `palette.window`.

```ljos
import Ljos.Ui
import Ljos.Core
import Ljos.Controls

ApplicationWindow {
    width: 320
    height: 200
    visible: true
    title: t`Notes`

    header: ToolBar {
        Label {
            anchors.centerIn: parent
            text: t`Header`
        }
    }

    footer: Label {
        text: t`Footer`
    }

    Pane {
        anchors.fill: parent
        Label {
            text: t`Content between the bars`
        }
    }
}
```

## Closing, quitting, and transient windows

Calling `close()` or clicking the window's close button emits `closing(close)` with a `CloseEvent` before hiding the window. If your handler sets `close.accepted = false`, the window stays open; a subsequent close request emits `closing` again. Closing a window that was never shown does not emit `closing`, and a closed window can be shown again later with `show()`.

```ljos
import Ljos.Ui
import Ljos.Core

Window {
    color: palette.window
    width: 320
    height: 200
    visible: true

    onClosing: function (close) {
        close.accepted = false
    }

    Text {
        color: palette.windowText
        anchors.centerIn: parent
        text: t`Closing is refused`
    }
}
```

Keep in mind that closing a window only hides it—it does not exit the application. Call `App.quit()` when you want the application to terminate.

When an application has multiple windows, only the active window (the one whose `active` is `true`) gives `activeFocus` to its focused item. Declaring a `Window` inside another `Window` makes the inner window transient for the outer one (`transientParent`): it is a separate top-level window with a `visible` of its own. While the outer window is hidden the inner one is too: given `visible: true` or a `visibility`, it is shown just after the outer window is, so it is not shown yet in its `Component.onCompleted`. Taking back what you gave it (`visible = false`, or `visibility = Window.Hidden`) ends that wait; `hide()` and `close()` do not. `show()` shows it at once. Hiding the outer window again leaves the inner one shown. While the transient window holds keyboard focus, the parent window remains active. A `Dialog` has no position of its own: centre it by setting `anchors.centerIn: parent` (inside an `ApplicationWindow`, the window's content item) or by giving it `x` and `y`. Open popups stay in the window where they were opened and move with their parent item.

## Limits

- Because `winit` cannot express window modality (`modality`) or `transientParent` natively, Ljós emulates both in the shell; only some `flags` are passed on to the platform (the window type bits such as `WindowType.Dialog`, `WindowType.Popup`, `WindowType.Tool`, `WindowType.ToolTip` and `WindowType.SplashScreen`, `WindowType.StaysOnTopHint`, `WindowType.StaysOnBottomHint` and `WindowType.FramelessWindowHint`), and on Wayland a window cannot position or activate itself.

## See also

- [Controls Overview](./overview.md)
- [Containers and Popups](./containers-and-popups.md)
