---
name: writing-ljos-dialect
description: "Writes QML and TypeScript in Ljós's own dialect rather than in Qt's habits: Ljos.* imports, match and is in place of if chains and switch, exhaustive matches over typed unions, typed TypeScript modules with decoders, t`` messages in place of qsTr, the pipe and using. Use when the user asks for Ljós QML or a script in it, such as key handling, a status shown as text or a module of logic, or to make QML idiomatic Ljós."
---

# Writing Ljós's dialect

Write what the user asks for in Ljós's own dialect, or rewrite the QML they point to into it.

## Requires

- The `ljos` command on `PATH` (Install Ljós in the Ljós documentation).
- Its authoring server connected to the agent as the MCP server `ljos`: `ljos mcp --project .`. The tools are named here as `ljos:<tool>`.

## Steps

1. Write new files in Ljós's own API, named `.ljos` (a `.qml` file is Qt's QML whatever it imports): `import Ljos.Ui`, with `Ljos.Core`, `Ljos.Layout`, `Ljos.Controls`, `Ljos.Models`, `Ljos.Design` or `Ljos.Platform` for what they hold, never `import QtQuick`. A file in Ljós's API has no `Qt` global. QML that already uses Qt's names is moved by `ljos migrate --write <dir>` in a terminal, which renames and leaves every line where it was (references/porting-from-qt.md); then take the steps below. `ljos:type_lookup` and `ljos:docs_search` say what a type has.

   What to write in place of each habit:

   | Habit | In Ljós |
   |---|---|
   | `import QtQuick` | `import Ljos.Ui` |
   | `Qt.callLater(f)`, `Qt.rgba(r, g, b, a)` | `later(f)`, `rgba(r, g, b, a)` |
   | `qsTr("Open")` | `` t`Open` `` |
   | `qsTr("%1 of %2").arg(a).arg(b)` | `` t`${a} of ${b}` `` |
   | `count + " files"` | `plural(count, { one: "# file", other: "# files" })` |
   | `Qt.Key_Down` | `Key.Down` |
   | `horizontalAlignment: Text.AlignHCenter` | `align: Text.AlignHCenter` |
   | an `if` / `else if` chain or a `switch` on one value | `match (value) { when …: …; }` |
   | `reply !== null && reply.status === 200` | `reply is { status: 200 }` |
   | `var`, `==`, `null`, `any`, a cast with `as` or `!` | `const` or `let`, `===`, an optional value, `unknown` with a type guard |
   | `f(g(h(x)))` | `x \|> h(%) \|> g(%) \|> f(%)` |
   | `try { … } finally { r.close() }` | `using r = open()` |
   | `WorkerScript { source: "w.mjs" }` and `WorkerScript.sendMessage` in the script | `Worker { module: "./w.lts" }`; the module exports a typed `onMessage(message)`, whose result is posted back |
   | `ShaderEffect { fragmentShader: "ripple.frag.qsb" }` with untyped properties | `import "ripple.wgsl" as Ripple`, then `Ripple { tintColor: "white" }`: the file is a type whose uniforms and textures are typed properties |
   | `ShaderEffectSource { sourceItem: card }`, `GridMesh { resolution: Qt.size(4, 2) }` | `Capture { item: card }`, `grid: size(4, 2)` |

2. Branch on one value with `match`, not with an `if` chain or a `switch`. Each arm is `when <pattern>: <expression>;`, and `default:` takes the place of a last `else`. A `match` on a number or a string needs `default:`; the checker says so (`ts-match-exhaustive`). Keys are a `match` on `event.key`, whose `default` leaves the keys it does not handle to the item's parent:

   ```qml file=Main.ljos group=keys
   import Ljos.Ui
   import Ljos.Core

   Window {
       id: window
       color: palette.window
       width: 240
       height: 120
       visible: true

       property int row: 0
       property int rows: 10

       Item {
           anchors.fill: parent
           focus: true
           Keys.onPressed: (event: KeyEvent) => match (event.key) {
               when Key.Down: window.row = Math.min(window.row + 1, window.rows - 1);
               when Key.Up: window.row = Math.max(window.row - 1, 0);
               when Key.Home: window.row = 0;
               when Key.End: window.row = window.rows - 1;
               default: event.accepted = false;
           }
       }

       Text {
           color: palette.windowText
           text: t`Row ${window.row}`
       }
   }
   ```

