# Ljós behaviour specifications

Everything Ljós promises to a QML author is written here in Gherkin (ARCHITECTURE.md §18). This
tree is the source of truth for behaviour; Rust unit tests cover internals only. New behaviour starts
as a scenario here, then code.

## Directories

One directory per language or toolkit area, not per surface. Surfaces are tags.

| Directory | Covers |
|---|---|
| `language/` | QML language semantics: types, imports, JS expressions, signals |
| `bindings/` | property bindings, `Qt.binding`, `Binding`, loops |
| `components/` | component files, `Loader`, `Component`, inline components |
| `items/` | `Item`, `Rectangle`, geometry, visibility, opacity, clipping |
| `layouts/` | anchors, `Row`/`Column`/`Grid`, `QtQuick.Layouts` |
| `views/` | `ListView`, `GridView`, `Repeater`, models, delegates |
| `models/` | `ListModel`, what can be a model, what a delegate sees of its row, `Repeater`, `Instantiator` |
| `controls/` | one file per Qt Quick Controls type |
| `window/` | `Window` as a window: showing and hiding, `visibility`, size limits, `close()` and `closing`, which window is active, `transientParent`, `screen`, `Application`, `Qt.quit()` |
| `input/`, `focus/` | pointer, touch, keyboard, focus scopes, IME |
| `text/`, `animation/`, `i18n/`, `rendering/` | text, animation and timers, localisation, pixels |
| `states/` | `State` and what it changes (`PropertyChanges`, `AnchorChanges`, `ParentChange`, `StateChangeScript`), `StateGroup`, the `Binding` element; a `Transition` between states is under `animation/` |
| `multimedia/` | `QtMultimedia`: `MediaPlayer` and its states, `AudioOutput`, `VideoOutput` and `Video`, `SoundEffect`, `MediaDevices`, `MediaMetaData`; the small files they play are in `multimedia/media` |
| `webrtc/` | `Ljos.WebRtc`: `PeerConnection` and its data channels, two connections on a network inside the application, on the scenario's clock |
| `network/` | `QtWebSockets`: a `WebSocket` and its status, the messages both ends send, closing from either end, what a socket that cannot open says, what sending on one that is not open says, and how a socket follows the application's lifecycle |
| `shapes/` | `QtQuick.Shapes`: `Shape`, `ShapePath` (strokes, joins, caps, dashes, fill rules), the linear, radial and conical fill gradients, `Shape.FillContains`; `Path` and its elements, `PathSvg` data and its errors |
| `text-input/` | `TextInput` and `TextEdit`: typing, keys, selection, the clipboard, undo, validators, echo modes, composing with an input method |
| `navigation/` | the module `Ljos`'s router: `Router`, `Route`, `Outlet` and `Link`, typed params and search, loaders and guards, history and Back, links from outside, and what the checker holds of them |
| `a11y/` | accessibility tree, names, roles, actions |
| `offscreen/` | resource policy: delegates near the viewport, freezing, memory |
| `hot-reload/`, `network/`, `mobile/` | dev loop, network, phones |
| `runtime/` | faults (a script's exception, a panic in a native type, a script that is interrupted), `ErrorBoundary` and `Loader` as the boundaries that contain them, `Component.incubateObject` |
| `tooling/` | MCP servers (`tooling/mcp/`), CLI |
| `quick3d/` | `QtQuick3D`, `Ljos.Scene3D` in Ljós's API: `View3D` and the scene in it (nodes, models, cameras, lights, materials, the scene environment), how it is drawn among other items, and that a still scene costs nothing |
| `packages/` | zipped packages an application installs while it runs: the manifest, refusing what could harm, versioned folders and the `current` pointer, rollback, permissions shown and granted (`ljos package`), and an application doing the same while it runs (`Ljos.Packages`) |
| `blocks/` | the module `Ljos.Blocks`: a `Slot` and the `Contribution`s it shows, and a `ShellLoader` that falls back when a shell does not work |
| `design/` | the module `Ljos.Design`: its colours, motion, spacing and type, and the transitions and behaviours made of them |
| `examples/` | the applications of `examples/`, loaded as they ship and driven by their controls |
| `bench/` | the applications of `bench/` that the bench drives, loaded as they ship with small data of their own |
| `parity/` | generated outlines (API ledger); never hand edited |

## Writing rules

- The reader is a QML author. Binding, property, delegate, anchor and signal are fine words.
- Never mention egui, kittest, frames, widgets, draw calls or crates. `mise run features:lint` flags them.
- Time is written "1 second passes" or "500 milliseconds pass".
- Observe through properties, the log, the accessibility tree and object counts.
- One behaviour per scenario. Use a `Scenario Outline` instead of copies.
- Reverse and failure paths are scenarios of their own: unbind, a file that does not parse, a binding loop.
- QML goes in a doc string labelled `qml`, at most 25 lines, one concept. A file in Ljós's API
  (docs/DIALECT.md) goes in one labelled `ljos` instead, which a step reads as that file.
- Counts of live objects are bands (`at most 14`), never exact numbers Qt itself does not guarantee.
- A stand-in `cargo` that a task of `mise-tasks/` runs skips its leading `--config` arguments
  (`while [ "$1" = --config ]; do shift 2; done`) before it reads any: in a linked worktree the task
  hands cargo its main checkout's settings that way, ahead of the rest, even of `--version`. CI runs
  in a main checkout, where none come. `features:lint` flags a stand-in that reads `$1` first.
- Every file starts with a `# Sources:` block naming what its rules come from: Qt *documentation*
  URLs, Ljós's own docs and research reports, or published standards. Never Qt or Slint source code
  (CLEAN_ROOM.md).
- A file with `@qt-parity` also names the Qt version it was verified against, on its own header line:
  `# Verified on Qt 6.11.2 (qml6, offscreen).`

```gherkin
# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: Property bindings
```

## Tags

Tags on a `Feature`, `Rule` or `Examples` table apply to everything below them.

| Group | Tags |
|---|---|
| Surface | `@headless` (default when no surface tag), `@desktop`, `@android`, `@ios`, `@wgpu`. The runner skips scenarios that name only surfaces it does not provide. It provides `@desktop` when the desktop sandbox runs (`scripts/cua-sandbox.sh`: a headless sway on its own bus whose seat has a virtual pointer, and a virtual keyboard that types nothing so that the focus comes and goes): `mise run features:ljos` starts one when the selected files have a `@desktop` scenario, runs those on `ljos run` there, and stops it after; without sway or `dbus-run-session` it leaves them out and says why. `mise run features:desktop` runs every `@desktop` scenario, and fails, saying why, when the sandbox cannot start. `@chromium`: a web page shown in a `WebEngineView`; it runs headless, on a build with the web engine (`--features webengine`, a runtime found beside it) and on Qt; any other run leaves it out and says why. |
| Status | none = passes everywhere it applies · `@backlog` (passes nowhere yet) · `@backlog-<surface>` (does not pass on that surface yet) · `@dropped` (decided against; a comment gives the reason) · `@blocked` (a comment names what it waits for) · `@priority-high` / `@priority-low` |
| Oracle | `@qt-parity` · `@qt-diverges` · `@ljos-only` · `@qt-pixels` |
| Ledger | `@api-<Module>.<Type>.<member>` · `@a11y` |
| Build | `@no-qt-table`: what only a build says that reads QML against Ljós's own description of its types alone (`LJOS_QT_TYPES=none`, or a checkout where `mise run types` never ran). A build with a table of Qt's types does not run it. `@qt-table`: what only a build with a table of Qt's types says; a build without one does not run it. |
| Lowering | `@also-lowered`: each scenario runs a second time with its files lowered to Ljós's API, as after `Given Qt QML is lowered to the Ljós API`; the second run is named `… (lowered)` and has the tag `@lowered` (`-t @lowered` runs those alone). `@not-lowered`: a scenario of such a feature that is about the files as they are written, so it runs once; a comment gives the reason. |

**Status, as the runner applies it.** A normal run drops `@backlog`, `@backlog-<own surface>`,
`@dropped` and `@blocked`. `--backlog` runs only the backlog (`@backlog*` that is neither `@dropped`
nor `@blocked`). A `@backlog-android` scenario still runs headless: it only parks the Android surface.

**Oracle tags.**

- `@qt-parity`: the expectation was checked against real Qt and the scenario runs on both
  backends. This is the default for `language/` and `bindings/` (decision D14). Any difference needs `@qt-diverges`.
- `@qt-diverges`: a deliberate difference from Qt, runs on Ljós only. A comment line right above it gives the reason;
  one above a `Rule` gives it for the rule's scenarios, and one at the head of the file for a `Feature` with the tag.
  `features:lint` refuses one without a reason.
- `@ljos-only`: an extension Qt does not have (hot reload, MCP), or something the Qt oracle cannot observe.
- `@qt-pixels`: compared with a PNG reference captured from Qt.
- No oracle tag: "our assumption". `features:lint` reports the share that is verified.

A `@backlog @qt-parity` scenario still runs on Qt in `features:parity`: the oracle verifies the
expectation before Ljós implements it.

## `# Sources:` rule

The first comment block of every file is a `# Sources:` block, one source per line. Comments that
follow it (such as `# Verified on Qt 6.11.2`) belong to the same header.

## Running

| Command | Does |
|---|---|
| `mise run features` | all non-backlog scenarios on the backend named by `LJOS_BDD_BACKEND` (default `ljos`) |
| `mise run features -- --backlog` | only backlog work |
| `mise run features:run [--backend qt] items bindings/loops.feature -t "@qt-parity" -n "regex"` | part of the ledger |
| `mise run features:parity` | every `@qt-parity` scenario on real Qt (`qml6`) |
| `mise run features:lint` | structure, undefined or ambiguous steps, sprawl |
| `mise run features:acceptance <suite> [--path DIR] [--raise]` | an external suite's scenarios on Ljós, held by its `RATCHET` (see below) |
| `mise run features:acceptance-test` | the acceptance mechanism's own tests, on the example suite |
| `mise run gallery` | the qtdoc examples on Ljós against qml6 pictures, held by `corpus/expected.json` (see below) |

`LJOS_BDD_BACKEND` is `ljos` (default), `qt`, or `both`. In `both`, a `@qt-parity` scenario runs on
Qt and Ljós and passes only if both do; scenarios without that tag run on Ljós only. While the Ljós
engine is not built, the `ljos` backend reports every operation as `PENDING: not implemented yet`
and those scenarios fail. Results go to `target/features/junit.xml`.

The ledger is not part of `cargo test --workspace` (its test target sets `test = false`); the
`mise` tasks run it explicitly with `--test features`.

### The scenario deadline

A run never hangs its job. Each scenario has a deadline of `LJOS_BDD_SCENARIO_DEADLINE` seconds:
300 if the variable is unset or empty, none if it is `0`. Any other value that is not a whole number
stops the run before it starts. The clock starts as the scenario's backends start, after its World is
made, and runs through its backgrounds and steps, the dropping of its World and the making of the
next scenario's. The end of the run has 60 s of its own, for closing web pages, shutting the web
engine down and exiting.

The clock stands still while a step links a program as the bundle ships it (LTO): a linker doing its
work for minutes is not a run that hangs. The run's own bound (CI's step, below) bounds that build,
and the report of a stop names it.

A step that blocks never gives its thread back, so the run cannot fail that one scenario and go on.
When a scenario runs past its deadline, `ljos-bdd` prints a report on stderr and ends the process at
once with exit status **124** (the status `timeout(1)` uses). Paths in the report are relative to the
workspace root:

```text
ljos-bdd: a scenario ran past its deadline of 300 s (LJOS_BDD_SCENARIO_DEADLINE) and failed; the run ends here
  scenario: features/pdf/views.feature:12: Scenario: A view opens
  step 2 of 3: features/pdf/views.feature:14: When the page is shown
```

The step count includes background steps. When no step was running at the time, the last line is
`before its first step (its backends starting)`, or `after step N of M: …` followed by
`(no step runs: its World is being dropped, or the next scenario's made)`. An overrun at the end of
the run prints
`ljos-bdd: closing web pages, shutting the web engine down and exiting ran past its deadline of 60 s; the run ends here`.
A CI step can match on the `ljos-bdd: ` prefix and on status 124.

A run can also be stopped from outside while every scenario is in time: CI's features step runs the
ledger under `timeout(1)` (`LEDGER_MINUTES` in `.github/workflows/ci.yml`), so that many slow
scenarios fail the step as themselves before the job's own bound ends the job with nothing said.
On SIGTERM, SIGINT or SIGHUP `ljos-bdd` prints how long the run went, how many scenarios had
started and what ran then, and ends with 128 plus the signal's number:

```text
ljos-bdd: the run was stopped by SIGTERM after 75 min 0 s, 20766 scenarios in; the run ends here
  running for 12 s:
  scenario: features/examples/smartwatch.feature:40: Scenario: The timer counts down
  step 3 of 7: features/examples/smartwatch.feature:44: And 400 milliseconds pass
```

A scene that does too much each frame does not hang, but lets time pass slowly. On Ljós a step that
lets time pass (`When N seconds pass` and the like) gives up 10 s before the deadline and fails its
scenario as itself, saying how far it got, so the run goes on. So does one that waits in real time
for a live source (an open WebSocket, a fetch under way) whose answer does not come:

```text
time passes too slowly to finish before the scenario's deadline: 2350 of the 3000 ms asked passed in 41.2 s of real time, over 141 stops (frames and timers), 292 ms each
```

## Step catalogue

Use these phrasings exactly. A scenario that needs something else first adds a step here and in
the file of its domain in `crates/ljos_bdd/src/steps/`; `features:lint` fails on a phrasing that is not here.
`"…"` is a quoted string, `V` a value: `5`, `0.5`, `true`, `false`, `null`, `"text"` or `[1, 2]`.
Objects are named by `objectName`; `a/b` finds `b` below `a`. Properties may be dotted
(`anchors.margins`).

### Given

