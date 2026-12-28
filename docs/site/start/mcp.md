---
title: MCP Servers for Agents
description: Connect coding agents to Ljós with the authoring MCP server (ljos mcp) and the live application inspector (ljos run --mcp and ljos attach).
section: start
order: 8
---

# MCP Servers for Agents

This page explains how to connect coding agents to Ljós's two Model Context Protocol (MCP) servers: the authoring server (`ljos mcp`) for static checking, formatting and project queries, and the live inspector (`ljos run --mcp` and `ljos attach`) for inspecting and driving a running application.

## Two servers, one model

| | Authoring server (`ljos mcp`) | Live inspector (`ljos run --mcp`) |
|---|---|---|
| **Started by** | `ljos mcp --project <dir>` | `ljos run --mcp[=<caps>] <file>` (relayed to stdio by `ljos attach`) |
| **Transport** | stdio | Streamable HTTP on `127.0.0.1:0` or a `0600` Unix socket; stdio via `ljos attach` |
| **Needs a running window** | No | Yes |
| **Default rights** | Read-only analysis | `inspect` (read-only) |

Both servers use the same addressing model as screen readers and behaviour tests: accessible roles and names, `objectName`, object `id` and snapshot references.

## The authoring server (`ljos mcp`)

Start the authoring server over standard input and output:

```sh
ljos mcp --project .
```

By default, `ljos mcp` is read-only and confined to the `--project` directory (symbolic links pointing outside the project directory are refused with `path_denied`). Grant `--caps fs` to let the agent write formatted files, apply structured edits and rename files, and `--caps run` to let it run feature scenarios:

```sh
ljos mcp --project . --caps fs,run
```

### Authoring tools

| Tool | What an agent can do | Capability needed |
|---|---|---|
| `qml_check` | Parse and compile `.ljos` and `.qml` files and `.ts` and `.lts` modules, with Ljós's syntax compiled away; returns structured diagnostics with file, line, column, severity, code and optional fixes | — |
| `qml_lint` | Run accessibility, internationalisation and design lints (`a11y-unnamed-interactive`, `motion-bounce`, `i18n-qstr-non-literal` and so on) with fix guidance | — |
| `qml_format` | Lay out `.ljos` and `.qml` files; returns a unified diff by default or writes files in place when `write: true` is passed | `fs` to write |
| `qml_edit_apply` | Make one structured edit of a `.ljos` or `.qml` file (set or remove a binding; insert, move or remove an object, named by `id` or path), leaving every other byte as written; answers the splices, or writes the file when `write: true` is passed | `fs` to write |
| `module_rename_lts` | Rename a `.ts` module that uses Ljós's syntax, such as `match`, to `.lts`, with every import that names it; answers the rename, or makes it when `write: true` is passed | `fs` to write |
| `file_rename_ljos` | Rename a `.qml` file in Ljós's API to `.ljos`, with what names it by file name (`qmldir`, `QML_FILES` and whole-string paths such as a `Loader`'s `source`); answers the rename, or makes it when `write: true` is passed | `fs` to write |
| `blocks_list` | List the project's functional blocks and their contracts (state, inputs, actions, events, slots, and the MCP tools and resources a block offers), read from `# block` qmldir comments and `ljostypes.json` without running the app | — |
| `type_lookup` | Inspect a type's properties, signals with each argument's name and type, methods, enums, base chain, default property and attached types, and the methods no type lists: `toString` and the others JavaScript gives everything, and `destroy` on QML objects (a value such as `font` has none), including types in the project's `ljostypes.json` | — |
| `api_status` | Check the support status of `Module.Type[.member]` (`supported`, `partial`, `dropped` or `unsupported`), with the reason and proving `@api-` scenario | — |
| `docs_search` | Search Ljós documentation and ledger notes (links out go only to published documentation, never source code) | — |
| `binding_tier_explain` | Show which tier a binding expression runs in (`0` for property paths, `1` for the binding VM, or `JS` for JavaScript), why, and how to rewrite it for a cheaper tier | — |
| `design_palette`, `design_contrast`, `design_motion`, `design_rules` | Generate a colour palette from a seed, measure contrast ratios, get motion durations/curves and read design rule limits | — |
| `features_list` / `features_run` | List Gherkin scenarios by tag or path, or start a background run job | `run` to execute |
| `run_status` / `run_cancel` | Poll or cancel a background run started by `features_run` | — |
| `project_info` | Return the Ljós version, available modules, ledger summary and granted capabilities | — |