3. Give a value with cases a type: a union of records with a literal tag, in a TypeScript module, and a property of that type (`property Sync.Sync sync`). A `match` on it needs no `default` and must name every case, so a case added later is an Error where it is not handled, not a branch that is quietly skipped. `let` in a pattern takes a field out, and `x is <pattern>` asks one pattern in a condition and narrows `x` there. A value that comes from outside, such as `JSON.parse`, is `unknown` until a type guard says what it is.

   A `.ts` module is plain TypeScript. One that uses `match`, `is` or `|>` is a `.lts` module, and the project then has a `tsconfig.json` beside it with `{ "extends": "./.ljos/tsconfig.base.json" }`, so that editors and `tsc` read it:

   ```typescript file=sync.lts group=status
   export type Sync =
       | { readonly status: "idle" }
       | { readonly status: "saving"; readonly done: number }
       | { readonly status: "failed"; readonly reason: string }

   export const idle: Sync = { status: "idle" }

   export function progress(sync: Sync): number {
       return match (sync) {
           when { status: "idle" }: 0;
           when { status: "saving", let done }: done;
           when { status: "failed" }: 0;
       }
   }
   ```

   ```typescript file=reply.ts group=status
   export interface Reply { readonly status: number; readonly body: string }

   export function isReply(v: unknown): v is Reply {
       return typeof v === "object" && v !== null
           && "status" in v && typeof v.status === "number"
           && "body" in v && typeof v.body === "string"
   }

   export function decode(text: string): Reply | undefined {
       const value: unknown = JSON.parse(text)
       return isReply(value) ? value : undefined
   }
   ```

   ```json file=tsconfig.json group=status
   { "extends": "./.ljos/tsconfig.base.json" }
   ```

   ```qml file=Main.ljos group=status
   import Ljos.Ui
   import Ljos.Core
   import "sync.lts" as Sync
   import "reply.ts" as Reply

   Window {
       id: window
       color: palette.window
       width: 240
       height: 120
       visible: true

       property Sync.Sync sync: Sync.idle
       property int files: 3
       property string body: ""

       function received(text: string): void {
           const reply = Reply.decode(text)
           if (reply is { status: 200, let body }) {
               window.body = body
           }
       }

       Text {
           color: palette.windowText
           align: Text.AlignHCenter
           text: match (window.sync) {
               when { status: "idle" }: plural(window.files, { one: "# file", other: "# files" });
               when { status: "saving", let done }: t`Saving… ${done} %`;
               when { status: "failed", let reason }: t`Could not save: ${reason}`;
           }
       }

       Component.onCompleted: later(() => received("{\"status\": 200, \"body\": \"hi\"}"))
   }
   ```

4. Every text a user reads is a message: `` t`…` `` with each value in it by name, `plural`, `select` and `selectOrdinal` for counts and choices, never a text joined to a value with `+` (`i18n-concat`). `qsTr` in a file in Ljós's API is an Error (`qt-tr`). references/localisation.md says how catalogues are written.

5. A step after a step is a pipe: `|>` gives the value on its left to the expression on its right as `%`. What must be let go when a scope ends is held with `using`, which calls its `[Symbol.dispose]` however the scope is left:

   ```typescript file=batch.ts group=pipe
   export interface Batch { readonly [Symbol.dispose]: () => void; add(line: string): void }

   export function write(lines: readonly string[], open: () => Batch): number {
       using batch = open()
       for (const line of lines) {
           batch.add(line)
       }
       return lines.length
   }
   ```

   ```qml file=Main.ljos group=pipe
   import Ljos.Ui
   import Ljos.Core
   import "batch.ts" as Batch

   Window {
       id: window
       color: palette.window
       width: 240
       height: 120
       visible: true

       property real oldPrice: 80
       property real newPrice: 60

       readonly property real discount: (oldPrice - newPrice) / oldPrice * 100
           |> Math.max(%, 0)
           |> Math.round(%)

       Text {
           color: palette.windowText
           text: t`${window.discount} % off`
       }
   }
   ```

6. What is not in the dialect: classes, `this`, decorators, and TypeScript's `enum` and `namespace`. A set of names is a union of string literals; what belongs together is a module of functions over records; a table of keys to actions can be data, a `Map` from key codes to functions. Every form here is TC39's or TypeScript's as written; references/match.md and references/javascript.md have the rest.

7. `ljos:qml_format`, `ljos:qml_check` and `ljos:qml_lint` on every file you wrote, and `ljos check --tsc <dir>` in a terminal, which asks TypeScript too: `deno` on the `PATH`, or the `tsc` that `LJOS_TSC` names. With neither it prints `SKIPPED: no tsc` and TypeScript has checked nothing, so say that it is left to do. Take each `ts-` finding's fix: they are the rules above.
8. Then check, and repeat until none of these reports an Error:
   - `ljos check <dir>` in a terminal: the compiler and the static lints, for every file in the directory.
   - `ljos:qml_lint` on every file you touched.
   - `ljos audit <file.qml>` in a terminal, on the file that opens the window (on an application started with `ljos run --mcp`, the inspector's tool app_audit with `matrix` set to `full`). It draws the scene in light and dark, at high contrast, at 200 % text and in the small window, and finds what the lint cannot see: a target too small to press, a control off the window or covered, text cut off, contrast over what is behind it.

   Fix every Error. Fix every Warning, or keep it with `// ljos-allow(<code>): <reason>` where the finding is. The work is not done while any of the three reports an Error.

A tool error with the code `unavailable`, or one that says a capability is not granted, means that check did not happen: say so in your answer, do not call the work checked.