| Step | Meaning |
|---|---|
| `Given the QML:` + doc string | write the source as `Scenario.qml` and create it; a doc string labelled `ljos` is written as `Scenario.ljos`, Ljós's API |
| `Given the file "X.qml":` + doc string | make `X.qml` available; nothing is created yet. The name may be a path (`kit/Badge.qml`), and a file named `qmldir` (`kit/qmldir`) describes the module of its directory |
| `Given the files "Part000.qml" to "Part099.qml", each:` + doc string | a hundred files of the same text, for work long enough to be caught half way |
| `Given the file "X" with bytes that are not text` | the file is there and cannot be read: a byte of it is in no UTF-8 text |
| `Given the files of the module Ljos.Design` | make the files `ljos design export` writes available in `Ljos/Design`, so that `import Ljos.Design` finds the module in the scenario's directory on either backend |
| `Given the files of the module Ljos.Design with Spacing.unit edited to 5` | as `Given the files of the module Ljos.Design`, with the `unit` of `Spacing.qml` edited to that number, as an application that owns the files may do; below `edited/`, so a scenario imports them by their directory (`import "edited/Ljos/Design"`) and not the built-in module |
| `Given the files of the example "smartwatch"` | make every file of `examples/smartwatch` available at its own path below the scenario's directory: its QML, scripts and `qmldir` files to load, anything else (models, pictures) beside them; nothing is created yet, so a scenario then loads its `Main.qml` |
| `Given the file "WallClock.ljos" of the example "smartwatch"` | that one file of `examples/smartwatch`, as it ships, at its own name; the scenario gives what uses it |
| `Given the files of the bench application "inbox"` | the same for `bench/inbox`, without its `data/` (what its generator writes there), so a scenario gives the data it is about |
| `Given the files of the directory "../components"` | the same for a directory beside the feature file, its path taken from the feature file's directory and its files staged under the directory's own name (`components/Button.qml`, so a scenario imports `"components"` as an application does), so a suite kept outside this repository (a component library, an application) runs its scenarios on the files it ships next to them |
| `Given the translation file "X.ts":` + doc string | make the translations of a Qt Linguist file (doc string labelled `xml`) available for the language its `language` attribute names; give it before the QML |
| `Given the translation file "X.po":` + doc string | make the `t` messages of a PO catalogue (doc string labelled `po`) available for the language its `Language:` header names, or else its file name; Ljós only |
| `Given the application starts with the controls style "Kit"` | the Controls style the application starts with, as `QT_QUICK_CONTROLS_STYLE` chooses it: a built-in style's name, or a module of the scenario's own that is a custom style (a directory with a `qmldir`, given by `Given the file`); give it before the QML |
| `Given the application starts with "QT_QUICK_CONTROLS_FALLBACK_STYLE" set to "Material"` | a `QT_QUICK_CONTROLS_*` variable the application starts with; give it before the QML |
| `Given the application starts with "QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT" set to "1"` | the application starts with Qt's switch that makes a relative address written to a url property whole against the file that writes it (any value but empty, `0` and `false` turns it on); give it before the QML |
| `Given the application starts with the controls configuration:` + doc string | the text of the `qtquickcontrols2.conf` file that `QT_QUICK_CONTROLS_CONF` names; give it before the QML |
| `Given the application starts with "-style Kit" on its command line` | the style the application's command line chooses, which comes before the variable and the file; give it before the QML |
| `Given the application is started with the arguments "--bake-lightmaps"` | the application's own command line after the program, as `Application.arguments` gives it, split at spaces; give it before the QML (`@ljos-only`) |
| `Given the application may write files under "maps"` / `may read files under` | the directory beside the QML files the application is let write (`--allow-write`) or read (`--allow-read`); give it before the QML (`@ljos-only`) |
| `Given an assistive technology is listening` | the accessibility tree is read from here on, so later steps see it follow each change; given before anything is loaded (after `Given the file "Main.qml":`, before `When "Main.qml" is loaded`), it is read as soon as the file is |
| `Given the application starts with the locale environment "LANG=en_US.UTF-8 LC_TIME=de_DE.UTF-8"` | the locale variables the application starts with (`LANG`, `LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LC_NUMERIC`, `LC_TIME`, `LC_COLLATE`), each `NAME=value`, separated by spaces; the others are unset. Without it a scenario starts in `LANG=en_US.UTF-8`. Give it before the QML |
| `Given the system setting "color scheme" is "dark"` | what the system says before the application starts: `"color scheme"` (`"light"`, `"dark"`), `"contrast"` (`"normal"`, `"high"`), `"reduced motion"`, `"screen reader"`, `"reduced transparency"`, `"differentiate without color"`, `"show borders"` and `"liquid glass"` (`true`, `false`), `"glass look"` (`"clear"`, `"tinted"`), `"glass tint"` (a number from `0`, Clear, to `1`, Tinted: where the Liquid Glass slider stands), `"accent color"` (`"#rrggbb"`, or `"#light/#dark"` for a colour per scheme, or `"none"`), `"font scale"` (a number; `1` is the size the application was written for), `"drag distance"` (whole pixels a pointer goes before a press is a drag, as a platform's touch slop says it), `"sidebar icon size"` (`"small"`, `"medium"`, `"large"`) (`@ljos-only`: the oracle cannot be given a system) |
| `Given the application's environment has "XDG_DATA_DIRS" set to "/opt/x/share"` | a variable of the application's environment as it starts, given before the QML; a path in it is one of the scenario's system (`@ljos-only`) |
| `Given the desktop setting "org.freedesktop.appearance" "contrast" is uint32 1` | what the desktop's settings portal has when the application starts; the values of `When the desktop setting` (`@ljos-only`) |
| `Given the system's network is "online, wifi"` | what the system says of its network when the application starts: how far it reaches (`unknown`, `disconnected`, `local`, `site`, `online`), then, comma-separated, what carries it (`ethernet`, `wifi`, `cellular`, `bluetooth`), `behind a captive portal` and `metered`. Unsaid, the network is unknown (`@ljos-only`: the oracle's network is the machine's) |
| `Given a web view waits 0 seconds for a new profile's storage` | how long a `WebEngineView` of a new profile kept on disk waits for its profile's storage before its page fails (10 s unless a scenario says otherwise; with 0 its first page fails at once unless the profile is ready, and its next page is shown once it is) (`@ljos-only`) |
| `Given a new profile's storage is held unready` | a profile kept on disk that the scenario makes stays not ready, even once the web engine has readied its storage, until `When the storage of profile "X" is ready` lets it go: what a view of it does while it waits is then seen at no particular moment of the web engine's. A held profile is no work of the web engine's, so time passing does not wait for it, and a view's wait for it does not run out while it is held; a wait of no time still fails the view's page at once (`@ljos-only`) |
| `Given a W by H image file "X.png" filled with "#rrggbb"` | make a one-colour image (`.png` or `.jpg`) available beside the QML files |
| `Given a W by H image file "X.png" of quadrants "#rrggbb, #rrggbb, #rrggbb, #rrggbb"` | make a PNG split into four quadrants, top left, top right, bottom left, bottom right, each of one colour (`#aarrggbb` for one with alpha) |
| `Given a W by H image file "X.png" of tiles "#rrggbb, #rrggbb / #rrggbb, #rrggbb"` | make a PNG of rows of equal tiles, each of one colour: rows parted by `/`, the top one first, each left to right, every row as long as the first; the tiles divide the size into whole pixels |
| `Given a W by H Radiance image file "X.hdr" filled with R, G, B` | make a Radiance HDR picture of one linear radiance, each number at least 0 and as large as wanted (a light probe) |
| `Given a W by H Radiance image file "X.hdr" with an upper half of R, G, B and a lower half of R, G, B` | the same, one radiance above the middle row and another from it down |
| `Given a file "X.png" that is not an image` | make a file with that name and no image inside available |
| `Given a glTF file "X.gltf" of a chain of N nodes` / `… of N nodes that loops` | make a glTF file of N nodes and nothing else, each holding the one before it, so the last is the root of a chain N deep; one that loops has its top two nodes holding each other, so no node has a root |
| `Given the web server serves a W by H image file "X.png" filled with "#rrggbb"` | the scenario's own web server (loopback) answers `$SERVER/X.png` with such an image; the QML writes `$SERVER` for its `http://127.0.0.1:<port>`, a port no scenario before it in the run had (a page's origin keeps its answers while the process runs), and a name nobody served is 404 Not Found; Qt does not reach the server in a scenario that sends it input, as such a run has a network of its own |
| `Given a W by H animated image file "X.gif" of frames "#rrggbb, #rrggbb" each shown for N milliseconds` | make an animated GIF, one colour a frame, repeating for ever (one colour: a still GIF) |
| `Given the web server serves a W by H animated image file "X.gif" of frames "#rrggbb, #rrggbb" each shown for N milliseconds` | the same on the scenario's web server |
| `Given the web server serves a file "X.png" that is not an image` | the same, with a file that is no image |
| `Given the web server serves the text file "X.json":` + doc string | the scenario's web server answers `$SERVER/X.json` with the text, trimmed, said to be `application/json` (`.txt` `text/plain`, `.xml` `text/xml`, `.html` `text/html`); `$SERVER/echo` answers any method with the method, the content type and `x-` headers it was sent, one per line by name, a blank line and the body; `$SERVER/headers` answers with every header it was sent, the same way; `$SERVER/status/<code>/<reason>` answers that status with that reason phrase (`%20` a space) and no body; `$SERVER/loop` redirects to itself, a redirect that never ends; `$SERVER/refused` redirects to a loopback port nothing listens on, so the connection is refused, as by a server that has gone; `$SERVER/held` is never answered while the scenario runs, so what asked for it (a page, an image in one) is still loading; `$SERVER/held-once/X.html` is held like that the first time it is asked for and is `X.html` from then on, so a page asked for again comes; `$SERVER/when-held/X.html` is `X.html` once that first request is held, so what waits for it knows the page was asked for (each browser, and each run on Qt, counts by itself) |
| (`$WS_SERVER`) | the scenario's web server as a WebSocket server: the QML writes `$WS_SERVER` for its `ws://127.0.0.1:<port>`. A socket opened at `$WS_SERVER/echo` is sent back each message it sends, text as text and bytes as bytes; sent the text `bye`, the server closes the connection instead; it agrees to the first subprotocol the socket asks for, and answers a ping with a pong of the same payload. `$WS_SERVER/plain` is the same but agrees to no subprotocol, whatever the socket asks for. Any other path refuses the opening handshake with 404 Not Found |
| `Given "text" was copied in another application` | the clipboard holds the text when the scenario starts |
| `Given the HTML "html" was copied in another application` | the clipboard holds formatted text, as a rich text editor elsewhere copies it: the HTML (single quotes for attributes), and its characters as plain text; give it after the QML |
| `Given the font file "X.ttf"` | make a font file of `features/text/fonts` available beside the QML files under its own name |
| `Given the web server streams N zero bytes after hex "ffd8" at "X"` | stream a hex prefix then N zero bytes without allocating the whole response |
| `Given the web server streams N bytes at "X"` | stream N zero bytes in HTTP chunks without allocating the whole response |
| `Given the media file "X"` | make a sound or a film of `features/multimedia/media` available beside the QML files under its own name |
| `Given the sprite sheet "X"` | make an image of `features/animation/sprites` available beside the QML files under its own name: `strip.png` is four 16 by 16 frames in a row, red, green, blue and white; `sheet.png` the same four in two rows of two |
| `Given the model file "X"` | make a glTF file of `features/quick3d/models` available beside the QML files under its own name; `gen.py` there writes them and says what each holds |
| `Given the Lottie file "X.json"` | make a Lottie file of `features/lottie/avatars` available beside the QML files under its own name; the `README.md` there says where each comes from |
| `Given a file "X.ttf" that is not a font` | make a file with that name and no font inside available |
| `Given the text file "X":` + doc string | make a text file available beside the QML files, each line trimmed of the scenario's indentation |
| `Given the user has the text file "path":` + doc string | a text file under the user's home directory (`.config/tool.conf`), which is `/home/user` in a scenario (`@ljos-only`: the oracle's home is the real one) |
| `Given the system has the folder "/opt/x/share" with the files of "fixtures/name"` | a folder of the system's, outside the user's home, holding a copy of the folder under `features/` (an icon theme's files, say) (`@ljos-only`: the oracle's system is the real one) |
| `Given the system clock reads "2026-10-11T17:57:09Z"` | the time a script's `new Date()` and `Date.now()` see when the application starts (an RFC 3339 time); it then moves with application time, so `1 second passes` moves it by a second (`@ljos-only`: the oracle's clock is the machine's) |
| `Given the time zone is UTC+05:30` | the local clock is that far east (`+`) or west (`-`) of UTC: what an instant's local fields (`Instant.local`) and the clock's hour and day steps read, with or without the JavaScript engine (`Engine::set_utc_offset`); unpinned, it is the system's zone (`@ljos-only`: `Ljos.Core` is Ljós's) |
| `Given the program is built without the JavaScript engine` | the program loads as one built without the `js` feature does: a file with a binding, handler or function that neither tier 0, tier 1 nor code compiled ahead of time runs is refused where it loads, and the JavaScript engine never starts (`Engine::set_without_js`); before anything is loaded (`@ljos-only`) |
| `Given the tier 1 cross-check is on` (or `off`) | every binding tier 1 runs is run in tier 2 as well and the results, and what each read, compared, a difference being a warning "tier 1 and tier 2 differ"; it is on in a debug build unless `LJOS_TIER1_CHECK` says otherwise, and the step makes it so whatever the build (`@ljos-only`: Qt has no tiers) |
| `Given the files are compiled ahead of time` | the scenario's files run the code their bindings and handlers compiled to, as a shipped application's do: the code is in `crates/ljos_bdd/src/backend/ljos/aot/`, matched to a file by its content, and a run with `LJOS_AOT_FIXTURES=write` writes it, into the checkout the run is started in, also when `LJOS_BDD_FEATURES_BIN` names a runner another checkout built (the code is what the runner's compiler makes, so build it from the sources it is for, and build it again from the checkout written into before running without the variable: a runner has only the code it was built with); before the files are given (`@ljos-only`) |
| `Given Qt QML is lowered to the Ljós API` | the scenario's files that import `QtQuick` or `QtQml` are lowered to `import Ljos.Ui` and `Ljos.Core` with their names (and `import Ljos.Layout` where they arrange children) before they compile, as `ljos run --compat=lower` does (docs/DIALECT.md); a file the pass cannot lower whole runs as written; before the files are given. A file saved while the scenario runs is lowered as the first ones were (`@ljos-only`) |
| `Given the compiled code cross-check is on` (or `off`) | each run of compiled code is compared with the dynamic tiers', a difference being a warning "compiled code and the dynamic tiers differ"; on in a debug build unless `LJOS_AOT_CHECK` says otherwise. A checked run gives the dynamic tiers' answer, so a scenario about compiled code that stops turns it `off`, which runs the code as a release build does (`@ljos-only`) |
| `Given the application uses the fonts installed on the system` | text is set in the machine's fonts, as a desktop application's is, and not only in the font Ljós carries; give it before the QML. Which faces those are is the machine's own, so a scenario compares one family with another rather than with numbers |
| `Given the application uses the key bindings of "macOS"` | the standard keys (`StandardKey`, and the keys an entry takes) are that platform's, whatever the machine: `"Linux"` (a desktop that is neither of the next two), `"GNOME"`, `"KDE Plasma"`, `"Windows"` or `"macOS"`. Without it they are the build's own platform's, and on Linux no desktop's own. The oracle has only `"Windows"`: qml6's `offscreen` and `vnc` platforms take that column on any machine, so a scenario about another platform's keys is `@ljos-only` |
| `Given the system cannot take its dialogs away` | a dialog the system shows stays up when the application closes it, until the user ends it (`@ljos-only`) |
| `Given the system asks the user before it grants a permission` | a permission starts undetermined and `request()` asks the user, as a phone does; give it before the QML (`@ljos-only`: desktop Linux grants everything) |
| `Given the application's badge is N as it starts` | the application sets its badge to N (`Platform::set_badge_number`) as it starts, before anything asks for a permission; give it before the QML (`@ljos-only`: QML has no badge) |
| `Then the system shows N on the application's icon` / `Then the system shows nothing on the application's icon` | the count the system shows on the application's icon, 0 being nothing. In-process, a system that asks shows nothing until notifications are granted; on a phone it is the number of the application's notification in the badge channel, from `dumpsys notification`, waited for 5 s |
| `Given the system shows menu bars of its own` | the system has one menu bar for the application, as macOS has, and a `MenuBar` is shown there rather than in its window; give it before the QML (`@ljos-only`: Qt's offscreen and vnc platforms have none) |
| `Given the system has an accelerometer` | the device has that sensor, which reads what the scenario says; give it before the QML. Also `a gyroscope`, `a magnetometer`, `a compass`, `a pressure sensor`, `an ambient light sensor`, `an orientation sensor`. Without it the device has no sensors, as a desktop (`@ljos-only`) |
| `Given the system's position is latitude 64.1466, longitude -21.9426` | the system's position service is there and the device is at that place, with `, altitude 10` (metres) when it knows its height; give it before the QML. A started `PositionSource` is given it as a fix. Without it the system has no position service, as a desktop (`@ljos-only`) |
| `Given the system has a camera named "name"` | the system has a camera with that description, the default when it is the first; it captures only the pictures the scenario gives it. Give it before the QML. Without it the system has no camera (`@ljos-only`) |
| `Given the system has a microphone named "name" that hears a 440 Hz tone at level 0.5` | the system has a microphone with that description, the default when it is the first, hearing a steady tone of that pitch peaking at that level; a capture gives what it heard, mono at 48 kHz, every 10 milliseconds of the scenario's clock. Give it before the QML. Without it the system has no microphone (`@ljos-only`) |
| `Given the application works out a binding only when it is read` | bindings are worked out when they are read, as `ljos run` runs them, not when they are installed and after every change, as the Ljós backend otherwise does to report binding loops when Qt does; give it before the QML (`@ljos-only`) |
| `Given each Window has a platform window of its own` | the application is hosted as a desktop one is: each `Window` it makes is a window of its own, not an item of what declares it; give it before any `Window` is made (`@ljos-only`) |
| `When the system says the application is "hidden"` | the host says how much of the application its user has: `active`, `inactive` (shown, behind another window), `hidden` or `suspended`; hidden or suspended, the application is stopped, and what follows its lifecycle (a `WebSocket`) stops with it (`@ljos-only`) |
| `Given a tree model "files" that reads a folder's rows 100 ms after a view asks for them:` + table | the application gives the QML a tree model in Rust under that name; the table's `folder` and `name` columns list each folder's rows (an empty folder is the top). A folder has its expand arrow before it is read, and its rows come that long after a view asks; give it before the QML (`@ljos-only`: the Qt backend cannot be given a C++ model) |
| `Given a list model "pages" of 50 rows that reads 20 at a time, 100 ms after a view asks for more` | the application gives the QML a list model in Rust under that name, with no rows read at the start; its rows are `row 0`, `row 1` and so on in the `display` role. Each time a view asks for more it reads the next page that long later, and asking again while a page is on the way reads nothing; give it before the QML (`@ljos-only`) |

The Ljós backend registers the module `Fixtures`, native types as an application registers
them, for `@ljos-only` scenarios about what the engine does with such types: `Document` is a
singleton for each window and `Session` one for the engine, each with a `title`; the log has the
info `Document made` and `Document dropped` when a window's `Document` is made and when it goes.
`Browser` has setters that write its other properties. Any write of `rootPath` or `zoom` clears
`error`, and one of `rootPath` adds one to `visits`, which keeps itself at 3 or below; `depth`'s
setter tries to write `depth` and logs the error it gets.

### When

| Step | Meaning |
|---|---|
| `When "X.qml" is loaded` | create an instance of `X.qml`; objects become findable by `objectName` |
| `When the file "X.qml" is opened in a window of its own` | the application makes a root of the given file with no parent, as it makes each window it opens beside the first, of every file given so far (a file that does not compile is the reload error where the files are watched); its objects are findable as a load's are. A save patched in place applies to the root it has; a full reload (a member added, such as a new `signal`) makes it again in its window (`Engine::remake_on_reload`) (`@ljos-only`: on Qt each window would need its own engine) |
| `When the UI language is set to "…"` | what assigning `Qt.uiLanguage` does (`"is_IS"`, `"de"`, `""`) |
| `When the storage of profile "X" is ready` | waits until the web engine has readied the storage of the profile whose `storageName` is X, and lets it go if it is held unready; views waiting for it are shown now. It fails, saying so, when the storage is not ready after 10 s. On Qt a profile's storage is ready once it is made, so there is nothing to wait for |
| `When the system setting "font scale" changes to 1.5` | the user changes a setting of the system while the application runs; the settings and values of `Given the system setting` (`@ljos-only`) |
| `When the application sets the system setting "reduced motion" to true` | the application (or a test) sets a setting itself, with the settings and values of `Given the system setting`; it stays over what the system or the desktop says until it is set to the system's value again (`@ljos-only`) |
| `When the desktop setting "org.gnome.desktop.interface" "enable-animations" changes to false` | the desktop's settings portal says a key changed (`SettingChanged`); a value is `true`/`false`, `uint32 1`, a double (`1.25`), an int32 (`48`), a `"string"` or a colour of three doubles from 0 to 1 (`(0.6, 0.2, 0.8)`, as `accent-color` is). A key the shell does not read changes nothing (`@ljos-only`) |
| `When the application has joined the accessibility bus` | waits until the application has a connection on the desktop's accessibility bus (AT-SPI), 60 s at most; it joins some time after its window is up. A failure says which connections the bus has, and whether the desktop says that anything reads accessibility trees |
| `When the design audit runs at font scale 2 and window size 640x480` | runs the design audit (`ljos audit`, `app_audit`) with the text that much larger and the window that size, puts both back, and keeps the report for the `Then the design audit` steps (`@ljos-only`) |
| `When the design audit runs in a dark colour scheme` | runs the design audit in that colour scheme (`light`, `dark`), puts it back, and keeps the report for the `Then the design audit` steps; what the switch started has run to its end (`@ljos-only`) |
| `When the design audit runs over the matrix "full"` | runs the design audit over that matrix, as `ljos audit --matrix` takes it (`"full"`, `"scheme=dark font-scale=1.5"`), puts everything back, and keeps the report for the `Then the design audit` steps; each point is audited once what reaching it started has run to its end (`@ljos-only`) |
| `When the wait for a new profile's storage changes to 10 seconds` | the wait of `Given a web view waits N seconds for a new profile's storage` changes while the application runs, for the pages asked from then on (`@ljos-only`) |
| `When the system's network changes to "disconnected"` | the system says its network changed while the application runs; the words of `Given the system's network is` (`@ljos-only`) |
| `When the system's position moves to latitude 51.5074, longitude -0.1278` | the device moves while the application runs; the words of `Given the system's position is` (`@ljos-only`) |
| `When the user chooses "File > New" in the system's menu bar` | the user chooses the item at that path (menu titles, then the item's text, without `&`) in the system's menu bar; a disabled item is not chosen (`@ljos-only`) |
| `When the user chooses "Quit" in the system's application menu` | the user chooses that item of the application menu: "Quit" is always there, "About" and "Preferences" when an item of the application's takes the place (`@ljos-only`) |
| `When the property "p" of "o" is set to V` | assign from JavaScript (breaks a binding) |
| `When the property "p" of "o" is bound to "expr"` | assign `Qt.binding(() => expr)`; `expr` names `o`'s properties unqualified |
| `When the method "m" of "o" is called` | call with no arguments; calling a signal emits it |
| `When the method "m" of "o" is called with V, V` | call with arguments |
| `When N milliseconds pass` / `When N second(s) pass` | application time passes (`1 second passes`, `0.5 seconds pass`) |
| `When the user clicks the "role" "name"` | click the control with that accessible role and name |
| `When an assistive technology focuses the "role" named "name"` | what a screen reader's "move the focus here" does; an item may refuse |
| `When an assistive technology asks the "role" named "name" to increase` | any other request of a screen reader: `press`, `increase`, `decrease`, `take the value N`, `expand`, `collapse`, `show itself`, `scroll down` (or `up`, `left`, `right`) and `scroll down a page`; an item may refuse (`@ljos-only`) |
| `When an assistive technology selects characters N to M of the "role" named "name"` | a screen reader selects in the node's text, from the first character to the second, which may be before it (`@ljos-only`) |
| `When an assistive technology replaces the selection of the "role" named "name" with "text"` | a screen reader types over the selection (`@ljos-only`) |
| `When an assistive technology sets the text of the "role" named "name" to "text"` | a screen reader types over the whole text (`@ljos-only`) |
| `When the user presses "chord"` | press and release a key chord: `"Ctrl+S"`, `"Shift+Tab"`, `"Return"`, `"A"` (key names as in a `Shortcut` sequence) |
| `When the user presses "chord", which types "text"` | press and release a chord that types a character the layout composes: `"Ctrl+Alt+Q", which types "@"`, AltGr as Windows reports it (`@ljos-only`) |
| `When the user holds down "chord" until it repeats N times` | one press, `N` auto-repeated presses, one release |
| `When the user keeps "chord" down` / `the user lets go of "chord"` | the press without its release, and the release, so time can pass between (`@ljos-only`) |
| `When the window loses focus` / `When the window gains focus` | another window takes the keyboard, or gives it back; on `@desktop`, another client's window takes the compositor's focus, and the window gets it back |
| `When the window is put out of sight` / `When the window is brought back into sight` | the compositor moves the window to a workspace it does not show, and so stops letting it draw; then shows that workspace (`@desktop` only) |
| `Given the seat has no keyboard` | the seat has a pointer and no keyboard, from before the application starts (`@desktop`) |
| `When the window is W by H pixels` | the window takes that size, for an application laid out for one larger or smaller than the scenario's 400 by 400, where nothing outside the window takes input; what the window shows takes it too, so `Window.width` and `Window.height` of a plain root and the root's `parent.width` say it, and a root with a size of its own keeps that (`@ljos-only`) |
| `When the user touches X, Y` | touch at a position |
| `When the user presses the pointer at X, Y` / `releases the pointer at X, Y` | the two halves of a click, for what happens while the button is held |
| `When the user moves the pointer to X, Y` | move the pointer, with the button held if it was pressed and not released (a drag), without it otherwise (hover) |
| `When the user types "text"` | one key press per character, with Shift held for a capital letter; on Qt only Latin-1 characters |
| `When the application sends "chord" to "path"` | the application hands the item at `path` a press of the key chord (`ljos::input::send_input`), as an on-screen keyboard's key row does: the item hears it as if it had the focus, and the focus does not move (`@ljos-only`) |
| `When the user double-clicks at X, Y` | two clicks at one place in quick succession |
| `When the user clicks the right button at X, Y` | a click of the right (or `middle`) button, for a context menu |
| `When the user drags from X, Y to X, Y` | press, move with the button held, release |
| `When the user drags from X, Y to X, Y holding "Ctrl"` | the same with the keys held (`@ljos-only`) |
| `When the user's fingers go through these positions:` + doc string | touch input, one line every 16 ms: each line is `none` or the fingers down then as `id at x, y` joined by `;`; a finger new in a line comes down, one missing from it is lifted, one that stayed is moved or held still, and every finger is lifted after the last line |
| `When the user pinches at X, Y from D1 to D2 pixels apart` | two fingers on a line across, the second down a frame after the first, at most 4 pixels a finger a frame, then lifted |
| `When the user turns two fingers D pixels apart at X, Y by A degrees` | two fingers about X, Y turned clockwise on the screen, at most 5 degrees a frame, then lifted |
| `When the user turns the wheel N notch(es) down at X, Y` | a mouse wheel turns with the pointer at a position; `down` (or `up`, `left`, `right`) is where the view goes over the content, so `down` is towards the content's end (`@ljos-only`: the oracle's input channel has no wheel) |
| `When the user turns the wheel N notch(es) down at X, Y holding "Ctrl"` | the same with the keys held, the move to X, Y too (`@ljos-only`) |
| `When the user scrolls N pixels down at X, Y` | a touchpad, or another device that scrolls by the pixel, scrolls that far, in the same four directions (`@ljos-only`) |
| `When the input method composes "text"` | an input method shows the text at the cursor as what is being composed; `""` ends the composition with nothing typed (`@ljos-only`: the oracle has no input method) |
| `When the input method commits "text"` | an input method ends the composition and types the text (`@ljos-only`) |
| `When the input method holds "text" with the cursor at N` | an input method that tells the whole of what it holds (Android's GameTextInput) holds the text, the cursor at N UTF-16 units; the editor takes what changed (`@ljos-only`) |
| `When the input method holds "text" selecting from A to B` | the same, with A to B selected |
| `When the input method holds "text" composing A to B with the cursor at N` | the same, with A to B (UTF-16 units) still being composed |
| `When the file "X.qml" is changed to:` + doc string | a file of the running application (a `.qml`, `.js`, `.mjs` or `.ts`) is saved with that text, or made if there was none; it is applied once the files have been quiet for 120 milliseconds; on `@desktop` the application runs under `ljos run --watch`, and the step waits until it has reloaded and presented its picture (`@ljos-only`: hot reload is a Ljós extension) |
| `When the file "X.qml" is removed` | the file is deleted while the application runs (`@ljos-only`) |
| `When a native handler of "o" panics with "message"` | a method of a native type panics while it runs for that object, as a bug in the type would (`@ljos-only`: faults and their boundaries are Ljós's own) |
| `When the worker of "o" panics with "message"` | the thread of a WorkerScript's worker panics once it takes this from its inbox, as a bug in native code the script calls would (`@ljos-only`) |
| `Given the worker time limit is N milliseconds` | a WorkerScript's message that runs longer is interrupted as the worker's `JsInterrupted` fault; give it before the QML (`@ljos-only`: Qt's workers have no time limit) |
| `When a reload happens` | the quiet time ends now: what was saved is applied, or refused with a reload error (`@ljos-only`) |
| `When the tests are run` | run every `tst_*.qml` file given with `Given the file` with the test runner (`ljos test`; `qmltestrunner` on Qt); nothing is loaded as an application |
| `When the tests are run with the import path "dir"` | the same, with a directory of test-only modules given to the runner (`-import`) |
| `When the tests are run keeping their pictures` | as `ljos test --update-pictures`: every picture a `*.test.ts` compares is kept as its reference (`@ljos-only`) |
| `When the tests matching "Case::test_x" are run` | only the named test function (`Case::function`), or one of its data rows (`Case::function:tag`) |
| `When the files are checked` | read every file given with `Given the file` as one project with `ljos check`; nothing is loaded or run (`@ljos-only`: Qt has no program of the kind) |
| `When the files are migrated and checked` | `ljos migrate --write` over the files given with `Given the file`, then `ljos check` of what it wrote; the report is what each said, in order (`@ljos-only`) |
| `When the files are checked as a tree of projects` | the same with `--tree`: each directory two below the files is a project of its own, as in a tree of examples (`@ljos-only`) |
| `Then the migrated file "X" is:` + doc string | the whole text of a file as `When the files are migrated and checked` left it, by its path among the files given, its indentation too: give the files it starts from `without its indentation` (`@ljos-only`) |
| `When the files are checked with statistics` | the same with `--stats`: the tiers of the expressions, how many would be compiled ahead of time, and where each of the rest is and why it runs dynamically (`@ljos-only`) |
| `When the files are checked with TypeScript` | the same with `--tsc`: each file in Ljós's API is given to TypeScript as well, against the declarations `ljos types --dts` writes, and TypeScript's errors follow the checker's at their lines of the QML file (`@ljos-only`) |
| `When the declarations of Ljós's API are written` | what `ljos types --dts` writes, one line of the report each; no file is needed (`@ljos-only`) |
| `When the user chooses "path" in the system dialog` | the user picks a file or folder in the dialog the system shows (`@ljos-only`: the oracle cannot answer a dialog the system shows) |
| `When the user chooses the files "path, path" in the system dialog` | the user picks several files, named with `", "` between them (`@ljos-only`) |
| `When the user answers "button" in the system dialog` | the user presses the button with that text in the message the system shows (`@ljos-only`) |
| `When the user dismisses the system dialog` | the user closes the dialog the system shows without choosing (`@ljos-only`) |
| `Then the system is told that its answer "path" was not heard` | the system got back what the user chose in its dialog, as no dialog was open to hear it, and can remove what it made for the answer (`@ljos-only`) |
| `When "text" is copied in another application` | another application puts the text on the clipboard while this one runs; it is not told, and finds out when it asks |
| `When a picture 3 by 2 pixels is copied in another application` | another application puts only a picture of that size on the clipboard while this one runs, replacing what it held, text included; it is not told (`@ljos-only`: QML has no call that copies a picture) |
| `When the application copies a picture 3 by 2 pixels` | the application puts a picture of that size on its platform's clipboard, as a "Copy image" command does (`@ljos-only`: QML has no call that copies a picture) |
| `When the user grants the "name" permission` / `denies` | the user answers the system's question for a permission: `"camera"`, `"microphone"`, `"location"`, `"calendar"`, `"contacts"`, `"bluetooth"` (`@ljos-only`) |
| `When the camera "name" captures a 64 by 48 picture` | the camera captures one picture of that size, of one grey, while it is active; it goes to the camera's taps and its viewfinder, and is dropped while the camera is not active (`@ljos-only`) |
| `When the camera "name" is disconnected` | the camera goes away, as a webcam unplugged does: an active `Camera` stops with `Camera.CameraError`, and a `MediaDevices` made after it does not list it (`@ljos-only`) |
| `When the microphone "name" is disconnected` | the microphone goes away, as a headset unplugged does: an input capturing from it stops and says so in the log, and a `MediaDevices` made after it does not list it (`@ljos-only`) |
| `When the program taps the microphone of "input"` / `When the program stops tapping the microphone` / `When the program's tap forgets what it heard` | the program's Rust taps an `AudioInput` (`ljos::media::tap_microphone`), keeping what it hears, drops the tap, or forgets what it heard so far (`@ljos-only`: a tap is the program's Rust, not the oracle's) |
| `Then the program's tap has heard 100 milliseconds of sound` / `Then the program's tap has heard a 440 Hz tone` / `Then the loudest sound the program's tap has heard is 0.5` | how long, at what pitch (counted by its cycles) and how loud what the tap heard was, since it was made or last forgot (`@ljos-only`) |
| `Then the microphone "name" is capturing` / `is not capturing` | the microphone is capturing once, or not at all (`@ljos-only`) |
| `Then the program cannot tap the microphone of "input" without the microphone permission` | tapping the input fails, as the system has not granted the microphone permission (`@ljos-only`) |
| `When the accelerometer reads 1, 2, 9.8` | the device's sensor measures those values, in the order its reading names them (`x, y, z`; a compass's `azimuth, calibrationLevel`), timestamped with the scenario's clock; every started sensor of that kind is given it at the next frame (`@ljos-only`) |

### Then

| Step | Meaning |
|---|---|
| `Then the application's windows are "a, b"` | the `objectName`s of the platform windows the application shows, in the order they were opened; a root that stands for a window (a `ShellLoader` whose shell is a `Window`) is named by that window (`@ljos-only`) |
| `Then the property "p" of "o" is V` | equals; numbers compare numerically, colours are lower-case hex. A failure shows the scene's last 40 log lines, so a flake seen once says what led to it |
| `Then the property "p" of "o" is not V` | differs |
| `Then the property "p" of "o" is at least N` / `is at most N` | numeric bound |
| `Then the property "p" of "o" becomes V within N milliseconds` | equals, looked at every 20 ms of application time until it does or N milliseconds have passed: for what another thread (a worker) answers. On Qt, where each look runs the scenario again from the start, the pause doubles after each look, so a late answer costs a few runs and not one every 20 ms |
| `Then the property "p" of "o" is within T of N` | numeric, give or take `T` (values an easing curve computes) |
| `Then the scenario has taken less than N seconds of real time` | the machine's time since the scenario began (its backends' start and every step so far), not the application's, which stands still while a step works: for work whose cost must stay in proportion to its size, with `N` far above what it takes, so a slow machine passes and only work that grows out of hand fails |
| `Then setting the property "p" of "o" to V is rejected` | the application refuses the assignment |
| `Then loading "X.qml" is rejected` / `And the message mentions "text"` | the file does not load (syntax error, unknown type); what each backend said mentions the text |
| `Then the object "o" exists` / `does not exist` | lookup by `objectName` |
| `Then the log has a warning matching "regex"` | some warning matches |
| `Then the log has N warnings matching "regex"` | exactly that many warnings match |
| `Then the log has an info matching "regex"` | some info message matches |
| `Then the log has N infos matching "regex"` / `Then the log has no info matching "regex"` | exactly that many info messages match, or none do |
| `Then the log has no warning matching "regex"` / `Then the log has no warnings` | none do |
| `Then the pixel at X, Y of the window is "#rrggbb"` / `is within T of "#rrggbb"` / `is not "#rrggbb"` | one pixel of the window's picture, laid over black; `T` is how far each of red, green and blue may be off (a blend is rounded differently by each painter); `is not` says only that something other than that colour is there, for a lit picture whose exact colours the scenario does not pin |
| `Then the top left of the window looks like the picture "dir/X.png": at most P % of its pixels differ by more than ΔE D` | the window's top left, as large as the picture (the root's place, whatever its size), against a picture of `features/` that another renderer drew (a GIF's frame): both are laid over black and blurred by their 3 by 3 neighbourhood, which takes out a GIF's dithering and a half-pixel move of an edge, and at most `P` per cent of the pixels may be more than CIE76 ΔE `D` apart (2.3 is just noticeable, black to white is 100) |
| `Then a device draws the window as the desktop does` / `…, at most P % of pixels apart` | the scenario's file compiled again and run on a device's engine, with no JavaScript (a handler that needs it fails the step and says so), drawn by the tile renderer in bands of 32 lines on the same time and pointer, against the window's picture: both are laid over black and blurred by their 3 by 3 neighbourhood, as the step above does, and then at most `P` per cent (1 when not given) of the pixels may be more than CIE76 ΔE 10 apart (`@ljos-only`) |
| `Then the accessibility tree has a "role" named "name"` | role names are lower case: `button`, `checkbox`, `label` … |
| `Then the accessibility tree has no "role" named "name"` | |
| `Then the design audit finds nothing` | the design audit has no finding of any severity: the report of the last `When the design audit runs at …`, else an audit of the window as it is (`@ljos-only`) |
| `Then the design audit reports "code" on the "role" named "name"` | the report has a finding of that `ljos_design` rule about that accessibility node (`"layout-offscreen"` on the `"button"` named `"Save"`); same report as above (`@ljos-only`) |
| `Then the design audit reports "code" at line 8` | the report has a finding of that rule about the item the QML declares at that line, for what has no accessibility node to name it by; same report as above (`@ljos-only`) |
| `Then the design audit reports "code" at line 4 of "Field.qml", used at line 9 of "Main.qml"` | the report has a finding of that rule about the item that line of the component's file declares, in the instance of the component that line of the other file makes (or that holds the component that makes it); a file is named by the end of its path, `"pages/Field.qml"` where two have one name; same report as above (`@ljos-only`) |
| `Then the design audit does not report "code" used at line 8 of "Main.qml"` | the report has no finding of that rule in what that line of the file makes; same report as above (`@ljos-only`) |
| `Then the design audit does not report "code"` | the report has no finding of that rule, of any severity; same report as above (`@ljos-only`) |
| `Then the object "o" is exposed as a "role" named "name"` | the node whose `objectName` is `o` |
| `Then the "role" named "name" is described as "text"` | its accessible description; `""` when it has none |
| `Then the "role" named "name" has the value "text"` | what the node holds besides its name: the text of an editor; `""` when it has none |
| `Then the "role" named "name" has "text" selected` | the part of its value that is selected; `""` when none is |
| `Then the clipboard holds "text"` | the text a paste would insert |
| `Then the clipboard holds a picture 3 by 2 pixels` | the size of the picture a paste in the application would read back (`@ljos-only`) |
| `Then the window system is asked for a blurred backdrop behind "w"` | what the host asks the window system to draw behind a `Window` (`backdrop`); also `no backdrop` (`@ljos-only`) |
| `Then the window system is asked for the title bar buttons "minimize, close" on "w"` | the buttons the host asks the window system to give a `Window`'s title bar, in the order minimize, maximize, close, from its `flags`; `"none"` for none (`@ljos-only`) |
| `Then the text file "X" has the line "text"` | a file the application wrote beside the QML files (or `Given` there) has that whole line, once what it writes in the background is on disk (`@ljos-only`: the oracle's files cannot be read back) |
| `Then the text file "X" does not exist` | the application has not written that file (`@ljos-only`) |
| `Then the file "X" has been written` / `does not exist` | a file the application wrote beside the QML files, of any kind, is there and not empty, or is not there (`@ljos-only`) |
| `Then the system shows a "kind" dialog titled "title"` | the system's own dialog is up: `"open file"`, `"open files"`, `"save file"`, `"folder"`, `"message"`, `"color"`, `"font"` (`@ljos-only`) |
| `Then the system shows no dialog` | no dialog of the system's is up (`@ljos-only`) |
| `Then the system was asked to open "url"` | the application handed the URL to the system's opener (`Qt.openUrlExternally`); a scenario's system opens nothing and answers false (`@ljos-only`: the oracle would open it) |
| `Then the system asks the user for the "name" permission` | the system has asked the user for that permission and has no answer yet (`@ljos-only`) |
| `Then the system asks the user for no permission` | no question about a permission is waiting (`@ljos-only`) |
| `Then the system's menu bar is:` + doc string | the system shows that bar, one line a menu, item or separator (`---`), indented two spaces a level: the application menu's items under "Application", then the menus; an item is `✓ ` when checked, its text, its key as macOS writes it (`⇧⌘S`) and `disabled` when it is (`@ljos-only`) |
| `Then the system's menu bar shows "File > New"` | that menu, or item, is in the bar the system shows; ` enabled`, ` disabled`, ` checked` or ` unchecked` after it says how the item is (`@ljos-only`) |
| `Then the system's menu bar does not show "File"` | the bar the system shows has no menu with that title (`@ljos-only`) |
| `Then the system lists the windows in the menu "Window"` | the system lists the application's windows in that menu of the bar it shows (macOS's Window menu); `in no menu` says it lists them in none (`@ljos-only`) |
| `Then the system shows no menu bar` | no bar of the application's is in the system's menu bar (`@ljos-only`) |
| `Then the "role" named "name" is inside the "role" named "name"` | the second is its parent in the accessibility tree; the top is the `"window"` named `""` |
| `Then the accessibility tree's focus is the "role" named "name"` | the one node a screen reader reads as having the keyboard; the `"window"` named `""` when no item has it |
| `Then the "role" named "name" is checked` / `is not checked` | a state a screen reader reads of the node: `checkable`, `checked`, `partially checked`, `pressed`, `expandable`, `expanded`, `selectable`, `selected`, `read-only`, `disabled`, `live` (a change of it is said without the user going to it) or `assertive` (said at once), and `off screen` (wholly outside the window, so not read as shown) (`@ljos-only`: what Qt hands an assistive technology cannot be read from QML) |
| `Then the "role" named "name" is item N of M` | its place among the ones it is listed with, from 1, and how many there are (`@ljos-only`) |
| `Then the "role" named "name" is not an item of a set` | it tells no place (`@ljos-only`) |
| `Then the "role" named "name" is at N in the range N to N` | the value of a slider, a spin box or a scroll bar, and its least and greatest (`@ljos-only`) |
| `Then the "role" named "name" has no range` | it tells no value of that kind (`@ljos-only`) |
| `Then the "role" named "name" is labelled by the "role" named "name"` | the second is what names the first (`Accessible.labelledBy`) (`@ljos-only`) |
| `Then the "role" named "name" is labelled by nothing` | (`@ljos-only`) |
| `Then the "role" named "name" is called a "words"` | what a screen reader says the node is when its role has no name of its own on the platform (`@ljos-only`) |
| `Then the reload error matches "regex"` | the message of the last reload that failed, which stays until a reload succeeds (`@ljos-only`) |
| `Then there is no reload error` | no reload has failed, or one succeeded since (`@ljos-only`) |
| `Then the reload error is in "X.qml" at line N` | where the mistake is (`@ljos-only`) |
| `Then N reloads have happened` / `Then 1 reload has happened` | changes applied since the application started (`@ljos-only`) |
| `Then the picture of "photo" is kept at 224 by 112 pixels` | the size in pixels of the picture kept for an Image, which may be smaller than the picture itself (`@ljos-only`: the oracle does not say what it keeps) |
| `When the host asks for a picture of "src"` / `Then the host's picture is W by H pixels` / `Then the pixel at X, Y of the host's picture is "#rrggbb"` / `Then the host is refused a picture because "why"` / `Then the host is called back with no picture` | a picture of an item that the program's own Rust takes with no script (`ljos::item::grab`): a frame must run before it comes, so let time pass between asking and reading; its pixels read over black (`@ljos-only`: Qt's C++ grab is not the oracle's to give) |
| `Then no picture is kept for "photo" yet` | no pixels are kept for an Image yet: they are still being decoded (`@ljos-only`) |
| `Then the pointer shows the "SplitHCursor" cursor` | the `Qt.CursorShape` the pointer shows where it is (`@ljos-only`: the oracle runs off-screen, without a pointer) |
| `Then the input method is told the editor is at X, Y sized W by H` / `the cursor is at X, Y sized W by H` | where an input method that places its own windows by the text (Android's CursorAnchorInfo) is told the editor with focus and its cursor are, in the window's coordinates (`@ljos-only`: the oracle has no input method) |
| `Then the input method is told the composed characters are at:` + table / `Then the input method is told nothing is composed` | each UTF-16 unit being composed, a row each with `x`, `y`, `width` and `height` columns in the window's coordinates; a character outside the Basic Multilingual Plane is two rows (`@ljos-only`) |
| `Then the input method is told of N composed units` / `Then the input method is told composed units A and B share a box` / `Then the input method is told each composed unit has a width` / `Then the input method is told no two composed characters overlap` | how many UTF-16 units are composed, that two of them (one character outside the Basic Multilingual Plane) have one box, that none has a box of no width, and that no two composed units' boxes overlap, not even as one box (text of both directions side by side, a unit a character), with no numbers that hang on the font (`@ljos-only`) |
| `Then the application sees "Ctrl+Shift" held` / `Then the application sees no modifier held` | the keyboard modifiers native code is told are held (`ljos::keys::keyboard_modifiers`), as the last key, pointer or wheel event said: `Shift`, `Ctrl`, `Alt`, `Meta` joined by `+` (`@ljos-only`: Qt gives QML no application-wide value) |
| `Then the application was asked to quit` / `Then the application was not asked to quit` | whether `Qt.quit()` was called, which a host answers by ending (`@ljos-only`: the oracle is itself the application that would end) |
| `When the application ends` | the application ends as a host ends it after `Qt.quit()`, its windows still open: what each window keeps of itself (a `restorationId` window's `saveState()`) is kept. The engine lives on, so a file loaded after it is a later run (`@ljos-only`: the oracle is itself the application) |
| `Then the program carries no JavaScript engine` | the program was built without the JavaScript engine and has started none: every expression it ran was native code (`@ljos-only`) |
| `Then the application has nothing scheduled` | nothing would wake the application if no one touched it: no timer, no frame of something moving, no answer it waits for (`@ljos-only`: the oracle's event loop cannot be read) |
| `When the application's wakes are counted` / `Then the application woke at most N time(s) since its wakes were counted` | while time passes with nobody touching the application, each time it stops because a timer or a frame is due is a wake a host would have; the second step bounds those since the first (`@ljos-only`: the oracle's event loop cannot be read) |
| `When what the window's glass costs is counted` / `Then the glass's picture of what lies beneath was taken again at most N time(s) since that was counted` / `Then the glass was blurred again at least once since that was counted` | from the first step on, every new picture of the window is counted as a painter that keeps each glass's blurred picture draws it: a glass's picture is taken and blurred again only when its material, its place, what lies beneath it or the window pixels it reads change. Each later step sees the whole stretch since the first, which a read does not reset; one with no counting step before it fails (`@ljos-only`: Qt has no such item) |
| `Then the application has no fault` | no fault got past every boundary, or the one that did was cleared (`@ljos-only`) |
| `Then the file "X" ran compiled code` (or `ran no compiled code`) | the file as the application has it now runs the code compiled ahead of time from it, and some has run; or none was compiled from it as it is now, as for a file edited while the application runs (`@ljos-only`) |
| `Then no compiled code has fallen back to a script` | no expression compiled ahead of time has stopped and been run by a script instead, since the application started; `ran compiled code` is met by any one run (`@ljos-only`, with the cross-check off) |
| `Then the application fault is a "kind" matching "regex"` | the fault no boundary contained, which the host shows: its kind (`"JsException"`, `"JsInterrupted"`, `"JsOutOfMemory"`, `"Panic"`, `"Startup"`) and its message (`@ljos-only`) |
| `Then the application runs no worker` / `Then the application runs N worker(s)` | how many WorkerScript workers' threads run, those of an earlier source still ending among them (`@ljos-only`: Qt's worker of a script that never returns cannot be stopped) |
| `Then the test report is:` + doc string | everything the test runner printed, without its banner lines, the directory of the files, the runner's own name in front of a test, and the time after `skipped` |
| `Then the test report has the lines:` + doc string | those lines are in the report, one after the other |
| `Then the test run exits with status N` | the runner's exit status: the number of failed tests |
| `Then the test results' "/pointer" is V` | a value of the machine-readable report, by JSON pointer (`@ljos-only`) |
| `Then the test results' "/pointer" contains "text"` | a text of the machine-readable report, by JSON pointer, has `text` in it (`@ljos-only`) |
| `Then the check reports:` + doc string | everything `ljos check` said, in order: one line for each thing it found (`file:line:column: error: ...` or `warning: ...`), its count of files, errors and warnings, and `ljos: N errors` when there are errors (`@ljos-only`) |
| `Then the check reports the lines:` + doc string | those lines are in what `ljos check` said, one after the other (`@ljos-only`) |
| `Then TypeScript reports the lines:` + doc string | those lines are among TypeScript's in what `ljos check --tsc` said (`file:line:column: error: ... [TS2322]`), one after the other; a machine without TypeScript passes, as the check said `SKIPPED: no tsc`, except on CI (`CI` set), where it fails (`@ljos-only`) |
| `Then TypeScript reports only the lines:` + doc string | TypeScript's lines in what `ljos check --tsc` said are those, in order, each once and no other; a machine without TypeScript passes as above, except on CI (`@ljos-only`) |
| `Then TypeScript reports nothing` | no line of what `ljos check --tsc` said is TypeScript's (`@ljos-only`) |
| `Then the declarations have the line "interface Rectangle extends Item {"` | a line of what `ljos types --dts` wrote is that, its indentation aside (`@ljos-only`) |
| `Then the declaration of "Rectangle" has the member "fill: string;"` | a line of the interface's declaration is that, its indentation aside (`@ljos-only`) |
| `Then the declaration of "Rectangle" has no member "color"` | no property or method of that name is in the interface's declaration (`@ljos-only`) |

### The inspector (`tooling/mcp/`; all `@ljos-only`)

An agent asks the development build's inspector (ARCHITECTURE.md 19.4) through a real MCP client.
In a quoted text `\"` is a quote. A locator is written as the agent writes it
(`role=button[name=\"Save\"]`, `#objectName`, `text=…`, `ref=e3`). A `"/pointer"` is a JSON pointer
into the answer's structured content.

| Step | Meaning |
|---|---|
| `Given the inspector is connected` | an agent with the `inspect` capability is connected; before or after the QML |
| `Given the inspector is connected on a platform that measures no process` | the same, with the process's threads, memory and CPU time unmeasured, as on a platform the inspector cannot read them on |
| `Given the inspector is connected and masks every editable value` | the same, started so that the value of every editable field is masked, not only passwords |
| `Given the inspector is connected with the capabilities "inspect, input"` | the agent was granted those capabilities (`--mcp=` names them: `inspect`, `input`, `mutate`, `eval`, `app`); `… and masks every editable value` as above |
| `When the application watches the roots "a, b" for the entries "Main"` / `Given the application has watched the roots …` | `ljos run --watch` over those directories of the scenario, loading those keys |
| `When the application watches the roots "a" for the entries "Main" with the module "M" aliased to "dir"` | the same, started with `--alias M=dir` |
| `When the application is asked to watch the roots "a" for the entries "Main" with the module "M" aliased to "dir"` / `Then the application is refused with a message that mentions "text"` / `And the message mentions "text"` | the same, expected to be refused; every message it gave mentions the text |
| `Given the files are watched` | the host watches the files, so that `app_reload` can be answered and reloads are told; the scenario also notes what a reload needs from the first load on |
| `Given the host says the application has N windows` | what the host tells the inspector about its windows (`Inspector::set_windows`); `app_status` gives the count and says only the primary is inspected |
| `Given the inspector is served on a socket` / `When the inspector is stopped` | the same on a Unix socket in a directory of the scenario; stopped as with the application |
| `When the inspector is asked to listen on "addr" with the word for a network` / `without …` | `--mcp-bind` with or without `--mcp-insecure-lan`. An address of this machine is served; one beyond it is only checked |
| `When the inspector is asked to listen on a socket whose path is N characters long` / `… as long as the system allows` | `--mcp-socket` with a path of that length, made in a short directory of its own (never under `TMPDIR`). Too long is refused with the path, its length and the limit; the longest allowed is served |
| `Given the inspector is served on the loopback address` | the inspector also listens on `127.0.0.1` with a token file, as `ljos run --mcp` serves it; its clients hold the capabilities the inspector was connected with |
| `When a client that gives itself no name calls the tool "t" on the served inspector with:` (a `json` doc string) | a `tools/call` posted as plain HTTP with the right token and no `_meta`, as a client with no session that does not name itself; the application runs while it waits |
| `When a client makes N calls to the started application's inspector within one second` | after `When the author starts "ljos run … --mcp…"`: the inspector's second is let pass, then N `ping`s are posted one after another with the right token as plain HTTP, so a refusal is seen and not asked again; fails, with how long they took, when they took a second or more |
| `Then the first N calls are answered` / `Then call N is refused with status 429 and "Retry-After: 1"` | the statuses of those calls, and the header line the refused one carries |
| `Then call N is refused as the scenarios' own listener refuses a call` | that refusal's status, `Retry-After`, content type and JSON body are those of the 429 the steps answer themselves when the observer's calls are turned away |
| `When a client calls the started application's inspector on a connection it keeps open` | after `When the author starts "ljos run … --mcp…"`: one `ping` with the right token as plain HTTP, answered; the connection stays open until the scenario ends or the inspector closes it |
| `Then the client is answered again on that connection` | a second `ping` on the same connection; a failure says when the inspector had closed it |
| `Then the started application's token file says N calls a second` | the `calls_per_second` of the token file the started application named |
| `When the agent requests a snapshot` / `Given the agent has requested a snapshot` | `app_snapshot` |
| `When the agent requests a snapshot of at most N nodes` / `Given the agent has requested a snapshot of at most N nodes` | `app_snapshot` with `max_nodes` |
| `When the agent requests the next part of the snapshot` | `app_snapshot` with the cursor the cut snapshot gave |
| `When the agent requests a snapshot below "locator"` | `app_snapshot` of one subtree |
| `When the agent requests a snapshot N levels deep` | `app_snapshot` with `depth` |
| `When the agent requests what changed since the last snapshot` | `app_snapshot` with `since` |
| `When the agent searches for "locator"` / `Given the agent has searched for "locator"` | `app_find` |
| `When the agent inspects "locator"` | `app_inspect` |
| `When the agent inspects every property of "locator"` | `app_inspect` with `all`, which also lists properties at their default |
| `When the agent inspects the reference of the "role" named "name"` | `app_inspect` with the reference a snapshot or a search gave for that item |
| `When the agent calls the tool "name"` / `Given the agent has called the tool "name"` | any tool, without arguments |
| `When the agent calls the tool "name" with:` + doc string | any tool, with the arguments in the doc string (labelled `json`) |
| `When the agent calls the tool "name" until the answer's "/pointer" is V within N milliseconds, with:` + doc string (also `… is at least N within …`) | the tool, called again every 20 ms of application time until its answer holds V or N milliseconds have passed; the last answer is the one the next steps read |
| `When the agent calls the tool "name" on the reference of the "role" named "name"` (also `… with:` + doc string) | any tool with `target` set to the reference a snapshot or a search gave for that item; the doc string holds the other arguments |
| `When the agent calls the tool "app_batch" with N steps of "tool"` | a batch of N steps that press a key, for the limit on steps |
| `When the agent asks for the log since its last request` | `app_logs` from where the last `app_logs` answer ended |
| `When the agent reads the resource "ljos://…"` | an MCP resource |
| `When a client asks on the socket for a snapshot with the right token` | as below, on the Unix socket; also `no token`, `a wrong token` |
| `When a client asks for a snapshot with the right token` | a plain HTTP client of the served inspector calls `app_snapshot`. Also `no token`, `a wrong token`, `the token of an older start`; and `… from the origin "https://…"` or `… for the host "name"` after the token |
| `When the method "m" of "o" is called N times` | the method, N times over |
| `Then the snapshot is:` + doc string | the whole outline (labelled `text`), or the whole list of changes |
| `Then the snapshot contains "text"` / `does not contain "text"` | part of the outline |
| `Then the snapshot matches "regex"` / `does not match "regex"` | |
| `Then the snapshot has a "role" named "name" with a reference` / `Then the snapshot has no "role" named "name"` | one line of the outline |
| `Then the snapshot lists N nodes` | how many items this answer lists |
| `Then the snapshot is complete` / `Then the snapshot is cut short` | whether there is a next part |
| `Then the search finds N nodes` / `Then the search finds a "role" named "name"` | |
| `Then the answer's "/pointer" is V` / `matches "regex"` / `is at least N` | a value of the last answer |
| `Then the answer's "/pointer" has N entries` / `is absent` | a list or an object of N entries; nothing at all |
| `Then the answer is at most N bytes` | each copy of the answer, the data and the text, is that small |
| `Then the answer does not contain "text"` | neither its text nor its structured content |
| `Then the answer's text contains "text"` / `matches "regex"` | the text the tool gave, not its structured content; `matches` tries the pattern on each line, so it passes when one line matches and cannot match across lines |
| `Then the inspected property "p" is "provenance"` | `"assigned"`, `"bound"`, `"animated"`, `"host"` or `"default"` |
| `Then the inspected property "p" is assigned by "devtools"` / `is not assigned by "devtools"` | who assigned a property that was assigned: the agent, through `app_set_property` |
| `Then the inspected property "p" has the value "text"` / `was written at line N` / `is bound at tier T` | the tier is `0`, `1` or `js` |
| `Then the inspected property "p" is bound to the expression "text"` | the text of its binding, as written or as an agent bound it |
| `Then the answer has no inspected property "p"` | |
| `Then the agent is refused with "code"` | the error code of 19.4: `"not_found"`, `"ambiguous"`, `"stale_ref"`, `"invalid_argument"`, `"capability_denied"`, … |
| `Then the agent is told the reference is stale` | refused with `"stale_ref"` |
| `Then the refusal mentions "text"` / `Then the refusal names N candidates` | what the refusal says to do next |
| `Then the agent is offered the tools "a, b, c"` | the tool list, in order |
| `Then the agent is offered no tools` / `When the agent lists the tools again` | the list as a client asks for it again, after the application has run what was asked of it |
| `Then the agent is told the tools changed` | after the application has run what was asked of it, the inspector sends the agent `notifications/tools/list_changed` (and said at connect that it would) |
| `Then the tool "t" takes:` / `answers with:` (a `json` doc string) | the tool's `inputSchema` / `outputSchema`, as JSON and not as text |
| `Then the tool "t" is described as "text"` | its description |
| `Then the tool "t" is listed as giving its person N ms to answer` / `is listed as asking nobody` | the consent time in its listing's `_meta` (`dev.ljos/consent_ms`): the application's tools have one, `0` when they do not ask; the inspector's own have none |
| `Then every tool the agent is offered is marked read-only` | |
| `Then the inspector's instructions match "regex"` | what the server tells an agent when it connects |
| `Then the answer has a PNG picture W by H pixels` / `Then the pixel at X, Y of the picture is "#rrggbb"` | the picture of `app_screenshot` |
| `Then the resource contains "text"` | |
| `Then the client is answered` / `Then the client is refused with status N` | the HTTP client's answer |
| `Then the client's answer contains "text"` / `does not contain "text"` | |
| `Then the token file can be read by its owner alone` / `Then the token file names an address on this machine` | |
| `Then the socket can be used by its owner alone` / `Then the socket is gone` / `Then the token file is gone` | the Unix socket's mode; what the stopped inspector left in the file system |
| `Then the inspector is refused with "text"` / `Then the inspector is served` / `Then the inspector is allowed to listen there` / `Then the warning mentions "text"` | what asking for an address came to |
| `Then the application is left idle` | no request waits, no frame is asked for and nothing woke the application since it last ran |
| `Then the accessibility tree is not being kept` | the tree the inspector read is no longer followed |

### The authoring tools (`tooling/mcp/author-*.feature`, `tooling/fmt.feature`; all `@ljos-only`)

An agent asks `ljos mcp` (ARCHITECTURE.md 19.3) through a real MCP client, or an author runs `ljos`
in a terminal. There is no application: the files the scenario gives (`Given the file "X":`, with
any name, written without the indent of its doc string; one whose name ends in `.sh` or whose text starts with `#!` may be run) are
a project in a directory of its own. Once the tools are connected, the agent's steps of the
inspector above (`When the agent calls the tool …`, `When the agent reads the resource …`,
`Then the answer's "/pointer" …`, `Then the agent is refused with …`, `Then the refusal mentions …`,
`Then the agent is offered the tools …`, `Then the resource contains …`) speak to them.

| Step | Meaning |
|---|---|
| `Given the authoring tools are connected` | `ljos mcp` is started on the scenario's files with no capability; give the files first |
| `Given the authoring tools are connected with the capabilities "fs, run"` | the same, started with `--caps` |
| `Given the authoring tools are connected with the capabilities "run" and the features runner "runner.sh"` | the same, started with `--features-runner` naming a file of the scenario |
| `Given the file "X" outside the project:` + doc string | a file in a directory beside the project, which no path of the project names; give it before the link to it |
| `Given the project's "docs" is a link to "X" outside the project` | a symbolic link in the project to a file or directory of the one beside it; give it before the agent connects |
| `Given the agent has called the tool "name" with:` + doc string | a call whose answer a later step builds on |
| `When the agent lists the resources` | MCP `resources/list`; the answer is the URIs, one a line |
| `When the agent asks for the prompt "name"` / `When the agent asks for the prompt "name" with:` + doc string | an MCP prompt, with the arguments in the doc string (labelled `json`) |
| `When the author runs "ljos fmt --check ."` / `Given the author has run "…"` | the command line, run in the project's directory; it starts with `ljos` (or `ljos-fuzz`, the differential fuzzer), or with a task of this repository's `mise-tasks/`, which runs on the project as a checkout of its own: git finds no repository above it, and what it writes on its output is kept apart from its errors. It is the author's and not the suite's: the variables mise sets for the task that runs the suite (`MISE_ORIGINAL_CWD`, `MISE_CONFIG_ROOT`, `MISE_PROJECT_ROOT`, every `MISE_TASK_*` and `usage_*`) are not given to it, unless the scenario sets one (`tooling/authored-commands.feature`) |
| `When the author runs "mise-tasks/mcp" in "wt"` | a task of `mise-tasks/`, run in a directory of the project |
| `When the author runs "…" and saves the file "X" as soon as "Y" is there:` + doc string | someone saves X while the command runs: it is held still (`SIGSTOP`) once there is a file Y, X is written, and it goes on. The step fails where the command was over by then or had written X, so give it enough files to work on |
| `Given the author saves the file "X" as soon as it is read next:` + doc string | someone saves X while the next command the author runs, or the next tool the agent calls, has it open: that reads X as it was, and finds the new text there when it writes. The step's action fails where it does not read X. X is a pipe until then, so give the file by name: a walk of a directory passes a pipe over |
| `When the author runs "…" and ends it with SIGINT as soon as the file "X" has changed` / `with SIGKILL` | the command is stopped half way; its status is the one a shell gives (130, 137). The step fails where it was over by then |
| `Given the author's environment has "NAME" set to "value"` / `has no "NAME"` | a variable of the commands the author runs from then on, or one taken away; `{project}` in a value is the project's directory with no link in it, `{PATH}` the runner's own `PATH` |
| `Given the scenarios are run by the mise task "features:changed", started in "elsewhere"` | the suite's environment has what `mise run` sets for that task of the repository, started in a directory of the project, however the suite was really started; `And that task was given "x" for its argument "name"` adds its `usage_name` |
| `Given the project is a git checkout with the linked worktree "wt"` | the project made a git repository with its files committed, and `git worktree add` of a worktree inside it (excluded from the repository) on a branch of its own; the files given before it are in both, those given after it only in the main checkout, outside git |
| `Given the author's desktop setting "org.freedesktop.appearance" "reduced-motion" is uint32 1` | what the settings portal of a session bus of the scenario's own says to the commands the author runs: `"text"`, `uint32 N`, `true` or `false`; without one their bus is not there, so the developer's desktop never reaches them |
| `When the author's desktop says "org.freedesktop.appearance" "reduced-motion" changed to uint32 1` | the portal of the started application's desktop (which a desktop setting gave it) sends `SettingChanged` for the key, to whoever on the bus listens, and says the value from then on |
| `When another program on the author's desktop's bus sends the signal "org.example.Weather" "Changed"` | a connection of its own sends the signal to nobody in particular, and leaves the bus |
| `When a name on the author's desktop's bus changes hands` | a well-known name goes from one connection to another, and both leave: the bus says each owner to all who listen (`NameOwnerChanged`) |
| `Then the bus sent the application nothing since the wakes were counted` | what the desktop's bus sent the application's connections, read by a monitor of the scenario's that watched the bus from before the application connected: each message addressed to them, and each broadcast signal a rule they asked for (`AddMatch`) let through; a failure names each message, its sender, path, leading text arguments and the connection it went to |
| `Then the bus sent the application only "org.freedesktop.portal.Settings.SettingChanged" for "ns" "key" since the wakes were counted` | the same, and it was one message, that signal for that namespace and key |
| `Then no thread but the window's woke since they were counted` | after `When the wakes of the application's threads are counted`, of an application the author started or a shell's. A thread woke when something ended its sleep: one still finishing its work when the count began, and asleep only after, did not. A failure names each thread that woke, how many times and what it sleeps in now (its `wchan`: an event loop's poll, a futex, a sleep), what the session bus sent the application meanwhile, when a monitor of the scenario's watched it, and the lines received from the application's errors meanwhile (up to ten): a line of its log wakes the thread that writes it, `ljos-stderr` |
| `Then no thread but the window's and those that hear the session bus woke since they were counted` | the same, and zbus's executor, async-io's reactor and the settings' thread may wake too: the threads a message of the session bus wakes |
| `Then the session bus answered each call the application made within 500 milliseconds` | each method call the application's connections made on the session bus, read by a monitor of the scenario's, was answered (a return or an error) within the time after it was asked; a failure names each late or unanswered call, whom it asked and how long it waited |
| `Then the answer's "/pointer" is:` + doc string | a text of the last answer, whole (a diff, a formatted file) |
| `Then the prompt contains "text"` | part of the prompt's text |
| `Then the prompt names the tools "a, b, c"` | the tools the prompt names in backticks, in the order it first names them; each must be a tool the agent is offered |
| `Then the agent is offered the prompts "a, b, c"` | the prompt list, in order |
| `Then the authoring tools' instructions match "regex"` | what the server tells an agent when it connects |
| `Then the file "X" is:` + doc string | the whole text of a file of the project, as it is now |
| `Then the file "X" mentions "text"` | the text is somewhere in a file of the project, as it is now (a report a command wrote) |
| `Then the project has no "X"` | no file, directory or link at that path of the project |
| `Then the project has no file whose name ends in "X"` | none in any directory of the project |
| `Then the project holds the files as they were given, and no others` | every file the scenario gave or saved, byte for byte, and nothing beside them |
| `Then the JSON file "X" has "/pointer" equal to V` | a value of a JSON file of the project, written as JSON (`null`, `true`, `"text"`, a number) |
| `Then the picture "X.png" is W by H pixels` | the size of a PNG of the project, as a command wrote it |
| `Then the pixel at X, Y of the picture "X.png" is "#rrggbb"` / `is transparent` | one pixel of a PNG of the project, as a command wrote it: an opaque colour, or alpha 0 |
| `Then the pictures "a.png" and "b.png" have the same pixels` | two PNGs of the project, as commands wrote them, are one picture: the same size and every pixel alike |
| `Then a desktop with the system files under "root" keeps up to N MiB of decoded pictures` | the image budget (ARCHITECTURE §8.5) the files under a directory of the project give, read as `/`: `proc/meminfo`, `proc/self/cgroup` and `sys/fs/cgroup/…/memory.max`; or `a phone` (`@ljos-only`: Qt has no such budget) |
| `When the program is built for a device` / `for a panel` | the project built as the build script of a program for that tier builds it (`ljos::build::Device`); no Rust is compiled. A `Cargo.toml` that sets the other of the two tiers fails the step |
| `Then the device's program has the files:` / `the panel's program` + table `file` | every file that program carries, with its extension, and no other; the last build was for the tier named |
| `Then the build for a device fails with "text"` / `for a panel` | it was refused, and what it said has the text; the last build was for the tier named |
| `Then the command prints:` + doc string | everything the command wrote to its output |
| `Then the command's standard output is:` + doc string | what a task of `mise-tasks/` wrote to its output, without its errors |
| `Then the command exits with status N` | |
| `Then the command's output mentions "text"` / `does not mention "text"` | in what it wrote to its output or as errors |

### A packed application (`tooling/packed-log.feature`, `tooling/pack-files.feature`, `tooling/bundle.feature`, `tooling/tree-shaking.feature`; all `@ljos-only`)

The scenario's files (the QML, and the pictures, fonts and other files given with the steps of
files above) are a project, compiled into a pack the way a program's build script does
(`ljos::build::Options`), and a program that links no parser runs it.

A scenario that builds a program as the bundle ships it (`When the author runs "mise-tasks/bundle .
--out app"`, not `--dry` or `--update-for`) links it in the bundle's small profile, LTO and
stripped; that build's time does not count against the scenario's deadline ("The scenario
deadline"). A runner with no Rust copies what the bundle wrote, what it said and its exit status
from `LJOS_DYLIB_PROGRAMS`'s `bundled/` instead, where a run that builds them and sets
`LJOS_DYLIB_PROGRAMS_OUT` kept each build, named by its command, the author's environment and the
project's files. CI keeps them for any feature file, as it keeps the programs of a set (below).

| Step | Meaning |
|---|---|
| `When the packed application runs` | the pack built and run by a program of its own, until it quits; it carries the files its build carries by default |
| `When the packed application runs with the arguments "--store /mail"` | the same, given those words, split at spaces, as the application's own command line after the program |
| `When the project is packed` | the pack built, not run; a QML file that does not compile fails the build |
| `When the project is packed with the files that do not compile` | the same, with a file that does not compile kept in the pack with why |
| `When the project is packed for a program its users may change` | the same, the pack carrying the sources its files were compiled from; packed as a shaken build packs, which for such a program leaves nothing out |
| `When the project is packed carrying only "png, ttf" files` / `carrying no other files` | the same, carrying the files of those kinds alone, or none besides the QML; the files a module's build keeps (`RESOURCES`) are carried either way |
| `When the project is packed shaken` | the same, leaving out the files nothing reaches from `Main`, as a shaken build does; each is kept as a failure that says it was left out, and a packed application that runs after it runs that pack. It carries only the pictures, fonts and other files its QML and scripts name; of the files it carries it leaves out the inline components nothing makes, the exports nothing reads and the `///` descriptions |
| `When the project is packed shaken keeping "img/*.png"` | the same, also keeping what the pattern names (`--keep`): files, pictures and types |
| `When the project is packed shaken keeping its descriptions` | packed shaken, carrying the files' `///` descriptions |
| `When the project is packed shaken for the locale "is"` | packed shaken, carrying the catalogues in `i18n` of that locale alone (`--locale`); a catalogue that names no language is carried whatever the locale |
| `When the project is packed shaken cutting the font "fonts/*.ttf"` | packed shaken, cutting the fonts the pattern names to the glyphs of the characters its QML, scripts and catalogues write out (`--subset-font`) |
| `Then the packed application's errors mention "text"` / `do not mention "text"` | what the program wrote as errors (its log) |
| `Then the pack carries the files:` + table `file` | every file the pack carries besides its QML, by its path under the project |
| `Then the pack carries no files besides its QML` | |
| `Then the pack lists as left out the files:` + table `file` | every file the pack lists as left out, which the program says was left out when asked for it; no other |
| `Then the pack's catalogue "is" carries the messages:` + table `message` | the source texts of the messages the pack's `i18n/is.ljl` carries, each by its context when it has one (`Main: Open`), every one in order |
| `Then the pack's font "fonts/icons.ttf" draws 1 of its 3 glyphs` | of a font the pack carries, how many glyphs draw something; a cut font keeps the others' places, empty, so glyph numbers stay |
| `Then the pack carries the QML files:` + table `file` | every QML file the pack carries, by its key (`Main`, `parts/Gauge`) |
| `Then the pack's file "Main" carries the inline component "Card"` / `leaves out the inline component "Old"` | the inline component of the QML file the pack carries by that key, with what is written in it, or with its root's type alone, as a shaken pack leaves one out; a component left out is given something in it to lose |
| `Then the pack's module "logic.lts" exports "cube, square"` | every name the module exports, in order, in each file of the pack that imports it |
| `Then the pack's module "logic.lts" is not run` | in each file of the pack that imports it the module is one that runs nothing and exports nothing, as a shaken pack carries a module nothing reads |
| `Then the pack carries the descriptions` / `leaves out the descriptions` | whether some QML file the pack carries has its `///` descriptions, or none does |
| `Then the reach names the types "Button, Item"` / `does not name the type "Slider"` | what the reach beside the pack (`ljos::build::reach_path`) says the files reach from `Main`: each type is in some module of it, or in none |
| `Then the reach names the files:` + table `file` | every component file the reach beside the pack says is reached from `Main`, with its extension |
| `Then the pack names its files at the addresses:` + table `address`, `file` | every `qrc:` address the pack names a file by, in order, with the file's path under the project |
| `Then the pack says these files did not compile:` + table `file`, `why` | each QML file the pack says did not compile, by its name without `.qml`, and part of why |

### A set of programs that share the runtime (`tooling/runtime-modules.feature`; all `@ljos-only`)

A set is what `mise run bundle --dylib` lays out: a program in `bin/`, and in `lib/` the shared
runtime (`libljos_dylib<hash>.so`) and Rust's standard library it loads, and in `lib/ljos/` the
module libraries it may load and `modules.json`, which names them. The set the first steps read is
laid out from `examples/packed-app/qml` by `features:run` before the ledger starts (a first build of
the runtime takes far longer than a scenario's deadline), or named by `LJOS_DYLIB_SET`; the run also
builds the runtime and module libraries the scenarios' own programs link, so each scenario only
relinks its program. A program the scenario builds (`Given a program built with`) is
laid out from the scenario's own files, with every module library the bundle makes for an import
and every picture format (`scripts/set-parts.txt`, which each place that builds a set reads),
so that the programs of one set of flags share one build of the runtime whatever their QML reaches.
A runner with no Rust copies it from `LJOS_DYLIB_PROGRAMS` instead, where a run that builds them and
sets `LJOS_DYLIB_PROGRAMS_OUT` kept each program, named by its flags and files; a program whose
runtime is not the one kept for its flags fails there. Linux only, as the layout is.

CI keeps what the feature files it runs need, whichever files those are: before the ledger,
`scripts/ci-features-build.sh` runs the scenarios that build or bundle a program (in the job
`features-build` on the main check, in `features` itself on a pull request), and
`scripts/kept_programs.py` finds them, and whether the set is needed, by the steps
`scripts/set-steps.txt` lists. A new feature file needs nothing more. A new step that reads the set
or builds a program goes in `scripts/set-steps.txt`; until it does, `mise run ci:test` fails and
prints the line to add. The ledger itself builds nothing in CI (`LJOS_FEATURES_NO_BUILD`), so a
program nothing kept fails its scenario by name. A pull request leaves
`tooling/runtime-modules.feature` to the main check unless it changes the file or what the set is
made of (`SET_RUNTIME` in `scripts/ci_changes.py`): laying the set out takes a runner longer than
building everything else the ledger runs.

| Step | Meaning |
|---|---|
| `Given a set laid out by the bundle with "--dylib"` | the set the steps below read and run |
| `Then the set holds "bin/<set>", "lib/libljos_dylib<hash>.so", "lib/libstd<hash>.so" and "lib/ljos/modules.json", and nothing else` | every file below the set, each named once: `<set>` is the set directory's name and `<hash>` the `-` and hex digits cargo or rustc put in a library's name, where they put any (cargo leaves them out of a path package's dylib unless `__CARGO_DEFAULT_LIB_METADATA` is set) |
| `Then the set's program finds the runtime through its own directory, not the system's` | its dynamic section (`readelf -d`, else `objdump -p`) needs the runtime and the standard library by the names `lib/` has, has the rpath `$ORIGIN/../lib`, and no runpath, which `LD_LIBRARY_PATH` would come before |
| `When two copies of the set's program run headless until both are idle` | both started with `--headless`, no display, no session bus and no `LD_LIBRARY_PATH`, and waited for until the scheduler has run none of either's threads for 1.5 s (`/proc/<pid>/task/*/schedstat`), longer than the second after its first frame at which the shell gives freed heap back; then each one's mapping of the runtime is read from `/proc/<pid>/smaps` and both are stopped |
| `Then each copy maps the set's runtime and is counted only part of its pages` | each maps the runtime from the set's `lib/`, and its `Pss` there is less than its `Rss`: the pages are shared, not read twice |
| `Then a program built on the facade without --dylib needs no library of Ljós's or of Rust's to start` | `packed_log` (`LJOS_PACKED_LOG_BIN`), linked as the bundle links a static program, needs no `libljos*` and no `libstd-*` |
| `Given a program built with "--dylib"` | a set the scenario's files are laid out into by `When the program loads`, with those flags and every module library a file can import, so that the set carries `lib/ljos/libljos_lottie.so`, `libljos_xml.so` and the rest; with `--inspector` too, the program serves the inspector |
| `Given a program built with "--dylib" that has loaded "uri"` | the same, laid out from QML of the steps' own that imports the module in an item of a `Loader`, run until it is idle with the module loaded; the QML lets the item go 200 ms after it starts. Only `Qt.labs.lottieqt` and `QtQml.XmlListModel` have such QML |
| `Given the file "lib/…" is removed` | the set's file is removed once it is laid out, before the program runs |
| `Given "lib/…" is replaced by the same module from another build` | the module library's header gets another set id once the set is laid out: what a build from other sources, flags or compiler carries |
| `When the program loads "Main.qml"` | the set laid out from the scenario's files with that file its root, and its program run with `--headless`, no display, no session bus, no `LD_LIBRARY_PATH` and no `LJOS_MODULE_PATH`, until the scheduler has run none of its threads for 1.5 s or it has ended |
| `When the item that imported it is destroyed` | waits until the steps' own QML says its item is gone, and the program is idle again |
| `When the program is idle for <n> seconds` | the program is left alone that long, what the scheduler ran of each of its threads read before and after (`/proc/<pid>/task/*/schedstat`: nanoseconds on a CPU and times put on one, far finer than `/proc/<pid>/stat`'s 10 ms ticks) |
| `Then the log says "text"` | the program's log, which it writes to its errors, has the text |
| `Then the program's loaded modules are "uri"` / `are empty` | the modules its log says it loaded (`module "uri" loaded from lib/ljos/… in … ms`) are those (a library with several names is named by any one of them, and each name stands for one library, so that a second one that adds its types to the same module is an error), and the files it maps under `lib/ljos` (`/proc/<pid>/maps`) are the libraries the log names, no more and no fewer; the program is still running |
| `Then no file under "dir" is mapped by the program` | no file below that directory of the set is in `/proc/<pid>/maps` |
| `Then loading fails with "text"` | the program ended unsuccessfully, and its errors have the text |
| `Then the program used no CPU time while idle` | the scheduler ran none of its threads while it was left alone; a failure names each thread that ran, how often and for how long, and what the program logged |
| `When an agent calls the inspector tool "tool"` | the program, built with `--inspector`, runs with `LJOS_MCP=inspect` and `LJOS_MCP_DIR` its own directory; once its token is there the tool is called with no arguments through `ljos attach` (`LJOS_BIN`), and the answer kept |
| `Then the answer lists "uri" with its library path, its runtime build and how long it took to load` | the answer's `modules` has one whose `uris` hold the URI, with a `path` under `lib/ljos/`, the runtime's `set_id` and a `load_ms` |
| `Then the answer says the program could still load "name" for "type"` | the answer's `loadable` has a library of that name whose `types` hold the type, with a `path` under `lib/ljos/` |
| `Then the answer does not say the program could still load "name"` | the answer has `loadable`, and none of its libraries has that name |
| `Then the answer lists the runtime itself with its build` | the answer's `runtime` has a `path` under `lib/` naming `libljos_dylib` and a hex `set_id` |

### Packages (`packages/`; all `@ljos-only`)

A package is a zip of a directory of the author's project, made when the step runs, so a later step
that gives one of its files again changes the next package, not this one. It is given to the author
beside the project's files, for `ljos package` to read.

| Step | Meaning |
|---|---|
| `Given the package "name" made of the directory "dir"` | every file under `dir`, deflated, at its path below `dir`, in order of path |
| `Given the package "name" made of the directory "dir" and the entry "entry"` | the same, and one entry more whose name is written as given (`../outside.txt`, `C:/x`, `a\\b`) and whose text is `x` |
| `Given the package "name" made of the directory "dir" and the link "entry" to "target"` | the same, and a symbolic link entry, its target as given |

### A user's directory (`hot-reload/user-qml.feature`; all `@ljos-only`)

A shipped application built ahead that lets its users change it (`App::user_qml`, the `ljos`
feature `user-qml`). The scenario's files are the application's, built into a pack that carries
their sources; the user's directory is a directory on the real disk. The steps come after the QML.

| Step | Meaning |
|---|---|
| `Given the user's file "X":` + doc string | the user's directory has the file, before the application runs |
| `Given the user's file "X" with bytes that are not text` | the user's directory has the file, before the application runs, and it cannot be read: a byte of it is in no UTF-8 text |
| `Given the user's file "X" links to a file outside the user's directory` | the file is a link that leads out of the directory |
| `Given the application keeps its user's modules in "qml"` | the directory in the user's whose files are named as on the application's import path (`UserQml::modules`): `qml/Lib/Badge.qml` is `Lib/Badge.qml`, and hides a file of that name beside the directory; give it before the application runs |
| `Given the application reads its user's "theme.json" itself` | the user's `theme.json` is the application's to read, not a theme of `Ljos.Design` (`UserQml::theme(false)`): it is neither applied nor watched, and a save of it waits for nothing; give it before the application runs |
| `When the application runs "Main.qml" built ahead, with the user's directory over it` | the scenario's files built ahead (`build::Options::with_sources`), run with the user's directory over them; the root is made of the entry in a window of its own |
| `When the application runs "Main.qml" built ahead from an older "X.qml", with the user's directory over it:` + doc string | the same, with `X.qml` compiled from the doc string while the pack carries the scenario's text of it, as a build that was not redone after a change |
| `When the application runs "App.qml" built ahead in a window of its own, with the user's directory over it` | the same, of every file given so far, with the root made of the entry with no parent and shown in a window of its own, as an application's first window is |
| `When the application runs "Main.qml" built ahead, without a user's directory` | the scenario's files built ahead with their sources, run as an application built without `user-qml`: no compiler is installed |
| `Given the application's plugin file "X":` + doc string | a file of the directory the application loads QML from while it runs (`UserQml::loads_from`), on the real disk |
| `When the application fetches its plugin file "X" again:` + doc string | the application writes another version of the plugin directory's file while it runs, as a plugin fetched again is |
| `Given the application's plugin file "X" links to the file "Y" outside the application's directories` | the plugin directory's file is a link that leads out of it, to a file given outside the application's directories |
| `Given the file "X" outside the application's directories:` + doc string | a file on the real disk in neither the user's directory nor the plugin directory |
| `When the application's plugin "X" is given to the method "M" of "obj"` / `When the file "X" outside the application's directories is given to the method "M" of "obj"` | the method is called with the file's `file://` address |
| `When the text "T" is given to the method "M" of "obj" with the address of the application's plugin "X"` | the method is called with the text and the address the file `X` of the plugin directory would have |
| `When the user saves the file "X" as:` + doc string / `When the user removes the file "X"` | while the application runs; the step waits for what the save brings |
| `When the user saves the file "X" with bytes that are not text` | while the application runs, the file becomes one that cannot be read; the step waits for what the save brings |
| `When the user renames the file "X" to "Y"` | while the application runs, in one move and with its text as it is; the step waits for what that brings |
| `When the user saves the file "X" as a link to a file outside the user's directory` | while the application runs, the file becomes a link that leads out of the directory; the step waits for what the save brings |
| `When the user's directory is removed and made again` | the directory is removed and made again at its path before the application hears of either; the step waits for the wake |
| `When the user's directory is read` | what the application's start woke it for is answered first, until no wake comes for 250 ms (2 s at most); then the directory is listed, as a file manager or a shell lists it; nothing in it changes |
| `When N second(s) pass(es) with the application answering every wake` | for N seconds of real time nobody touches the application, which takes what each wake brings as a host does; the wakes are counted from the step before on; the start's were taken by the read step |
| `Then the application was woken at most N time(s) while it was left alone` | the wakes counted by the step above |
| `Then the user's files are compiled` / `are not compiled` | whether the compiler ran: it does once the user has a file |
| `Then a compiler was made for text` / `Then no compiler was made for text` | whether a script asked for a text or a plugin file yet, which makes the texts' compiler |
| `Then the user's directory is watched` | the application keeps a watch, on the directory or on the nearest one above it |
| `Then N saves of the user's files have been applied` | the saves applied as reloads |
| `Then the application was told of a fault matching "regex"` / `Then the application was told of no fault` | what the application's fault handler (`UserQml::on_fault`) heard |

### The `top` overlay (`tooling/top.feature`; all `@ljos-only`)

A development build's overlay (ARCHITECTURE.md 19.10) of where the last frame's time went. The steps
come after the QML. Showing it runs no frame: it is given the frames the application runs anyway.

| Step | Meaning |
|---|---|
| `When the top overlay is shown` / `When the top overlay is hidden` | as `ljos run --top` shows it; hiding forgets what it recorded |
| `Then the top overlay shows nothing` | it is hidden |
| `Then the top overlay's title is "text"` / `Then the top overlay's title matches "regex"` | its first line: `no frame yet`, or the frame's number and time |
| `Then the top overlay lists the lanes "a, b, c"` | the lanes of its rows, in order |
| `Then the top overlay has charged "owner"` / `Then the top overlay has charged nobody` | an owner charged for scheduled work in any frame since it was shown: `application`, `inspector`, or a boundary by type and name (`Loader \"loader\"`) |
| `Then the top overlay keeps no frame coming` | with it shown, the scene asks for no frame and for no wake |

### The observer (`tooling/observe-*.feature`; all `@ljos-only`)

`ljos observe` (ARCHITECTURE.md 19.5) opened on the application, and driven through its own
inspector as an agent drives it: found by locator and pressed, never reached into. A quote in a
locator is written `\"`. A step that looks at the observer's window waits for what it asked the
application to arrive, looking again after each frame it runs, never on a timer. A look whose answer
leaves items out fails rather than check part of them.

| Step | Meaning |
|---|---|
| `When the application is observed` | the observer opens on the application, in a window of its own |
| `When the program is observed` | the observer opens on the set's program (`Given a program built with "--dylib --inspector"…`, `@desktop`), through the token its inspector wrote, in a window of its own; the observer steps below drive it |
| `When the observer's window is W by H pixels` | its window is given that size, as a window manager or a page holding it would |
| `When the observer's "locator" is clicked` | once the observer shows it |
| `When the observer's last shown "locator" is clicked` | of what it finds drawn whole inside its window, the last in reading order (in a list that follows its end, the newest row in view), once there is one |
| `When the observer is given the keys "Tab Right Return"` | its window is first given the keyboard, then the chords, separated by spaces, are pressed one after another on what has focus |
| `When the observer's "locator" is clicked while the application turns every call away` | every call to the application is turned away (429) from just before the click, by a listener of the test's own that its token file names meanwhile, until the observer's status shows, whole, that the values are asked again in a moment; fails when it does not within 2.5 s. The inspector's own limit is not what refuses here |
| `When the observer's "a" is clicked while the application turns every call away, and its "b" is put away meanwhile` | as above; fails when `b` is still found a second after calls began to be turned away, while no answer about what was clicked can have come |
| `When the observer's "a" is clicked while the application turns calls away for a moment, and its "b" once it answers again, which shows "v" before the first is answered` | `a`'s call is turned away by a listener of the test's and its wire asks again there, where it is kept; once the observer shows `v` for `b`, the kept call is passed on to the application, and the step waits until the observer took that answer; no part of the order depends on the clock |
| `When the observer's "locator" is scrolled N notches right` / `left` / `up` / `down` | the wheel turned over it, once the observer shows it; whatever scrolls under the pointer takes it |
| `When the observer's "locator" is shown` | waits for what an answer still on its way lays out, failing if it never comes |
| `Then the observer shows "text"` / `does not show "text"` | an item whose words contain the text, whatever the case |
| `Then the observer shows "text" whole` | every item with those words has room for all of them inside its window, is drawn at each of its corners (no panel around it clips it), and none is elided; an inspection cut short of saying whether it is elided fails |
| `Then the observer's "locator" is shown whole` | the same, for every item the locator finds: one row of a list (`>> nth=-1`, the last, as the rows are read in their order) where the words are in every row and rows scrolled out of the list are not shown at all |
| `Then the observer has "locator"` / `does not have "locator"` | an item the locator finds |
| `Then the observer's "locator" is at least N pixels wide` / `high` | every item it finds is given that much room |
| `Then every "locator" in the observer lies within the width of its window` | across only: a list holds rows below its window's bottom on purpose; a locator that finds nothing fails |
| `Then no two "locator" in the observer overlap` | no item it finds is drawn over another |
| `Then the observer's "a" lies above its "b"` / `left of its "b"` | where one lies from the other |
| `Then the observer's "a" ends level with its "b"` | the bottoms of the first each finds are level |
| `Then the observer's "a" is wider than its "b"` | the widest the first finds is wider than the widest the second finds; a width that is not a finite number fails, named |
| `Then the observer's log has no warning matching "regex"` | what the observer itself warned of, read from its inspector |
| `Then the observer's own audit finds no "code", "code" or "code"` | its audit of its current window, with only those rules; a rule the audit did not check fails the step |
| `Then the observer passes its own audit` | its audit of its current window finds no error |
| `When the work of the application and its observer is counted` / `Then the application and its observer did no work since it was counted` | neither ran a frame, a binding or a script since |
| `Then the application has nothing scheduled` | no timer, animation or frame is waiting in the application |

### Side streams (`runtime/batch_streams.feature`; all `@ljos-only`)

A thread's side stream (ARCHITECTURE.md 3.3) fed from the step and handled as the UI thread handles
it, one turn a step. The streams of a scenario share one wake, which counts how often it fired.
Items are text; an item `key=value` is coalesced by its key, any other by all of it.

| Step | Meaning |
|---|---|
| `Given a stream "name" of N items that keeps the newest per key` / `refuses the newest when full` / `evicts the oldest when full` | a stream of that capacity and policy |
| `When N items are sent to the stream "name"` | the items `1` to `N` |
| `When the stream "name" is sent "a, b=1, c"` | those items, in order; one the stream refuses is counted by it |
| `When the UI thread handles the stream "name"` | one turn with everything it holds |
| `When the UI thread handles at most N items of the stream "name"` | one turn under a budget of N items |
| `Then the UI thread was woken N time(s)` | by the scenario's streams, so far |
| `Then the stream "name" was handled in N turn(s)` (also `… of N items`) | the turns its handler ran, and the items they took in all |
| `Then the stream "name" handed over "a, b"` | every item its handler was given, in order |
| `Then the stream "name" holds N items` | queued, not handled yet |

### A phone (`mobile/`; `@android`, `@ios`)

What the user and the system do to an application on a phone, which owns its screen
(ARCHITECTURE.md 10.2). Only a phone's runner does them; anywhere else they are not implemented.

The phone's runner is `mise run features:android [path…]` (default `features/mobile`), with one
phone or emulator on adb (`ANDROID_SERIAL` picks one of several). It installs one application,
`examples/android_scenarios`, once, and starts it anew for each scenario with the scenario's files
in the application's own directory, so a scenario takes no build; the steps ask the application's
inspector over adb. It provides `@android`; a scenario that also names `@headless` runs headless.
Every adb call the runner makes has a deadline: one that doesn't end in it is stopped, and its step
fails as `adb -s <serial> (<command>) didn't end in N s`, before the scenario's own deadline. A read
made only to say what a failure saw (what is in front, the words on the screen) is given less, and
says its own failure after the one it describes rather than hide it.
The pointer, keys, the platform's clipboard and pictures are not yet driven on the phone, so their
steps are pending there. The accessibility steps read the tree the system's services read
(TalkBack's), as UI Automator dumps it: a node's role is the one whose Android class it has (a
`ToggleButton` is read as a "switch"), its name its description, else its text, and its value its
text when it has a description; the actions of an assistive technology are not driven there. A secret goes through the application's own store: the scenario
application makes a `ScenarioSecrets` over `ljos_secrets` and puts it in the root's scope as
`scenarioSecrets`, and the runner calls it there through the inspector's scripts.

| Step | Meaning |
|---|---|
| `When the user goes to the home screen` / `When the user opens the application again` | the application leaves the screen and comes back, from its icon or the recent applications |
| `When the user turns the phone to landscape` / `… to portrait` | a quarter turn, or back |
| `When the user presses Back` | the system's Back, as a button or a swipe |
| `When the system ends the application's screen` | as a system short of memory ends a hidden application's screen and keeps the application (Android's activity destroyed, its process kept). On Android the runner turns on "Don't keep activities" in the Settings application for it and off again after; the developer options it is under stay on, since turning them off turns adb off |
| `Then the application is in front` / `Then the application is in the background` | which one the user sees |
| `Then the application is no longer running` | its process has ended, so the next start is a new process with a new application |
| `Then the system has not found the application unresponsive` | no "not responding" since the scenario started |
| `Then the application ended without aborting` | the system logged no abort of the application's process since the scenario started: no call into Java its checks refused (CheckJNI, on in a debug build), no misuse the C library caught (`FORTIFY:`), no fatal signal |
| `When the system is short of memory` | as Android's `onTrimMemory` (`adb shell am send-trim-memory`) or an iOS memory warning |
| `Then the application gave back memory it can rebuild` | the application said it freed bytes of what it draws again (glyph atlas, textures, decoded pictures); its objects and values stay |
| `When the system ends the application's process` | as a system short of memory ends a hidden application's process; `When the user opens the application again` then starts a new one |
| `When the application keeps the secret "s" as "k" of "svc"` / `When the application removes the secret "k" of "svc"` | the application keeps a secret in the system's store of secrets (`ljos_secrets`), or removes it |
| `Then the application reads the secret "s" as "k" of "svc"` / `Then the application reads no secret as "k" of "svc"` | what the application reads back from that store |
| `Then the property "p" of "o" is a directory of the application's own` | the property is the path of a directory the system keeps for the application alone (on Android, below its data directory) |
| `Then no file of the application holds "s"` | no file in the application's own directories holds the text as it is: a secret is kept encrypted |
| `Given the phone's Downloads hold the file "name" with the text "t"` / `Then the phone's Downloads hold the file "name"` | a file in the phone's shared Downloads, which the system's document picker offers (`adb push` to `/sdcard/Download`), put there, or found there; the runner replaces no file of the phone's and removes what the scenario put or saved there |
| `Given the inspector of the application on the phone is connected over adb` | the application on the phone serves its inspector (`ljos android run --mcp`), and the computer reaches it as `ljos android connect` does: a port forwarded over adb and the token read with `run-as`; the inspector steps then ask it |
| `When the developer connects to the inspector of the application started anew` | the application is started anew, so that its inspector listens at another port on the phone, and the computer connects to it again as `ljos android connect` does, with the token file of the connect before |
| `Then the port forwarded to the inspector before is forwarded no more` | adb holds no forward from the port of this computer that the connect before forwarded: `ljos android connect` removed it, as the inspector it led to is gone |

On a phone the dialog steps (`the system shows a "kind" dialog titled "title"`, `the user chooses "path" in the system dialog`, `the user dismisses the system dialog`) are the system's document picker, read from the screen and tapped: a file or folder is chosen by the name the picker shows in the Downloads, a save keeps the name the application suggested, and the picker shows no title. The phone's language is English: the picker's roots are found by its words.

On a phone the permission steps (`the system asks the user before it grants a permission`, `the system asks the user for the "name" permission`, `the user grants the "name" permission`, `the user denies the "name" permission`) are the system's own question, read from the screen and tapped; the permission is known by the question's English words, and "no permission" means none came within 5 s. Each scenario starts with the application never asked: the runner takes back what `examples/android_scenarios` declares (the camera, the microphone and notifications), clears what the user decided for good, and forgets what the application asked. The badge's starting count is written to the application's `files/badge`, which `examples/android_scenarios` reads as it starts, and what the system shows is read from `dumpsys notification`.

The system's Back, as the application's `Back` handlers get it. These are Ljós's own (no Qt
type takes Back), so Ljós runs them anywhere; they take no phone.

| Step | Meaning |
|---|---|
| `When the user presses the system's Back` | a Back with no swipe before it: a key or a button |
| `When the user starts the back swipe` / `When the user's back swipe has come <f> of the way` | a swipe from the edge, as the system previews it (`<f>` from 0 to 1) |
| `When the user cancels the back swipe` / `When the user completes the back swipe` | the swipe let go short, or let go to go back |
| `Then the application took Back` / `Then the application left Back to the system` | whether a handler took the last step, or none was there for it |
| `When the application is opened at the link "<url>"` | the system opens the application at a link, as a desktop entry's scheme or an app link does |
| `Then the application took the link` / `Then the application left the link to the system` / `Then the application left the link waiting for a router` | the application's own code or a router took the last link, none takes it, or the application has no router yet and the first one made decides |
| `Given the application's own code takes the links of the scheme "<scheme>"` | the code that starts the application (Rust) takes the links of that scheme before any router sees them |
| `Then the application's own code got the links "<a>, <b>"` / `Then the application's own code got no link` | the links the application's own code took, oldest first, or none |

### Planned (backlog scenarios may use them; not built yet)

`When the agent clicks the reference of the "role" named "name"` · `When the object "o" is destroyed` ·
`Then the signal "s" of "o" has fired once`.
`Then the shaken pack carries the style "s"` · `Then the shaken pack carries no style besides "s"`
(`tooling/tree-shaking.feature`, docs/research/14-tree-shaking.md).
`Given memory is counted with the runtime's allocations apart from the app's` ·
`Then the runtime's high-water mark is at most N bytes` · `Then the app's high-water mark is reported` ·
`Given the example "e" is flashed to the board` · `When the board starts` ·
`When the board's screen is touched at x,y` · `When the board's button is pressed` ·
`When N seconds pass with no input` · `Then the board's log mentions "t"`
(`tooling/small-devices.feature`, docs/research/16-small-devices.md).

## Adding a backend operation

Steps call the `Backend` trait in `crates/ljos_bdd/src/backend/mod.rs`; they never see egui or kittest
types. The Qt oracle (`backend/qt.rs`) replays the scenario's operations in a generated QML driver run
by `qml6` for every question a step asks (about 0.1–0.3 s each), so keep `@qt-parity` scenarios short.
It cannot observe animation midpoints, default accessible names or text pixels; such scenarios are
`@ljos-only` or `@qt-diverges`.

A scenario that presses keys or clicks runs `qml6` on Qt's `vnc` platform, the one that takes input.
That server has no password and listens on every interface, so the run gets a private network
namespace and a relay to a unix socket. This needs Linux with `unshare`, `ip` and `socat`, and
unprivileged user namespaces. Elsewhere such a scenario fails with a message that says so;
`LJOS_BDD_OPEN_VNC=1` runs the server on an open port of the host instead.

A pointer that is pressed, moved and released in steps of its own is sent to Qt one event a step, in
real time. Qt measures how fast a drag was going when it was let go, so a scenario that does not mean
a flick lets time pass before the release (`And 500 milliseconds pass`). The input channel has no
wheel: wheel steps are `@ljos-only`.

## External suites and the gallery

Two checks sit beside the ledger. Neither adds scenarios to `features/`.

**External acceptance suites** (ARCHITECTURE.md 18.4) run somebody else's Gherkin features, read in
place from their repository, on the Ljós backend. Ljós keeps `acceptance/<suite>/PIN` (which revision),
`features.globs` (which files), `RATCHET` (which scenarios must pass) and `steps/` (an adapter crate
that maps the suite's own step wording onto `Backend`). `mise run features:acceptance <suite>` fails
when a held scenario fails; `--raise` adds what passes now and never lowers. Scenarios tagged
`@backlog-ljos` are skipped and counted. The layout, the file formats and how to add a suite are in
`acceptance/README.md`; `acceptance/example/` is a small working suite.

**The qtdoc gallery** (18.1, 18.6) renders the examples listed in `corpus/examples.json` on Ljós
(R backend, no window) and on `qml6` (offscreen), scores each pair with `qml-compare` (`pixels` and
`content`) and holds `corpus/expected.json`. `mise run gallery:reference` takes the Qt pictures
(local only, never committed); `mise run gallery [--raise]` renders, scores and reports. See
`corpus/README.md`.