The authoring server also exposes resources (`ljos://types/{module}/{type}`, `ljos://ledger[/{module}/{type}]`, `ljos://docs/{path}`, `ljos://features/{path}`, `ljos://features/steps`, `ljos://lints`, `ljos://project/qml-files`) and workflow prompts (`write-component`, `write-ljos-dialect`, `port-from-qtquick`, `add-accessibility`, `design-review`, `localise`, `write-feature`, `test-app`, `embed-in-rust`).

### Skills

The same workflows ship as [Agent Skills](https://agentskills.io) in the repository's `skills/` directory, one directory per skill, so that an agent picks one by what you ask for instead of you naming a prompt:

| Skill | Prompt |
|---|---|
| `writing-qml-components` | `write-component` |
| `writing-ljos-dialect` | `write-ljos-dialect` |
| `porting-from-qt-quick` | `port-from-qtquick` |
| `adding-accessibility` | `add-accessibility` |
| `reviewing-qml-design` | `design-review` |
| `localising-qml` | `localise` |
| `writing-scenarios` | `write-feature` |
| `testing-qml-apps` | `test-app` |
| `embedding-qml-in-rust` | `embed-in-rust` |
| `building-ljos-apps` | none |

`building-ljos-apps` has no prompt. It is about cargo and the build of a Rust program on Ljós: one target directory with room, fewer test programs, and linking programs to Ljós's shared runtime (`ljos_dylib`). None of the authoring server's tools takes part in that, so the skill needs only Rust and Cargo. Every other skill calls the authoring server's tools, so it needs the `ljos` command on `PATH` and the server connected under the name `ljos`. To install the skills for Claude Code in one project, copy the directories into the project's `.claude/skills/`:

```sh
mkdir -p .claude/skills
for skill in <ljos-ui>/skills/*/SKILL.md; do cp -r "$(dirname "$skill")" .claude/skills/; done
```

Copy them into `~/.claude/skills/` instead to have them in every project. Other agents that read Agent Skills take the same directories; see where your agent looks for them.

## The live inspector (`ljos run --mcp` and `ljos attach`)

Start your application with `--mcp` to enable the live inspector:

```sh
ljos run --mcp=inspect,input,mutate,eval Main.ljos
```

Passing `--mcp` with no value enables `inspect` only, where every offered tool is read-only. Each capability unlocks a group of actions:

- `inspect`: Read application status, accessibility snapshots, object trees, properties and their bindings, screenshots, logs, metrics, processes, mailboxes, models, traces, wakes, routes and design audits.
- `input`: Synthesise clicks, typing, key presses, scrolling, touch gestures, window resizing, appearance changes, navigation (`app_navigate`) and virtual clock advances (`app_advance`, on hosts with a virtual clock).
- `mutate`: Set property values, edit writable model cells, invoke methods or signals, trigger a hot reload (`app_reload`), and import a module from another directory (`app_alias`).
- `eval`: Run JavaScript expressions in the context of an object (`app_eval`) or bind a property to a live JavaScript expression (`app_set_property` with `binding`).
- `app`: Call the tools and read the resources the application offers itself with `Ljos.Mcp` (see [below](#your-applications-own-tools-ljosmcp)). It is the one capability that may be granted without `inspect`.

When the application starts, it binds a loopback HTTP listener (or a Unix socket with `--mcp-socket <PATH>`) and writes the address and a bearer token to `target/ljos/mcp-<pid>.json` (mode `0600`). Only local clients that present this bearer token are answered; requests without the current token receive HTTP `401`.

### Running with no window (`--headless`)

`ljos run --headless` runs the application with no window and needs no display, so an agent can drive it on a server, in a container or in CI:

```sh
ljos run Main.ljos --headless --watch --mcp=inspect,input,mutate,eval
```

The root is laid out at `--size WxH`, or else at its own size, and every inspector tool works as it does on a window: `app_screenshot` returns the scene's picture, input acts on the scene, `app_resize` sets the size of the next picture, and `--watch` applies saves and keeps the application's state. Timers and animations run on the real clock, and the process sleeps when nothing is due. The inspector line is written to standard error as usual. There is no system clipboard, file dialog, URL opener or screen reader, and a `Window` is an item of the scene, not a platform window. A run with neither `--mcp` nor `--watch` lasts until the application calls `App.quit()`.

### Connecting an stdio MCP client with `ljos attach`

Most coding agents start MCP servers as stdio subprocesses. Point your agent's MCP configuration at `ljos attach`:

```sh
ljos attach .
```

`ljos attach` finds the newest `target/ljos/mcp-<pid>.json` under the directory, relays JSON-RPC messages over stdio to the running application, and re-reads the token file on every message so it automatically follows the application across restarts.

### Live inspector tools

| Tool | What an agent can do | Capability |
|---|---|---|
| `app_status` | Read windows (`windows[0].active` says whether it has the keyboard), size, scale, appearance, focus, clock kind (`real` or `virtual`), active animations, painter backend, startup timings, reload state with the compiler's warnings and granted capabilities | `inspect` |
| `app_snapshot` | Get an indented accessibility-tree outline with short refs (`[e3]`), `id=` and `obj=` labels, virtual list windows and optional `pointer: true` lines for items with a `PointerArea` or `Tap` that have no accessible role | `inspect` |
| `app_find` | Search for nodes by `role`, `name` (exact, substring or regex), `objectName`, `text` or state | `inspect` |
| `app_inspect` | Inspect one object in depth: type chain, source location, properties with provenance (`assigned`, `bound` at tier `0`/`1`/`JS`, `animated`, `host`, `default`), geometry, window singletons, and binding `dependencies` or `bindings` | `inspect` |
| `app_set_property` | Write a property, set a live `binding` expression (with `eval`), cover an existing binding with `keep_binding`, `revert` a devtools edit, or write a cell of a model with `row`; `app_inspect` reads properties | `mutate` (+ `eval` for `binding`) |
| `app_invoke` | Emit a signal or call a method on an object (defined in `.ljos`/`.qml` or Rust) | `mutate` |
| `app_click`, `app_type`, `app_press`, `app_scroll`, `app_touch` | Send pointer, keyboard, wheel and touch input through the scene's real input router and focus tree; returns a snapshot delta after the next frame. `app_click` takes an item (`target`, its centre) or a point of the window (`at: [x, y]` in logical pixels). `app_press` and `app_type` are refused with `not_actionable`, before any click, while the window does not have the keyboard | `input` |
| `app_advance` | Move the virtual clock by `ms` (at most 60000), firing the timers and animation frames it passes in order; only for an application on a virtual clock, such as a test | `input` |
| `app_batch` | Run a sequence of tool steps in one call, stopping at the first error and returning one combined outline delta at the end | per step |
| `app_screenshot` | Render the window or a specific node to a PNG (up to 1280 px) using the R backend, even when the window is occluded or headless | `inspect` |
| `app_resize` / `app_set_appearance` | Resize the window or switch between light/dark appearance, high contrast, reduced motion and font scale | `input` |
| `app_reload` | Force a recompile and hot reload; returns the outcome, the compiler's error when it failed and its warnings on what runs | `mutate` |
| `app_alias` | Import a module from another directory inside the project (`{module, dir}`), or go back to its own (`dir: null`), reloading and keeping state; returns the reload `generation` | `mutate` |
| `app_logs` / `app_metrics` | Read console logs, JS errors with file and line, frame and paint timings, and memory breakdowns (`memory: {}`, `owners`, `mappings`) | `inspect` |
| `app_processes` | List threads, running `Timer`s (`kind: "timer"`), animations, workers (`kind: "worker"`), supervisors (`kind: "supervisor"`), recent faults (`kind: "fault"`), scheduled UI wakers (`kind: "waker"`) and bounded mailboxes, the `UiInbox`es and side streams (`kind: "mailbox"`) | `inspect` |
| `app_objects` | Walk every object below a root with `@handle`, type and approximate bytes; list `models` or read rows of a `model`; list loaded `components` and their instances; or `mark` live objects and check `since_mark` to find leaks after an undone action | `inspect` |
| `app_trace` | Record a bounded ring of an object's emitted signals, property changes, destruction and (with `bindings: true`) binding evaluations with their cause, cost and whether the value changed | `inspect` |
| `app_frames` | Record up to 600 frames, UI thread `wakes` (or inspect `last_input` / a single `wake` in order), profile hot `bindings` and binding loops, hint where `script` time costs and what is cheaper, sample component `growth`, or `export` a Chrome/Perfetto trace file to `~/.local/state/<app>/traces/` | `inspect` |
| `app_audit` | Run the live design and accessibility audit across the rendered scene (optionally testing across a matrix such as `font-scale=2` or with `act: true` under `input`) | `inspect` (`input` for `act`) |
| `app_modules` | List the shared runtime a program built with `--dylib` runs on and each module library it has loaded, first loaded first: its modules, its file from the set's root, its build's set id, its load time in ms (open, check and register apart) and, on Linux, its resident and proportional size; and each library it could still load, with its modules, the types it adds to others and its file. `runtime` is `null` for a program linked statically | `inspect` |
| `app_watch` | Park on the server thread until `frames`, `passes`, `logs`, `reloads`, `trace`, `wakes`, `models` or `rests` advance past `since`, or with `until_rest` until `rest.at_rest` says the picture stopped moving, waking nothing in the application. `rest.stale` says the last rest is from before a reload or input a tool sent, whose picture the window does not show yet | `inspect` |
| `app_routes` | Read each `Router`: its location, the route it shows, its params and search, whether it is loading, the error of its last navigation, its history and every route it has | `inspect` |
| `app_navigate` | Send a `Router` to a location (`/users/3?tab=posts`) or a link from outside (`demo://users/3`), through its guards and loaders into its history, as a click on a link does | `input` |
| `app_eval` | Evaluate JavaScript in the context of a target object (with access to `pragma Singleton` and native singletons) under a time deadline and 64 KB output cap | `eval` |

### Addressing targets

Every tool that takes a `target` accepts:

- **Snapshot refs** (`e3` or `ref=e3`): Short identifiers from the latest `app_snapshot`. If the object was destroyed, the tool returns `stale_ref`.
- **Playwright-style locators**: Durable across hot reloads, such as `role=button[name="Delete"]`, `text=Save`, `#objectName` (which also matches an object's `id` when no object has that `objectName`, such as `#app` on the root window), chained with `>>`, `nth=` (`nth=-1` is the last, except after `at=`, which counts from the topmost) and `name~=regex`.
- **Object handles** (`@12.3`): Generation-tagged handles returned by `app_objects`, `app_inspect` and `app_processes` that name any object, including non-visual `Timer`s, models and animations.

### Secret redaction

Fields with a hidden echo mode (such as `TextInput { echoMode: TextInput.Password }`) have their `text`, `displayText`, `selectedText` and `preeditText` masked as `<redacted>` automatically. If that secret string appears inside another property, an `objectName`, an object `id`, a window title, a log line, a fault, a compiler warning or a script return value, the inspector masks it there too, and paints over the item's bounds in `app_screenshot`. The inspector remembers at most 1024 secrets, so it can forget old ones. A compiler warning it has already sent stays masked. Once it has forgotten a secret that a warning quoted, it withholds any warning it has not sent before and counts it in `warnings_omitted`. Starting `ljos run` with `--mcp-redact` masks all editable text fields and disables `app_eval` and script invocation completely.

## Your application's own tools (`Ljos.Mcp`)

The inspector's tools work on any application. An application can also say, in its own terms, what an agent may do with it: an `McpTool` is a tool and an `McpResource` a resource, served beside the inspector's tools when the application is started with the `app` capability.

```ljos
import Ljos.Mcp
import Ljos.Ui

Item {
    id: root
    property string title: "Untitled"

    McpTool {
        name: "rename"
        description: "Gives the document a new title."
        call: (args: { title: string; note?: string }): { title: string; length: number } => {
            root.title = args.title
            return { title: root.title, length: root.title.length }
        }
    }

    McpResource {
        uri: "document://title"
        name: "title"
        description: "The document's title."
        read: (): string => root.title
    }
}
```

```sh
ljos run --mcp=app Main.ljos
```

- **The types are the schemas.** The type of `call`'s argument becomes the tool's `inputSchema` and the type it returns becomes its `outputSchema`, as JSON Schema: a record lists its fields, with the optional ones left out of `required` and no others allowed, and a union of strings is an `enum`. A tool that returns something other than an object (a `boolean`, a `string`) answers `{ "value": … }`; one that returns an object, or one of several records, answers with it as it is. Write `inputSchema` or `outputSchema` as JSON text to give your own.
- **Arguments are checked first.** A call whose arguments do not fit the `inputSchema` is refused with `invalid_argument`, naming where and what was wanted, and the application is never asked.
- **The call runs on the UI thread,** as every inspector tool does. A `call` that returns a promise is answered when it settles. A throw, a rejection or an answer that does not fit the `outputSchema` is refused with the error code app_faulted.
- **A tool lives as long as its object.** One made by a `Loader` is offered while it is loaded; the list is published on the application's next step. A client that stays connected (one in the same process, or on stdio) is sent `notifications/tools/list_changed` and lists the tools again; one that asks over HTTP or through `ljos attach` lists them again itself to see the change.
- **A block brings its tools.** A [block](./your-own-shell.md#make-your-own-blocks) whose file declares an `McpTool` or `McpResource` offers it wherever a shell makes the block, and `blocks_list` lists it in the block's contract (`tools` with what each `takes` and `gives`, and `resources`), so an agent knows what a shell brings before it runs. Give the name and URI as plain strings: one computed while the app runs cannot be listed, and `blocks_list` reports it in `errors`.
- **Off unless granted.** Without `app` the application's tools are not listed, and calling one or reading one of its resources is refused with `capability_denied`. `--mcp=app` serves the application's tools alone; `--mcp=inspect,app` serves the inspector's tools first, then the application's by name. An application's tool never replaces one of the inspector's.
- **A tool that asks runs only once its person says yes.** Give a tool that sends, deletes or spends `asks: true`, and give the application one `McpConsent`. Its `ask` is given the request (`id`, `tool`, `arguments`, and `client`, the name the agent gave itself, left out when it gave none) and gives `true` to allow the call, at once or as a promise, so it can open a dialog and wait. Anything else, a throw among it, refuses the call with `consent_denied`, and nothing runs. A call nobody answers within the consent's `timeout` (milliseconds, 60000 unless you say, at most 600000) is refused too, and the consent hears `withdrawn(id)` so the dialog can close; an answer given after that does nothing, and the consent hears `withdrawn(id)` for it as well. A yes runs only the tool the person was asked about, as it was then: if a `Loader` swaps it for another of the same name while they decide, or the application gives it another `call`, `name`, `description`, schema or `asks` (even if it changes back), the call is refused with `consent_denied`, and the agent calls again so the person is asked about it as it is now. A consent whose `timeout` changed since the tools were listed is not asked until the agent lists them again. `tools/list` gives each of the application's tools that timeout as `_meta["dev.ljos/consent_ms"]` (`0` for one that does not ask), so a client waits that much longer for its calls; `ljos attach` lists the tools itself before it relays a call of any of them, as the application may make one ask while it runs. An application with no `McpConsent`, or with more than one, refuses every tool that asks. `app` is still needed first: the person decides about one call, not who may connect. An agent that could answer the dialog itself is never asked about: one granted anything beyond `app` and `inspect` (`input`, `mutate`, `eval`, `fs`, `run`) is refused every tool that asks, so serve those tools with `--mcp=app` or `--mcp=inspect,app`. The arguments are checked again right before the tool runs, so a tool whose `inputSchema` changed while its person decided does not run with arguments it no longer takes.

The dialog waits in a promise whose answer a script module holds until a button gives it:

```ts file=consent.ts group=consent
// The person's answer to the request on show, once the dialog has one.
let answer: ((yes: boolean) => void) | undefined
export function asked(): Promise<boolean> {
    answered(false)
    return new Promise<boolean>((resolve) => { answer = resolve })
}
export function answered(yes: boolean): void {
    if (answer !== undefined) {
        answer(yes)
        answer = undefined
    }
}
```

```ljos group=consent
import Ljos.Mcp
import Ljos.Ui
import Ljos.Core
import Ljos.Controls
import "consent.ts" as Consent

Item {
    id: root
    width: 320
    height: 200
    property string title: "Report"
    property int sent: 0

    Text {
        color: palette.windowText
        text: t`Sent ${root.sent} times`
    }

    McpTool {
        name: "send"
        asks: true
        description: "Sends the document to its reviewers."
        call: (args: {}): boolean => {
            root.sent += 1
            return true
        }
    }

    McpConsent {
        ask: (request: { tool: string; client?: string }): Promise<boolean> => {
            confirm.title = t`${request.client ?? "An agent"} wants to ${request.tool} ${root.title}`
            confirm.open()
            return Consent.asked()
        }
        onWithdrawn: confirm.close()
    }

    Dialog {
        id: confirm
        modal: true
        standardButtons: Dialog.Ok | Dialog.Cancel
        onAccepted: Consent.answered(true)
        onClosed: Consent.answered(false)
    }
}
```

## See also

- [Command-line reference](./cli.md)
- [Observer](./observe.md)
- [Hot reload](./hot-reload.md)
- [Testing](./testing.md)
