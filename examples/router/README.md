# Router

A `Router` whose tree of routes is declared in `Main.qml` and whose logic is
plain TypeScript in `routes.ts` (ARCHITECTURE.md §10.4):

- `/` is a layout: its page has the navigation and an `Outlet`, where the
  route below it shows.
- `/people` makes its search typed (`validateSearch`): `?sort=role` sorts by
  role, anything else by name.
- `/people/:id` makes its parameter a number (`parseParams`) and waits for
  its loader (`load`) before it shows; its page is given the person as
  `loaderData`. An id that is not a number, or one nobody has, keeps the router
  where it was and says why in `error`.
- `/settings` has a guard (`beforeLoad`) that sends the router to
  `/sign-in?next=/settings` until you sign in.
- Anything else shows the catch-all route.

The Back button (`router.back()`, enabled while `canGoBack`) and the
system's Back on a phone, its button or swipe, go back through the history.

```sh
ljos run examples/router/Main.qml
```

## Links from outside

The router takes `ljos-router://…` links and `https://router.ljos.dev/…`.
`--open` opens the application at one, and `--single-instance` makes a later
process hand its links to the first instead of opening a second window
(Linux and the BSDs, over the session bus):

```sh
ljos run examples/router/Main.qml --single-instance dev.ljos.RouterDemo &
ljos run examples/router/Main.qml --single-instance dev.ljos.RouterDemo --open ljos-router://people/2
```

To have the desktop open such links with it, install a desktop entry named
after the same id, `~/.local/share/applications/dev.ljos.RouterDemo.desktop`:

```ini
[Desktop Entry]
Type=Application
Name=Router demo
Exec=ljos run /path/to/examples/router/Main.qml --single-instance dev.ljos.RouterDemo --open %u
MimeType=x-scheme-handler/ljos-router;
```

then `update-desktop-database ~/.local/share/applications`. `xdg-open
ljos-router://people/3` then reaches the running window.

`ljos run --mcp` serves `app_routes`, which says where the router is, and
`app_navigate`, which sends it somewhere as a link would.
