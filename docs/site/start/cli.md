---
title: Command-Line Reference
description: Reference for every subcommand and option of the ljos command-line tool.
section: start
order: 5
---

# Command-Line Reference

This page describes every subcommand of the `ljos` command-line tool, what it is for, its main options and how to invoke it.

```sh
ljos <COMMAND>
```

## `ljos new`

Starts an application: makes a directory with one that runs, passes its test and builds into a program as it is.

```sh
ljos new [OPTIONS] <DIR>
```

The last part of `<DIR>` names the application. The directory is made with those above it; one that is there already must be empty, and `.` is the one you are in. `ljos new` never writes over a file.

| File | What it is |
|---|---|
| `Main.ljos` | A window with a text and a button that counts its clicks |
| `Main.test.ts` | A test that clicks the button |
| `Cargo.toml` | The application's name and version, and its settings under `[package.metadata.ljos]` |
| `.gitignore` | Leaves out `target/`, where `ljos bundle` builds |

### Important options

- `--tier <NAME>`: The machine the application is for, by size (default: `app`, a program with a window). `panel` starts one for [a screen with no window system](#a-screen-with-no-window-system). `ljos new` does not start the others (`device`, `compact` and `full`) yet, and refuses them.

### Example

```sh
ljos new counter
cd counter
ljos run --watch
```

## `ljos run`

Opens a window on a `.ljos` or `.qml` file. With `--watch`, every save to the project's `.ljos`, `.qml`, script, `qmldir`, `CMakeLists.txt` or image files is applied to the running application in place.

```sh
ljos run [OPTIONS] [FILE] [-- <ARGS>...]
```

A directory in the place of `FILE` stands for its `Main.ljos`, or else its `Main.qml`. Without `FILE`, the `Main` of the directory you are in is run, or of the one `--project` names.

Arguments placed after `--` are passed to the application in `App.arguments` (`Qt.application.arguments` in Qt's QML), with the program and entry file first. Passing `-style NAME` after `--` selects the `QtQuick.Controls` style before `QT_QUICK_CONTROLS_STYLE` and the configuration file.

### Important options

- `--project <DIR>`: Project root for module discovery (defaults to the directory of `<FILE>`).
- `--watch`: Watch the project directory and hot-reload on changes.
- `--size <WxH>`: Initial window size in logical pixels, such as `1280x800`. Without `--size`, a root item opens at its own width and height (`800` by `600` for any side left at `0`).
- `--tier <TIER>`: Run the application as this tier runs it. For `device` and `panel`, a preview: the window shows the screen the program would have, with that tier's types, 16-bit colours and glyphs, as large as `--size` or the root says (`480` by `320` without either). The mouse is a finger, the wheel a knob and Escape a button, and what the tier lacks is refused before the window opens, as `ljos check --tier` refuses it. Not with `--watch`, `--example`, `--types`, `--alias`, `--theme`, `--open`, `--allow-read`, `--allow-write`, `--compat lower`, `--fake-media-devices` or arguments after `--`. `app` and `full` run as without `--tier`; `compact` is not built yet.
- `--mcp[=<CAPS>]`: Start the live MCP inspector with a comma-separated list of capabilities (`inspect`, `input`, `mutate`, `eval`). Passing `--mcp` alone enables `inspect`. Writes the listener address and bearer token to `target/ljos/mcp-<pid>.json` (mode `0600`) and removes it on exit. The directory it goes in is made `0700`; a link, one that another user owns, or one that group or others can get into is refused.
- `--mcp-redact`: Redact all editable text fields in inspector snapshots, properties and screenshots, and refuse `app_eval`, methods and signal handlers.
- `--mcp-bind <ADDR>`: Bind the MCP HTTP listener to `<ip>:<port>` instead of `127.0.0.1:0`. Non-loopback addresses require `--mcp-insecure-lan`.
- `--mcp-socket <PATH>`: Listen on a Unix domain socket (created mode `0600`, maximum 107 bytes on Linux and 103 bytes on macOS) instead of TCP.
- `--mcp-rate <N>`: Answer a client up to `N` calls per second (1 to 1000) instead of 20. For a program that starts the application and drives it as part of its own interface. Grants no capability; the token file states the rate as `calls_per_second`.
- `--quit-with-stdin`: End the run when standard input closes. A program that starts the application as its child keeps the other end of a pipe; the system closes it when the program ends in any way, also when it is killed.
- `--outlive-parent`: Keep a `--headless` run going when the program that started it ends. Without it the run quits as on `App.quit()` when that program ends in any way, also when it is killed: nobody can see or close a run without a window that was left behind. A run started by the system's first process has no parent to follow.
- `--allow-read[=<DIR>]`: Let the application's scripts read the files under `<DIR>` with `fetch("file:///…")` (GET and HEAD). Repeatable; a bare `--allow-read` lets them read any file, and an empty `--allow-read=` is refused. Without it a script reads only the program's own files. A relative `<DIR>` is taken from the directory the run starts in.
- `--allow-write[=<DIR>]`: Let the scripts write (`PUT`) and remove (`DELETE`) the files under `<DIR>`, the same way. Writing does not grant reading.
- `--top`: Show the `top` overlay over the window with the time of the last frame by lane and by owner.
- `--example <ID>`: Look `<ID>` up in `corpus/examples.json` and use its imports.
- `--types <FILE>`: The type dump describing the project's native types, instead of `ljostypes.json` in the project directory. Not with `--example`. See [Previewing without your Rust](../rust/native-types.md#previewing-without-your-rust).

### Example

```sh
ljos run --watch --mcp=inspect,input,mutate Main.ljos -- -style Basic
```

## `ljos bundle`

Builds a directory of `.ljos` and `.qml` files into one program that needs neither `ljos` nor the files. The program carries the QML compiled, only the parts of the toolkit its QML reaches, no parser, and no JavaScript engine when nothing it carries needs it: the compiler lowers most bindings, and the build writes others, and the scripts they import, as Rust. A script that changes a variable or a record of its own needs the engine, and so does a file that writes to a variable of the script it imports. So does a write to a member of what may be a record or a value: `it.width = 3` on a parameter needs the engine until the parameter has a type (`it: Item`). A program that can be changed while it runs (`--with user-qml`, `--inspector`) has the parser and the engine, and `--js` and `--dylib` keep the engine.

```sh
ljos bundle [OPTIONS] [DIR]
```

It needs Rust (from [rustup](https://rustup.rs)) and no checkout of Ljós: the program is built with the Ljós that `ljos` itself was built from, which cargo fetches where it is not there yet. The first build compiles the toolkit, which takes minutes and some gigabytes; later ones, of any application, compile what changed. The program goes to `target/bundle/<the directory's name>` (with `--dylib`, to `bin/` of a directory of its own, `target/bundle/sets/<the directory's name>`), and the compiled toolkit is kept in your cache directory, in `ljos/bundle/` (`~/.cache/ljos/bundle/` on Linux, `~/Library/Caches/ljos/bundle/` on macOS, `%LOCALAPPDATA%\ljos\bundle\` on Windows), or in `ljos/` of the target directory your cargo settings name. Each revision of Ljós has a directory of its own there, so the first build after an update of `ljos` compiles the toolkit again. One in your cache directory that no build has used for 30 days is removed, and you can delete any of them yourself. Where your cache directory cannot be written, the compiled toolkit stays in the application's `target/ljos/`.

It says which modules and dependencies the program reaches, and which place needs the JavaScript engine, if any does. A part that an address or a type name computed while the program runs needs cannot be seen: name it with `--keep` or `--with`.

### Important options

- `--root <NAME>`: The root component, a file of the directory without `.ljos` or `.qml` (default: `Main`).
- `--dry`: Say what the QML reaches and what would be built, and build nothing. The commands it prints are for bash.
- `--report`: Say what the program weighs: its stripped size, its size under `gzip -9`, its sections and its symbols by crate, also written as `<out>.size.json`. Needs `python3`, `nm` and `strip`; Linux and Android programs only.
- `--out <FILE>`: Where the program goes.
- `--keep <PATTERN>`: A file (`pages/*.qml`) or type (`QtQuick.Canvas`) to keep whatever reaches it. Repeatable.
- `--with <PARTS>`: What else to build in, comma-separated: `media`, `pdf`, `user-qml` (the person using the program can change it), `network`, `svg` and others; `ljos bundle --help` lists them.
- `--no-gpu`: Leave out GL and wgpu, so that the processor alone draws the program: for a Linux machine with no GPU. What only a GPU draws (a `ShaderEffect`, a 3D view) is refused, its line named, and a window that can be seen through is warned of, as it is drawn over black. Without it, a program for Linux draws with GL, and on the processor where GL cannot be had; `--with wgpu` draws with wgpu there.
- `--no-x11`: Leave out X11 (Linux): the windows open on Wayland alone, and on a desktop with X11 alone the program says why it does not start.
- `--no-title-bar`: Leave out the title bar the program draws itself where the Wayland compositor draws none, as GNOME's does not (Linux). A window has a plain frame there, which moves, resizes and closes it and shows no title.
- `--shake <types|modules|none>`: How much of the toolkit is kept: the parts that register the types reached (the default), every type of each module reached, or everything.
- `--target <TRIPLE>`: Build for another machine, such as `aarch64-unknown-linux-gnu`. Needs Rust's standard library for it, a linker (the one cargo's settings name for it, or `zig` on `PATH`) and, on Linux, a sysroot with fontconfig (`PKG_CONFIG_SYSROOT_DIR`). Without it the program is for the machine cargo builds for: `CARGO_BUILD_TARGET`, or `build.target` in its settings, or this one.
- `--tier <TIER>`: What the program is built on, in place of `tier` under `[package.metadata.ljos]` in the directory's `Cargo.toml`: `app` (the default) or `panel`. See [A screen with no window system](#a-screen-with-no-window-system).
- `--dylib`: Lay out a program and the shared runtime it loads, so that several programs share one toolkit. Linux only.
- `--profile <NAME>`: Cargo's profile (default: `small`, for size). `trial` builds a program to try: it has the same parts and is about a third larger, and after a change to the application it builds in seconds, where `small` optimises the whole program again, which takes minutes. Each of the two compiles the toolkit once for itself.
- `--update-for <PROGRAM>`: Make an update of the directory's QML for an installed program instead of a program. Exits with `2` when the program would refuse it. See [Production bundles](./hot-reload.md#production-bundles).
- `--toolkit <DIR|REVISION>`: Build with another Ljós: a checkout, or a revision of the repository.

### Example

```sh
ljos bundle --report .
./target/bundle/my-app
```

### A screen with no window system

```sh
ljos new gauge --tier panel
cd gauge
ljos run --tier panel
ljos bundle --target aarch64-unknown-linux-musl
```

A program of the `panel` tier has the whole screen of a Linux machine that runs no desktop: it draws to DRM, or to a framebuffer where there is no DRM, and hears touch screens, keys and knobs. It carries its files compiled to Rust, with no JavaScript engine and no window. `ljos new` writes the tier in `Cargo.toml`, where `ljos check` and `ljos bundle` read it. `ljos run --tier panel` shows the program in a window on your own machine, as the panel draws it; without `--tier` it opens as any application does, and `--watch` works. `ljos bundle` needs no sysroot for a `--target`.

- It takes what a microcontroller takes: `Ljos.Ui`, and files that need no JavaScript engine. A line it cannot carry is refused by its place before anything is built.
- Its text is drawn from glyphs baked into it, of the styles and characters its files name. A font computed while the program runs (`font.pixelSize: base * 2`) is not among them, and the build stops there. For that, build with `ljos::build::Device` in a build script of your own and name the font with `Device::with_style`; `examples/smartwatch` in the repository does.
- It publishes no accessibility tree, so a screen reader finds nothing in it.
- A panic aborts it, which its service manager sees as a failure: have it start the program again.
- The user it runs as needs to read and write the screen's device and read `/dev/input`; on most systems those are the groups `video` and `input`.
- The options about windows, the JavaScript engine and the toolkit's parts are refused by name.

## `ljos check`

Compiles projects without opening a window and reports compiler errors, warnings, accessibility lints, internationalisation lints and design rule findings. Every diagnostic line ends with its rule code in brackets (such as `[invalid-assignment]` or `[a11y-unnamed-interactive]`). `ljos check` exits with status `1` when any error is reported and `0` otherwise (`--port` exits with `1` when a path is not a directory or the ledger cannot be read, or, with `--deny-missing`, when something is missing; `0` otherwise).

```sh
ljos check [OPTIONS] [DIRS]...
```

Without `DIRS`, the directory you are in is checked.

### Important options

- `--tree`: Treat each directory given as a tree of projects laid out as a set of examples (`group/project/...`), where every directory two levels below it is checked as a project of its own.
- `--stats`: Report tier-1 coverage and the reasons expressions fall back to tier 2 (how many bindings run in tier 0, the tier-1 binding VM or JavaScript) and the top fallback patterns.
- `--top <TOP>`: Number of fallback patterns to show with `--stats` (default: `25`).
- `--summary`: Works with `--stats` only: leave the per-file table out.
- `--lint <MODE>`: How static lint errors are reported: `error` (default) makes a lint error fail the check; `warn` reports them as warnings, for a tree of code that is not yours.
- `--quiet`: Do not print the compiler's warnings.
- `--no-lint`: Leave the static lints out (unnamed interactive items for assistive technologies, and translation calls whose text is not written out).
- `--port`: Report the types and members the project uses that Ljós does not yet support, grouped by module and ordered by frequency.
- `--json`: Emit the `--port` report as JSON.
- `--deny-missing`: Exit with status `1` if `--port` finds any unsupported or dropped APIs. Types described by the project's `ljostypes.json` or the file `--types` names, and modules below `-I DIR`, are the program's own and never missing.
- `--ledger <FILE>`: Path to `ledger/qtquick.toml` (auto-detected from the working directory by default).
- `--limit <N>`: Works with `--port`'s text report only (`--json` lists every item): list at most `<N>` missing items per module.
- `--kept <FILE>`: With `--reaches`, also write the kept set a build of the directory would carry (what `ljos update DIR --for FILE` checks an update against), compiled as the build compiles, against Ljós's own types. `--with <PARTS>` names the dependencies the program is built with besides those its QML needs (`--with markdown,monospace`), and `--sources` makes it the kept set of a program its users may change, which takes any update. The program's own binary, or the `kept.json` its build wrote, is the surer one to check against.
- `--tsc`: Give the scripts to TypeScript as well, with Ljós's syntax compiled away, and report its findings at their place in your files. Runs `deno check`, or the `tsc` that `LJOS_TSC` names. See [Editor setup](./editors.md#checking-with-typescript-itself).
- `--types <FILE>`: The type dump describing the program's native types, as `ljos run --types` reads it, for every project checked. Without it, each project's own `ljostypes.json` (in the directory checked, or with `--tree` in each project's directory) is read if it is there, and nothing is looked for anywhere else. A file that is named or found and cannot be read stops the check. Not with `--reaches`.
- `-I, --import-path <DIR>`: A directory on the program's import path, searched for the modules each project imports; the files below it are compiled but not reported.
- `--project <DIR>`: The project root, under which `.ljos/` holds the declarations of its `.lts` modules (default: the nearest directory upward with a `tsconfig.json`).
- `--reaches`: Instead of checking, print the modules a build of the one directory reaches from its root, as `reaches QtQuick, QtQuick.Controls`: the ones `ljos bundle` builds in. A `needs` line follows, as `needs network, regex` or `needs nothing`: the features of `ljos` (`collation`, `gif`, `jpeg`, `markdown`, `monospace`, `network`, `regex`, `svg`, `tiff`, `webp`, `woff`) the program needs for what it reaches, which `ljos bundle` turns on. Where a file it reaches makes what only a GPU draws, a line names the first place, as `needs the GPU: Main.ljos:4:5: View3D (and 2 more places)`: the processor alone can't draw it. Where one makes a window whose color is written to be seen through, a line names the first, as `can be seen through: Main.ljos:3:1: Window`: the processor alone draws it over black. For a build that shakes, a line follows for each picture whose address is computed with no extension written out, which keeps every picture reader, as `computed: Main.ljos:4:11 may show a picture of any format, so the build reads every one (write its extension out to read only that one)`. A picture on the network whose address names no picture format (`"https://example.com/" + name + ".php"`, or no extension at all) keeps every reader too, since the server's bytes decide the format, and its line says so without the advice: `from the network: Main.ljos:4:11 may show a picture of any format, so the build reads every one`. A type that decodes pictures of its own choosing (a `LottieAnimation`, a Quick3D `TextureData`) keeps every reader too, and its line says so without the advice, since no address names what it decodes: `decodes its own: Main.ljos:3:1 may decode a picture of any format, so the build reads every one`. Then the style the project was compiled for (`style: Basic`, or `carries every style`) and, for a build that shakes, the style files it carries. Then the files beside the sources the build leaves out because nothing it reaches names them, as `leaves out img/old.png, fonts/title.ttf` or `leaves out no files`, or `carries every file` for a build that does not shake. When it leaves any out, a line follows for each path computed with nothing of it written out, which names nothing the build can see, as `computed: Main.ljos:4:27 may name a file the build leaves out (--keep keeps it)`; a path whose written parts bound it (`"img/" + name + ".png"`) keeps what they bound (`img/*.png`). Then what it drops of the files it carries because nothing it reaches uses it: the inline components, the exports of a TypeScript module and the modules nothing reads anything of, which do not run, as `drops Main.ljos Old, logic.lts cube, unread.lts (not run)`, or `keeps every component and export` for a build that does not shake. A shaken build also drops the files' `///` descriptions: `ljos bundle --keep-docs` keeps them, and `--strip-docs` drops them from a build that does not shake. Then the catalogues in `i18n` the pack carries, with how many of each one's messages the program reaches, as `carries catalogues is (12 of 40 messages), leaves out catalogues de`, or `carries no catalogues`; a build that does not shake, or whose scripts translate a text they compute, keeps every message. Last, given `--subset-font`, what the build does to each font it names: `subsets icons.ttf (14 of 900 glyphs)`, or `keeps icons.ttf whole (it has colour glyphs)`, or `keeps every font whole` for a build that does not shake. `--root <NAME>` names the root (default: `Main`), each `--keep <PATTERN>` a file the build keeps whatever reaches it (`pages/*.ljos`, `img/*.png`), whose own reach counts too, `--shake <none|modules|types>` how it shakes (default: `types`), each `--keep-style <STYLE>` a style it carries whole, each `--locale <LOCALE>` a locale it ships (`is`, `de_AT`; default: every catalogue), and each `--subset-font <PATTERN>` a font it cuts to the glyphs the program and its catalogues write out (`fonts/icons.ttf`, `*.ttf`). A character made from its number while the program runs (`String.fromCodePoint`) keeps every such font whole, and `ljos check` warns of it where a file names a font.

### Example

```sh
ljos check --stats .
```

```text
Main.ljos:3:37: error: Invalid property assignment: unknown enumeration [invalid-assignment]
1 files, 1 errors, 0 warnings
ljos: 1 errors
```

## `ljos fmt`

Formats `.ljos` and `.qml` files and `.lts` and `.ts` modules in place to the canonical layout: one member per line, four spaces per indentation level, preserving comments. The code of a `.ljos` file and of a module is indented by how it nests and otherwise kept as written; the code of a `.qml` file is copied as written. A directory stands for all four kinds below it, leaving out `.d.ts` declarations and Qt translations. A file with a syntax error is never modified. Pass `-` to format from standard input to standard output.

```sh
ljos fmt [OPTIONS] <PATHS>...
```

### Important options

- `--check`: Do not write files; exit with status `1` if any file is not formatted.
- `--diff`: Print a unified diff of the changes without writing files.
- `--as <EXTENSION>`: What standard input is: `qml` (the default), `ljos`, `lts` or `ts`.

### Example

```sh
ljos fmt Main.ljos
```

```text
formatted Main.ljos
1 files, 1 formatted
```

## `ljos migrate`

Rewrites files written in Qt's QML into Ljós's own API (`ljos migrate [OPTIONS] <PATHS>...`). Each file it lowers whole is renamed `.ljos`, along with the imports and `qmldir` lines that name it; the edits are the same ones `ljos run --compat=lower` applies as a file loads. When a file it would rename (one it lowers whole, or one already in Ljós's API) finds `<Name>.ljos` already there, the file is left as it was and counted as kept, its `kept` line names the file in the way, and the run exits with status `2`; the files a lowered one uses are then kept as they are too, as their lines say. A component or a `.ts` module that the file names keeps its name, as nothing in the file is rewritten. A file kept for another reason is never renamed, and its line gives that reason. A `.ts` module that uses `match` or `is` is renamed `.lts`, and `tsconfig.json` is written or extended so stock TypeScript reads it. Each path may be a file or a directory (every `.qml` file below it).

A file `ljos migrate` cannot lower whole is kept as it was (it still runs as written), with a line saying why: `kept <file>:<line>:<column>: <why>`. The last line reports `N files, M lowered, K kept`. Exits with status `0` when every file was read (a kept file is not a failure), or `2` when a file could not be read or written or a file it would rename finds its `.ljos` name taken (the others are still handled) or when the program's types could not be read (then nothing is done). See [Bringing existing QML](../language/porting-from-qt.md).

### Important options

- `--write`: Write each lowered file in place. Files that use one another are written together: a file that cannot be written, or whose name cannot be changed in a file that gives it, stays as it was, and the others are lowered as they are beside a file of Qt's. When a write fails after that (the disk is full, say), no file is lowered and what the run wrote is put back, the `.ts` modules it renamed and `tsconfig.json` included. The run then exits with status `2`, and names on stderr any file that `could not be put back`: check those before you run it again. A file you save while the command runs keeps what you saved: the run then stops, puts the other files back and exits with status `2`, so run it again. Ctrl-C puts back what was written too, with status `130`. After `kill -9` or a power cut, a file named `.ljos-migrate` stays behind: run `ljos migrate --write` on the same path again, which puts the files back first. The generated `.ljos/` is written last. If only that fails, the exit status is `2` too, but the files stay lowered: fix what stderr names, then run `ljos check` on the same path, which writes `.ljos/` again. Each file keeps its permissions and its group; one whose group you cannot give a file is left as it was. Without `--write`, nothing changes and the command prints what it would do.
- `--style <NAME>`: The controls style the program starts with, which is what `import QtQuick.Controls` means; a file importing it is lowered only where that style is Basic.
- `--types <FILE>`: The program's own types, as `ljos run --types` reads them (default: `ljostypes.json` in the first path's directory).
- `--catalogue <FILE>`: Rewrite a Qt translation catalogue (`app_xx.ts`) as `xx.po` beside it.
- `-I, --import-path <DIR>`: A directory on the program's import path; a module below it is treated as the program's own.
- `--all-reasons`: Say every reason a file is kept, each on a line of its own after the first: `  and <file>:<line>:<column>: <why>`.
- `--json <FILE>`: Also write a report to `<FILE>`: for each file whether it was lowered (with its edits), kept (with every reason as `line`, `column`, `reason` and, for a file kept because another one is, that file as `cascade`) or failed (with its `error`: it could not be read, a module it imports would overwrite another file, or a write it needed failed).

### Example

A file that imports `QtTest` is a test: it stays `.qml`, and its `kept` line says so (`ljos test` runs it as written). When a file is renamed to `.ljos`, the files below the directory that the rename does not rewrite (a plugin's manifest, a build script) and that name it are listed: `<file> is named in <files>, which are not rewritten: name <Name>.ljos there`.

```sh
ljos migrate .
ljos migrate --write .
ljos migrate --all-reasons --json report.json .
```

## `ljos audit`

Loads a `.ljos` or `.qml` file without a window (`ljos audit <FILES>... [OPTIONS]`), as `ljos render` does, and runs the design audit on the scene it shows at each point of a matrix of settings. Every `.ljos` and `.qml` file in its directory and below is part of its project. Findings are grouped by rule, each at its `file:line` (one inside a component also names the lines that use the component), followed by `N error(s), N warning(s), N hint(s) at N point(s): <points>`. Given a directory or several files, it audits every file in one engine per project, prints each file's report under `<file>:`, and ends with `N file(s): N error(s), N warning(s), N hint(s)`. Exits with status `1` when any finding (of any file) is an error and `0` otherwise; warnings and hints are for a person, not a gate. See [Design guardrails](../quality/design-guardrails.md).

### Important options

- `--matrix <current|full|POINTS>`: Settings points to audit (default: `full`). `current` audits the scene as it opens; `full` adds light and dark schemes, each at normal and high contrast, text at 1.5× and 2×, and the small window at 1× and 2×. Custom points are written as `"scheme=dark contrast=high; font-scale=2 size=640x480"`.
- `--rules <LIST>`: Run only the listed rules or areas, comma separated (for example, `layout-offscreen,color`).
- `--touch`: Hold pressable controls to the size a finger needs (44 px) rather than a pointer (24 px).
- `--size <WxH>`: Window size in logical pixels; without it, uses the root's own size (`800x600` for any side left at `0`).
- `--theme <FILE>`: Read `Ljos.Design` roles from `<FILE>` instead of the nearest `theme.json`.
- `--settle <MS>`: Application time in virtual milliseconds before the audit (default: `500`).
- `--act <BOOL>`: Also focus each stop, press Escape, toggle controls and open popups, which runs the file's own handlers (default: `true`). `--act=false` skips those actions, and with them the handlers they would run; the file's startup handlers (`Component.onCompleted`) still run as it loads.
- `--max-findings <N>`: List at most `<N>` findings and end the report with `(K more not shown)`. The summary line and the exit status still count every finding, so a scene with an error exits with `1` whatever `<N>` is.
- `--json`: Emit the report as JSON, matching the object returned by the inspector's `app_audit` tool (for several files, `{"files": [{"file", "report"}]}`).
- `-I, --import-path <DIR>`: A directory on the program's import path, searched for the modules the files import.
- `--types <FILE>`: The program's own types, as `ljos run --types` reads them (default: `ljostypes.json` in each project's directory).

### Example

```sh
ljos audit Main.ljos
ljos audit Main.ljos --matrix current --rules color,focus
ljos audit Main.ljos --matrix "scheme=dark contrast=high; font-scale=2 size=640x480"
ljos audit app -I shared
```

## `ljos test`

Runs `TestCase` items in `tst_*.ljos` and `tst_*.qml` files headlessly on a virtual clock and prints the report in `qmltestrunner`'s text format. The exit status is the number of failed tests (clamped to `254`).

```sh
ljos test [OPTIONS] [PATHS]...
```

Each path may be a `tst_*.ljos` or `tst_*.qml` file or a directory (searched recursively for both in path order; defaults to `.`).

### Important options

- `--import <DIR>` (or `-import <DIR>`): Additional module import directory (may be passed more than once).
- `--filter <NAME>`: Only run tests matching `Case::function`, `Case::function:tag`, a case name or a function name.
- `--json <FILE>`: Write a structured JSON report to `<FILE>`.

### Example

```sh
ljos test tst_math.ljos
```

```text
PASS   : Math::initTestCase()
PASS   : Math::test_add()
PASS   : Math::cleanupTestCase()
Totals: 3 passed, 0 failed, 0 skipped
```

## `ljos render`

Draws a project to a PNG file headlessly without opening a window, after advancing a virtual clock by a settle duration.

```sh
ljos render [OPTIONS] --out <OUT> <DIR>
```

### Important options

- `--out <OUT>`: Output PNG path (required).
- `--entry <ENTRY>`: Entry file relative to `<DIR>`. Only its name before the extension counts, so the default finds `Main.ljos`, or `Main.qml` for a project in Qt's QML.
- `--size <WxH>`: Render size in logical pixels. Without `--size`, uses the root item's size (`800x600` for any side left at `0`).
- `--settle <MS>`: Virtual milliseconds to advance before capturing (default: `1500`).
- `--now <RFC3339>`: Pin the wall clock that JavaScript `Date` sees (for example, `2026-03-30T14:00:00Z`), which then advances with `--settle`.
- `--system-fonts`: Load host system fonts. Without this flag, only the bundled font is used so renders are deterministic across machines.
- `--network`: Allow `http:` and `https:` fetches. Without this flag, network requests fail immediately as offline.
- `--without-window-colour`: Leave a root `Window`'s own colour out, so the picture is transparent where no item paints (as Qt's `grabToImage` of the window's content item). Without this flag, the window's colour (white by default) is behind its items, as on the desktop.
- `--color-scheme <dark|light>`: Render as a system set to that colour scheme shows the program, from before its first frame, so `App.hints.colorScheme` reads it from the start. Without this flag, light, the same on every machine.
- `--platform <OS>`: Render as the program is laid out on that system: `Qt.platform.os` names it (`osx`, `windows`, `linux`, `ios`, `android`). Without this flag, the system the renderer runs on.
- `--title-bar <PX>`: A title bar drawn over the top of the window covers that many logical pixels, as on a macOS window that draws under its title bar; `SafeArea.margins.top` reads it. Without this flag, 0.
- `--example <ID>`: Look `<ID>` up in `corpus/examples.json` and use its entry, imports and size.

### Example

```sh
ljos render . --entry Main.ljos --settle 500 --now 2026-03-30T14:00:00Z --out shot.png
```

## `ljos shaders`

Compiles GLSL 440 vertex and fragment shaders referenced by `ShaderEffect` items in `.ljos` and `.qml` files (or standalone `.vert` and `.frag` files) into pre-compiled `.ljsh` files beside them, so a shipped application does not need to compile shaders at run time.

```sh
ljos shaders [OPTIONS] <PATHS>...
```

### Important options

- `--check`: Verify that an up-to-date `.ljsh` file already exists beside every shader without writing any files; exits with status `1` if any `.ljsh` is missing or stale.

### Example

```sh
ljos shaders --check .
```

## `ljos i18n`

Finds every translatable message in a directory tree and merges them into a catalogue. A `.po` (or `.pot`) catalogue gets Ljós's `` t`…` `` messages in ICU MessageFormat; a Linguist `.ts` catalogue gets Qt's `qsTr` texts. Existing translations are kept, and a translated message that left the sources is kept as obsolete.

A file that does not parse whole is named, and the command exits with a non-zero status. The messages it could read are still merged, and nothing is taken out of the catalogue or made obsolete, since a message that was not found may be in the part that did not parse. A place the catalogue lists stays too, unless its file was read whole.

```sh
ljos i18n extract --output <OUTPUT> <DIR>
```

### Important options

- `-o, --output <OUTPUT>`: The catalogue to create or bring up to date: `is.po`, `app.pot` or `app_is.ts`.
- `--language <LANGUAGE>`: The language of the translations (`is_IS`, `de`), for a new file or one that does not say. A `.po` file without one takes its name.
- `--check`: Write nothing; fail if the file's messages differ from the sources, or if a source did not parse whole.

### Example

```sh
ljos i18n extract --output i18n/is.po src/
```

## `ljos mcp`

Serves the authoring Model Context Protocol (MCP) server over standard input and output. Used by coding agents to check, lint, format and query projects without running a GUI window.

```sh
ljos mcp [OPTIONS]
```

### Important options

- `--project <PROJECT>`: Project root directory (default: `.`).
- `--caps <CAPS>`: Comma-separated capabilities to grant (`inspect`, `input`, `mutate`, `eval`, `fs`, `run`; default is `""`, which is read-only).
- `--features-runner <PROGRAM>`: Executable used by `features_run` to run Gherkin scenarios.

### Example

```sh
ljos mcp --project . --caps fs,run
```

## `ljos lsp`

Serves the language server protocol over standard input and output, for an editor: what the compiler finds in an open `.ljos` or `.qml` file, `.ts` or `.lts` module, at its place in the text, and the rename of a `.ts` module that uses Ljós's syntax to `.lts`. See [Editor setup](./editors.md).

```sh
ljos lsp
```

## `ljos observe`

Opens a graphical observer window attached to a running Ljós application that was started with `ljos run --mcp`. Displays processes, mailboxes, objects, logs, traces, the supervision tree, frames, memory, models, wakes, components, bindings, growth and design audits.

```sh
ljos observe [OPTIONS] [TARGET]
```

`TARGET` is either a `target/ljos/mcp-<pid>.json` token file or a project directory to search for the newest token file (default: `.`).

### Important options

- `--remote`: Allow connecting to a non-loopback address in the token file.
- `--size <WxH>`: Initial observer window size in logical pixels (default: `1200x760`).
- `--mcp[=<CAPS>]`: Serve an MCP inspector on the observer's own window (`target/ljos/mcp-observe-<pid>.json`).
- `--mcp-rate <N>`: With `--mcp`, answer up to `N` calls per second (1 to 1000) instead of 20.

### Example

```sh
ljos observe .
```

## `ljos attach`

Bridges a running application's live MCP inspector (`target/ljos/mcp-<pid>.json`) to standard input and output (one JSON-RPC message per line) for MCP clients that launch servers as subprocesses. Re-reads the target file on every message so that if the application restarts, `ljos attach` reconnects to the new process automatically.

```sh
ljos attach [OPTIONS] [TARGET]
```

### Important options

- `--remote`: Allow connecting to a non-loopback address in the token file.

### Example

```sh
ljos attach .
```

## `ljos bench`

Measures `.ljos` and `.qml` applications on Ljós, and Qt's QML on Qt (`qml6`), inside a Linux cgroup v2 memory and CPU limit (`systemd-run --user --scope`), writing `report.json` and `report.md`. Exits with status `2` when a run exceeds its budget.

```sh
ljos bench [OPTIONS] [FILES]...
```

### Important options

- `--manifest <MANIFEST>`: JSON manifest of benchmark cases.
- `--runtime <RUNTIMES>`: Comma-separated runtimes to measure (`ljos`, `qt`; default: `ljos,qt`).
- `--profile <PROFILES>`: Hardware profiles to enforce (`desktop`, `pi-zero`).
- `--memory-max <BYTES>`: Memory limit when no `--profile` is set (default: `256M`, with `MemorySwapMax=0`).
- `--cpus <N>` / `--cpu-factor <N>` / `--cpu-list <LIST>`: CPU core count, throttle percentage and pinning.
- `--settle <S>` / `--idle <S>` / `--load <S>`: Durations in seconds for startup settle, idle measurement and synthetic gesture load (`--gesture click|drag|scroll`).
- `--bisect`: Binary-search the lowest `memory.max` (within `--bisect-range`, default `8,512` MiB) that completes without an OOM kill.
- `--out <DIR>`: Output directory for `report.json` and `report.md` (default: `target/bench`).
- `--limit-by <auto|scope|cgroup|container|process>`: What holds a profile's limits where no systemd scope can be had, as in a container (default `auto`, which never takes `process`). See docs/BENCHMARKS.md.
- `--check-limits`: Only check that each profile's limits can be held here and print what holds them; status 2 if they cannot be.

### Example

```sh
ljos bench Main.ljos --runtime ljos --profile pi-zero --out target/bench
```

## See also

- [Your first app](./first-app.md)
- [Hot reload](./hot-reload.md)
- [Testing](./testing.md)
- [MCP servers for agents](./mcp.md)
- [Observer](./observe.md)
- [Editor setup](./editors.md)
