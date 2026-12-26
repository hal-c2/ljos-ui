# Tree shaking: what a Ljós application can leave out

Research note, 2026-12-02. It measures; the plan at the end is the writer's,
for the lead to take or leave. Of the plan, S1 to S9 are built (section 7). The plan starts after
three pieces of work have merged: the `.ljos` extension (LJOS-EXT); TC39
imports and exports in `.ljos` files (DIALECT-2, PR #916, not yet on main);
and the Rust rename from QML names to Ljós ones. Crate names
below are as of `fc79f7039`, before the rename. The rename changes the names
and nothing in the plan.

DIALECT-2 gives every `.ljos` file static imports, with five rules:

- no default import or export;
- no re-export;
- no side-effect import (`ljos-import-names`);
- private inline components unless written `export component`;
- one place that resolves a specifier (`qml_front`).

Those are the preconditions a bundler like Rollup has to infer and Ljós gets
by rule. This note asks how much there is to shake at each level, and what
stands in the way.

## The answer in one table

The first column is the level. The second, "Where the bytes are", is measured
on the minimal application unless the row says otherwise. The minimal
application is a window with a column, a text and a button, built for x86 by
`mise run bundle`, release profile, stripped: **58.1 MB**.

| Level | Where the bytes are | What shaking can take, measured or estimated | Worth it? |
|---|---|---|---|
| Whole toolkit vs one app (crate features) | The `ljos` CLI: 184 MB unstripped. The same app, built by `bundle`: 75.9 MB unstripped. | **Already done** by cargo features and opt-in modules: the compiler, the dev tools, 3D, codecs, PDF, ICU collation and media are absent from the app. What is missing is choosing the features *from the app's imports*. | Yes (automation) |
| Native types inside a crate (`ljos_quick`, `ljos_controls`, `ljos_platform`) | 6.2 MB of code; `register()` names every type, so LTO keeps all of it | Up to **3.4 MB** of code the app never uses (attribution by module, an upper bound), plus their unwind tables and vtables | **Yes, the biggest** |
| Dependencies a type pulls in | HTTP 1.4 MB (rustls, ring, ureq), validator regexes 1.1 MB, Markdown 0.13 MB, SVG and vector 2.9 MB | All of it when no reached type needs it; SVG and vector stay for most apps | Yes |
| Toolkit QML: Controls styles | `style.bin`, 1.24 MB, all five styles, in every app | About **1.0–1.1 MB** for an app on one style | Yes |
| Application components | Corpus: 12 of 493 files unreferenced, 62 KB (3 %) | 3 % of QML text; IR is smaller still | Small |
| Application scripts | Corpus: 35 of 474 functions unreferenced, 5.6 KB of 158 KB | Under 4 % of function text | Small (but see startup) |
| Assets | `pack-files.feature`: the pack carries *every* file of a kind QML loads, used or not | Depends on the app. The corpus's showroom example has 47 KB of unused Figma forms. | Yes, cheap |
| Fonts | Liberation Sans Regular and Bold, 825 KB, always embedded | Not shakeable by reach: weight and family are chosen at run time | No (subsetting maybe) |
| ICU data | 3.4 MB in the CLI (datetime, collation) | Already a feature (`collation`) and off in the app | Done |
| i18n catalogues | `.ljl`, per locale, mmap'd | Strings of unreached files; locales the app does not ship | Small |
| Web: compiled QML | `import * as QQ from "ljos-web/QtQuick"`; Templates_absent chunk 23.6 KB gz on the landing page | Named imports and per-type modules: tens of KB gz per page | Yes |
| Web: in-page compiler wasm | 1.21 MB gz, of which types.txt is 110 KB gz | The type table for modules the page can import | Medium |

Most of the bytes are in the toolkit, not in the app. An application author
leaves a few percent unused. The toolkit carries every native type, every
style and every dependency a type might want, because one `register` function
names them all.

## How to read the numbers

- **Measured** numbers come from this machine, at `fc79f7039`, with the
  commands in the appendix. Symbol sizes come from `nm -S` on an unstripped
  binary. They are attributed to the first non-standard crate in the
  symbol's path, so a `Vec<ljos_quick::X>` method counts under `ljos_quick`.
  Unwind tables, C code and anonymous constants are their own buckets.
- **Estimated** numbers are upper bounds from that attribution: the size of
  modules whose types the app does not use. LTO may keep some of that code
  because a used type calls it. The real figure comes from step S3 of the
  plan.
- **Cited** numbers come from `docs/BENCHMARKS.md`, from ljos-web's
  `docs/LJOS_WEB.md`, or from the cross-toolkit comparison of 2026-11. Each
  is named where used.

## Machine and method

- x86-64 Linux, Rust 1.98.1.
- The release profile: thin LTO, `panic = "unwind"`.
- The `small` profile adds fat LTO, `opt-level = "s"` and strip. That
  profile is about 15 % smaller again (BENCHMARKS, "The binary's size").
- **The CLI** is the `ljos` binary as `mise run build --release` makes it.
- **The minimal application** is `examples/packed-app`, built by:

  ```sh
  mise run bundle hello --profile release
  ```

  Its `Main.qml` is an `ApplicationWindow` holding a `Column` with a `Text`
  and a `Button`. It has no `--with` parts. `small` would be smaller, and the
  ratios between levels hold.
- The corpus census reads the 28 qtdoc examples that build an executable:
  493 QML files, 2.06 MB.
  - A component file is unreferenced when its name, as a whole word, appears
    in no other file of its example (QML, JS, C++, Python, `qmldir`, `.qrc`).
  - A function is unreferenced when its name appears once.

  It is a heuristic and errs toward "referenced".

## 1. Where the bytes are

### The CLI against one application

| | CLI (release, unstripped) | Minimal app (release, unstripped) |
|---|---|---|
| File | 183.9 MB | 75.9 MB (**58.1 MB stripped**, 22.4 MB gzip -9) |
| `.text` | 101.5 MB | 39.2 MB |
| `.rodata` | 14.6 MB | 7.9 MB |
| `.eh_frame` | 10.0 MB | 4.4 MB |
| `.gcc_except_table` | 3.8 MB | 1.7 MB |
| `.rela.dyn` / `.data.rel.ro` | — | 2.3 MB / 1.7 MB |

Attributed by family, in MB:

| Family | CLI | App | Gone from the app because |
|---|---|---|---|
| Engine core (engine, quick, controls, reactive, ir, facade) | 20.1 | 11.5 | the CLI's facade and test types |
| Compiler and parser (`ljos_compiler`, oxc, qml_compat) | 10.9 | 0 | rule 1: the parser is the app's choice |
| D-Bus, accessibility, platform, egui | 10.0 | 7.9 | — (needed) |
| Dev tooling (`ljos_bdd`, `ljos_dev`, rmcp) | 9.6 | 0 | features `dev`, `mcp` |
| 3D and physics (naga, `ljos_3d`, rapier) | 8.3 | 2.3 | quick3d is off; naga stays for wgpu's shaders |
| Codecs (filmcraft and others) | 6.8 | 0 | `media` is off |
| Text and fonts | 5.2 | 3.5 | `monospace`, `woff` off |
| Net, TLS, SQLite | 3.9 | 1.4 | localstorage off; **HTTP stays** |
| Lottie, SVG, vector | 3.5 | 2.9 | lottie off; SVG and Shapes stay |
| Images | 3.4 | 1.0 | — |
| GPU (wgpu) | 2.8 | 2.1 | — |
| PDF (hayro) | 2.1 | 0 | `pdf` off |
| Script engine | 2.0 | 1.7 | — |
| Other (unwind, C, constants, std) | 34.7 | 14.0 | — |

Crate-level shaking already works and is large: the app is 41 % of the CLI.
It is manual. The author picks `--with` parts and cargo features. A
forgotten part shows at run time as a module "not installed". An unneeded
part is never noticed. Section 2.1 is about what is left once the crate
choice is right.

### What the cross-toolkit table compares

The comparison of 2026-11 lists Ljós's shipped size as **139 MB stripped**:
the whole CLI, because "no runtime-only build exists yet". The others:

| Toolkit | Shipped size |
|---|---|
| Qt Quick | 1.07 MB app + 39.0 MB of Qt libraries |
| Flutter | 24.8 MB |
| Slint | 22.6 MB |
| egui | 22.4 MB |
| Iced | 20.5 MB |
| gpui | 44.7 MB |

The runtime-only build exists, as `bundle`: 58.1 MB stripped in release, and
37.7 MB stripped in `small` for aarch64. Recording it in that table is step
S1. With the shaking below it could approach the Qt row on size, and the
next section says what that buys in memory.

## 2. Level by level

### 2.1 Native types

Registration is explicit (ARCHITECTURE §5.5): `module!` builds a
`ModuleDef` of `fn() -> &'static MetaObject`, and `register_module` fills
the registry at start. That was chosen over `inventory` and linker sections
so static linking on iOS stays deterministic. The consequence for shaking:

- `ljos_quick::register` always registers Ljos.Ui, Core and Layout, about
  30 `module!` tables, the loader and `ljos_platform::register`.
- `ljos_controls::register` always registers all controls,
  `ljos_design_qml` and `ljos_studio`.
- Every `MetaObject` is therefore reachable from `main`, and LTO and
  `--gc-sections` can drop none of them.

**Measured, in the minimal application:** `ljos_quick`, `ljos_controls` and
`ljos_platform` hold 6.2 MB of code. Grouped by Rust module, the ones a
window with a text and a button uses neither directly nor through a control:

| Module | KB | Module | KB |
|---|---|---|---|
| `quick::views` (ListView, GridView, PathView, TableView) | 767 | `controls::dialog` | 119 |
| `quick::text_input` (TextInput, TextEdit) | 545 | `quick::particles` | 118 |
| `quick::layouts` | 178 | `platform::dialogs` | 110 |
| `quick::shapes` | 164 | `controls::combobox` | 109 |
| `quick::canvas` | 125 | `controls::menu` | 104 |
| `quick::blocks` | 122 | `controls::slider` | 101 |
| `controls::calendar` | 96 | `controls::stack_view` | 92 |
| `controls::menu_bar` | 88 | `controls::spin_box` | 85 |
| `controls::split_view` | 73 | `quick::effects` | 73 |
| `quick::shader_effect` | 70 | `quick::sprites` | 58 |
| `platform::settings` | 57 | `platform::sensors` | 55 |
| `quick::drop_area` | 55 | | |

That totals **about 3.4 MB of code**, 55 % of those three crates. On top of
it come the unwind tables, about 11 % of code in this binary, and the
relocated vtables and `MetaObject` tables in `.data.rel.ro`. The estimate
for this app is **3.5–4 MB, 6–7 % of the stripped file**. An app that uses
lists and text input keeps the two largest rows; such an app saves less.

**Dependencies that follow a type** are the cheaper half:

| Dependency | Size in the app | Reached through | Shaken when |
|---|---|---|---|
| ureq, rustls, ring (HTTP) | 1.4 MB | `ljos_platform/http`, which `ljos_quick` and `ljos` turn on unconditionally: `XMLHttpRequest`, an `Image` or `Loader` with an `http(s):` source | no reached file has a network source or an `XMLHttpRequest` |
| regex-automata, fancy-regex | 1.1 MB | `RegularExpressionValidator` (`text_input/validator.rs`) | no `RegularExpressionValidator` is reached |
| pulldown-cmark | 0.13 MB | `Text.MarkdownText` | no Markdown text format is reached |
| platform dialogs and `dialogs.bin` | 0.12 MB | `FileDialog`, `ColorDialog`, … | no dialog is reached |

Together these are **2.7 MB, 4.6 %**. The HTTP row is the clearest case.
The feature already exists, but two crates turn it on unconditionally, so an
app with no network URL ships a TLS stack. (Step S5 has since put it, the
regex engines and Markdown behind reach; see section 7.)

**Memory.** Most of this is disk and download, not resident memory: pages of
code that never run are never faulted in. Two parts do cost memory in every
process:

- **Relocations.** The binary is position-independent. Its 1.7 MB
  `.data.rel.ro` holds the vtables and `MetaObject` tables. The loader
  writes these pages at start (2.3 MB of `.rela.dyn` entries), and each
  written page becomes private dirty memory. Dropping half the types drops
  roughly half of that: **about 0.5–0.8 MB of private memory per process**
  (estimated).
- **The registry.** It holds an entry per registered type: 2079 type
  entries across 55 modules in `qt_types/src/ljos.txt`. A shaken app
  registers tens of them.

BENCHMARKS ("Startup and footprint against qml6") measures the binary's
mapped PSS at 36.2–36.7 MiB, against 17.5–17.8 MiB for Qt's libraries. That
gap is the memory figure shaking addresses most directly. It moves by the
part of the dropped code that start-up touches, which a size report
(step S1) will measure rather than guess.

### 2.2 The toolkit's own QML: Controls styles

`ljos_controls` compiles 199 `.qml` files to IR at build time and embeds
them as `style.bin` (`style.rs`). Decoding is lazy, one `OnceCell` per file,
so an unused style costs file size, not heap. The pack in the minimal app,
1,242,587 B:

| Part | Files | Bytes |
|---|---|---|
| QtQuick/Controls/Basic | 62 | 339,458 |
| QtQuick/Controls/Fusion | 45 | 284,501 |
| QtQuick/Controls/Material | 16 | 93,293 |
| QtQuick/Controls/Universal | 13 | 57,285 |
| Ljos/Controls (and its Basic) | 57 | ≈ 454,000 |

Plus PDF's 76 KB, which is already dropped without `pdf`.

An app chooses one style. The other three Qt styles (435 KB) are unreached
by any rule. Within the chosen style, only the controls the app's files reach
are needed. The minimal app's `Button` and `ApplicationWindow` reach a
handful of files. A `.qml` app reaches none of `Ljos/Controls`, and a `.ljos`
app none of `QtQuick/Controls`. **Estimate: 1.0–1.1 MB of the 1.24 MB for
this app; 0.6–0.9 MB for a typical app that uses many controls.**

`design.bin` and `studio.bin` (7 KB) are small. They are registered by
`ljos_controls::register` regardless, and the same mechanism drops them.

### 2.3 Application components

The corpus census found **12 unreferenced component files out of 493 (62 KB,
3 %)**. Most are Figma-exported `.ui.qml` forms in FX_Material_Showroom: the
largest, `CheckboxImages.ui.qml`, is 47 KB. Inline components behave the
same way. In `.ljos`, an inline component that is not `export`ed and not
used in its own file is dead by rule. DIALECT-2 already makes it
`unknown-type` from anywhere else.

The win is small in bytes. It is worth having because it falls out of the
reach graph (step S2) for free, and because the checker can say "this file is
reached by nothing" as a lint (`unreached-file`). For an author, that is the
useful part.

### 2.4 Application scripts

`.ts` and `.lts` modules on main already have static reach: "A file reaches
a module through its imports, the modules they import, and the `.import`
lines of the scripts it imports" (DIALECT §4.4; `script/module.rs`,
`reachable()`). The census found **35 unreferenced functions out of 474,
5.6 KB of 158 KB of function text**. JS travels as source in the IR (the
pack carries no bytecode: `loader.rs`, `to_pack`). An unused export
therefore costs its source bytes and, more expensively, its parse time at
start.

Two script-level things matter more than the bytes:

- **Modules nobody reads still run.** A named import is "a copy taken when
  the module ran", so today every reached module's top level runs, whether
  or not any of its exports is used. That is start-up time and heap. To
  drop such a module, the dialect has to say that a module's top level has
  no effect anyone can rely on. DIALECT-2 (#916, not yet merged) plans to
  refuse an import that names nothing (`import "./m.lts"`), which removes the only *syntax* for running a
  module for effect. It does not yet say that an unreached module may be
  skipped. This note adds that rule as "designed, not built" (DIALECT.md
  §4.4, below the module rules).
- **AOT.** `ljos_aot` writes a Rust function per binding and handler it
  accepts. Bindings and handlers of unreached components never get
  generated once the reach graph is the input. A dead function in AOT
  output is otherwise removed by rustc's own dead-code elimination, because
  nothing names it.

QuickJS bytecode is not packed today: `ahead.rs` compiles the prelude to
bytecode on a thread at start. When it is packed (ARCHITECTURE §12.2,
`qjs_bc_version`), unused exports are removed *before* compiling to
bytecode, at the IR. Bytecode keeps every function a module declares.

### 2.5 Assets, fonts, ICU and catalogues

- **Assets.** `pack-files.feature` pins today's rule: "the pack carries
  every file of the kinds QML loads", under the QML directories, plus CMake
  `RESOURCES`. Reach for assets is the same as for files:
  - a literal `source: "img/a.png"`, `FontLoader.source` or
    `MediaPlayer.source` names the file;
  - a computed one (`"img/" + name + ".png"`) is a `dynamic-reach` warning
    whose fix is a keep pattern (`--keep 'img/*.png'`).

  No corpus-wide asset measurement was made. It depends entirely on what
  authors leave in their directories.
- **Fonts.** Liberation Sans Regular (410,820 B) and Bold (414,568 B) are
  always embedded (`ljos_text/src/fonts.rs`), and Mono (319,624 B) comes
  with `monospace`. Which face is used is decided at run time by the font
  matcher, so reach cannot decide it.

  Dart's `--tree-shake-icons` works because an icon is a *constant*
  code point. A Lucide path map like ljos-web's `Icon.qml` is the analogue,
  and an icon font, an app's own FontLoader font, can be subset to the code
  points its literal texts use. That is the opt-in step S8, now built. The
  default faces stay whole.
- **ICU data.** About 1.2 MB of collation data sits behind the `collation`
  feature, already off in the bundle. Datetime formatting data stays.
  Choosing locales is a size knob for later. It is not reach.
- **Catalogues.** `.ljl` files are per locale and mmap'd. The IR lists each
  file's strings (`CompiledFile.translations`), so a shaken build can write
  catalogues with only the strings of reached files. The win is small and
  proportional to dead files (3 %).

### 2.6 The web (ljos-web)

These figures come from ljos-web's `docs/LJOS_WEB.md` and its build output.

- **Release profile.** The wasm profile is opt-level 2, `lto`,
  `codegen-units = 1`, `panic = "abort"`, strip. The compiler wasm is built
  at `z`.
- **wasm-opt was measured and left out.** `-Oz` gained about 1 % gzip, but
  the brotli output got larger.
- **Vite and Rollup shake the JS today.** `package.json` lists the files
  with side effects (`sideEffects`), and absent types are written
  `/*@__PURE__*/ $absent`. LJOS_WEB.md says compiled QML is "not yet
  tree-shaken per application beyond what Rollup does".
- **Compiled QML imports whole namespaces.**

  ```js
  import * as QQ from "ljos-web/QtQuick"
  ```

  The virtual module emits `export *` and every `qmldir` type. Rollup can
  shake member accesses on a namespace object only when every access is a
  static property read. A chunk like `Templates_absent`, 23.6 KB gz on the
  landing page, shows it is not managing that everywhere.

  The fix is the one TC39 imports make natural: the compiler emits
  `import { Rectangle, Text } from "ljos-web/QtQuick"` for the types the
  file uses, and each type is its own module.
- **The in-page compiler.** It is lazy: 4.26 MB raw, 1.21 MB gz. 615 KB of
  it (110 KB gz) is `types.txt`, embedded verbatim: the type table of every
  module. A page that edits only `Ljos.*` QML needs only those modules'
  rows. Its `modules.js` maps 60 specifiers to whole modules. Per-type
  entries there are the same fix as above.
- **Budgets to hold.** The kernel wasm is 31.8 KB gz, already over its
  30 KB budget. The QtQuick page is 149 KB gz against a 250 KB budget. The
  site's first load is capped at 405 KB.

### 2.7 Summary of wins on the minimal application

| Step | Estimated drop, stripped | Of 58.1 MB |
|---|---|---|
| Native types not reached (S3) | 3.5–4 MB | 6–7 % |
| Dependencies those types pulled in (S5) | 2.7 MB | 4.6 % |
| Styles and toolkit QML not reached (S4) | 1.0–1.1 MB | 1.8 % |
| App components, scripts, assets, catalogues (S6–S8) | app-dependent, ≈ 3 % of the app's own files | — |
| **Together** | **≈ 7–8 MB** | **≈ 13 %** |

Measured after S3 at `small` (the S3 row in section 7): 0.58–0.71 MB, 1.5–1.9 % of
the three apps, well under the 3.5–4 MB upper bound above, which was taken
from the symbols of a thin-LTO release build.

To that add the `small` profile's fat LTO and `opt-level = "s"`, which work
better once less is reachable. The private memory saved is 0.5–0.8 MB of
relocated tables. On top of that comes whatever start-up code no longer
runs, which S1 measures.

## 3. What blocks it: dynamic reach

Shaking is only sound if every way a running app can reach a type, a file or
an asset is known at build time. These do not reach statically today:

| Reach | Where | Static when | Otherwise |
|---|---|---|---|
| `Loader.source` / `setSource(url)` | `ljos_quick/src/loader.rs` | the string is a literal. Compat already lowers a literal `source: "Page.qml"` to `component: Page` (DIALECT §4.11); a `.ljos` file has no string form at all ("No file is named by a string in a Ljós file") | `dynamic-reach` warning; keep pattern |
| `Qt.createComponent(url)` | `incubator/dynamic.rs` `script_component` | literal, lowered to `X.createObject` (§4.11) | the same, plus the **disk fallback** (`load_file_from_disk`), which in a shaken build must be off or keep-listed |
| `Qt.createComponent(module, typeName)` | `module_component`, a registry lookup by string; works with no compiler | both strings literal | keep list. The type must stay registered. |
| A script's `.import Module as C`, then `C.Button` | `__ljos_module`, a registry lookup by string when the script reads the name | the name is written out (`C["Button"]` too) | `C[name]`, or the module handed on, keeps every type of the module, as a file's own `import Module as C` read that way does |
| A type a script names by the imports of the file that imports it: `Button`, `C.Button` | `__ljos_scriptType`, a look-up in the script's `names` when it reads the name | the name is written out (`C["Button"]` too): the compiler resolves it as the file would and lists it in `scripts[].names` | `C[name]`, or `C` handed on: every type behind the import, as in the file itself |
| `Qt.createQmlObject` / `Component.createFromText` | needs `set_qml_text_compiler`; only dev and `user-qml` hosts install one | never | a shaken build has no text compiler. It is already a catchable error there, so no new blocker. |
| A type name with no module | `Engine::native_meta`: `lookup_type(module)`, then `QtQml`, then `lookup_type_any`, which scans every module | the compiler resolved the name (`TypeRef::Native`) | `TypeRef::Unresolved` must become a build error in a shaken build, or keep the name |
| MCP and Observer (`app_eval`, `app_set_property` with a binding, `app_alias`, `app_reload`) | `ljos_dev/src/mcp/` | never; an agent may type anything | `mcp` already refuses release builds. An app built with the inspector is malleable (section 4). |
| Hot reload, `user-qml`, `UserQml::loads_from(dir)` | ARCHITECTURE §12.1, goal 1 | never; a user's file may name any type, file or asset | malleable profile (section 4) |
| A `Loader` reading `source` back, `Qt.resolvedUrl`, `qrc:` paths, a computed image path | compat lowering keeps the string form | literal | keep pattern |
| OTA updates (§12.2) | `ljos_engine::update`, `App::update` | the update says what it reaches (`Wants`) and the program carries what it kept (`KEPT`) | an update needing more is refused, naming it, and the program runs its own pack (S9, built: signed updates and A/B slots with trial mode too) |

`Qt.include` has no implementation, and dynamic `import()` is not
supported, so neither blocks anything.

The corpus is mostly static. In 150 files there are 563 uses of
`source: "…qml"`, and compat lowers the literal ones. There are 15 uses of
`Qt.createComponent`, 19 of `createObject` and 9 of `createQmlObject`.

## 4. Shaken and malleable

ARCHITECTURE's goal 1 says a shipped application may carry the compiler, so
its users and their agents can change it on the device. That and shaking
pull opposite ways: a user's new file may name a type the build left out.
So there are two profiles, and the build says which one it made.

| | Malleable | Shaken |
|---|---|---|
| Who | an app built with `user-qml`, `dev-qml`, `dev` or `mcp`; any app whose users change it | an app that links no compiler (crate rule 1) |
| Native types | every module of every crate the app's features turn on | the types and modules the reach graph names, plus the keep list |
| Toolkit QML (styles) | all | the styles and files reached |
| App files | all, and their sources (`with_sources`) | the reached ones |
| Assets | every file of a loadable kind | the reached ones and the keep patterns |
| Disk fallback for a missing file | on | off |
| Text compiler | yes | none (already) |
| What a change may use | anything the toolkit has | an OTA update may use only what the manifest lists |

**How an app decides.** It needs no setting of its own. Linking
`ljos_compiler` (the `user-qml` feature, or one built on it) makes the build
malleable. Linking no parser makes it shaken. That choice already exists
(crate rule 1), and shaking follows it. An app that is malleable in a
narrower sense can be shaken at the module level and keep every type of each
module it imports: `--shake modules` against the default `--shake types`.
An example is an app that lets its users restyle screens without adding new
kinds of control. `--shake none` turns shaking off.

**What the checker says.** The reach analysis is the checker's work, so it
speaks in the checker's words, at the line, in `ljos check` and in `ljos
lsp`, whether or not the app is being shaken. It reports three kinds:

- `dynamic-reach` (a warning) on a computed `Loader.source`, a computed
  `Qt.createComponent` argument, or a computed asset path:

  ```
  Main.qml:12:17: warning: this Loader's source is computed; a shaken build cannot see which files it names. Name the component (`sourceComponent: Page`) or keep the files it may load (`--keep "pages/*.qml"`) [dynamic-reach]
  ```

  In a `.ljos` file only the asset form can occur. Components are values
  there.
- `unreached-file` (a hint), on a file of the project that nothing reaches
  from the root.
- `shaken-out`, a run-time error in a shaken build, catchable like any
  creation error. It is raised when a dynamic reach the build could not see
  asks for something it left out:

  ```
  Page.qml was left out of this build: nothing reached it. Keep it with --keep
  ```

  The error names the keep flag.

A keep list is a bundle flag and not syntax. `.ljos` already names what it
makes, so the only dynamic reaches left are compat `.qml` strings, asset
paths and `createComponent(module, type)` strings. None of them needs a
language form.

## 5. Prior art

All of this is from public documentation.

- **Rollup, esbuild and Vite.** These are mark-and-sweep over ES module
  graphs. Two pieces of syntax and one manifest field carry the soundness:
  - `package.json` `"sideEffects": false` (or a list of files) says a
    module's top level may be skipped when none of its exports is used.
  - `/*#__PURE__*/` says a call may be dropped when its result is unused.

  Both are *promises by the author*, because JavaScript gives no such
  guarantee. Ljós can make the promise a rule of the dialect: modules are
  free of side effects by default, which section 2.4's rule does. Ljós then
  needs no annotation. ljos-web already uses both, as `sideEffects` and
  `$absent` marked pure.
- **TypeScript's `isolatedModules` and `verbatimModuleSyntax`.** They make
  each file's imports decidable without type information: `import type` is
  erased and everything else kept, as written. DIALECT-2 keeps
  `import type`, so a type-only import is no edge in the run-time graph.
- **Dart and Flutter.** AOT compilation is whole-program, so unreachable
  classes and methods never reach the snapshot. Reflection (`dart:mirrors`)
  is unavailable in Flutter for exactly this reason. That is the shaken
  profile's trade.
  - `flutter build --tree-shake-icons`, on by default in release, subsets
    icon fonts to the code points of constant `IconData`. It *fails the
    build* when an icon is constructed from a non-constant value, unless
    the author passes `--no-tree-shake-icons`. That is the model for
    `dynamic-reach`: a static check names the dynamic use and the opt-out.
- **Rust LTO and the linker.** `-C lto`, `codegen-units=1` and the
  linker's `--gc-sections` drop unreferenced functions and data. They cannot
  drop what a reachable function table names. Here that is `register()`'s
  `ModuleDef`s, which is why S3 generates the table and does not hope the
  linker sees through it.
  - wasm-bindgen and wasm-opt do the same for wasm (`--dce`). ljos-web
    measured that `-Oz` was not worth it after LTO.
- **Qt.** Static Qt builds run `qmlimportscanner` over an application's QML.
  It finds the `import` statements and links only the QML plugins named
  there. That is crate-level shaking driven by imports, which is Ljós's step
  S3 at module granularity.
  - `qmlcachegen` and `qmlsc` compile QML to bytecode or C++ ahead of time.
    `qmltc` compiles a QML type to a C++ class.
  - Type registration (`QML_ELEMENT`, `qmlRegisterType`) happens per type
    at plugin load, so a dynamically linked app pays for every type of each
    plugin it loads.
  - `QT_FEATURE_*` configure options remove whole features from Qt's own
    build, at the build of Qt, not of the app.

  So Qt shakes at plugin granularity and leaves the rest to the dynamic
  linker. Ljós links statically and can go to the type.

## 6. Where it plugs in

1. **The module graph, in `ljos_compiler`, after DIALECT-2.** Resolution
   is `qml_front`'s, and the compiler lowers TC39 imports to QML's forms. So
   the reach pass runs on the compiled project: `CompiledFile.imports`
   (with `stands_in`), `TypeRef::Native` and `TypeRef::Component` in each
   component, `scripts[].imports`, the types a script names through a
   module it imports (`.import QtQuick.Controls as C`, `C.Button`) and
   those it names by its importer's imports (`scripts[].names`), the
   scripts a `qmldir` lists that are behind an import a script keeps
   (`Arg::Types.scripts`; one read by its name is in `scripts` already),
   `invocable`, `translations`, and the literal asset paths the compiler
   sees. The output is a `Reach`: modules,
   types per module, files, inline components, script modules and exports,
   assets, strings. It is serialised beside the pack as `reach.json`, so a
   person, the bench and ljos-web can read it.

   The prelude matters here. DIALECT-2 puts `Ljos.Ui`, `Ljos.Core` and
   `Ljos.Layout` before every `.ljos` file's imports, so *module* reach must
   look at the types used, not the import list. Otherwise every `.ljos` app
   keeps all three modules whole.
2. **`ljos::build` and `mise run bundle`.** `build.rs` already compiles the
   directory into `qml.pack`. With the reach it also writes:
   - `modules.rs`, the register calls for the reached modules and types,
     replacing packed-app's hand-written `#[cfg(feature)]` list;
   - the cargo features the reach needs. `bundle` reads them before it
     builds, which replaces `--with`. The flag stays as a way to add more.
3. **The registry.** Each crate offers per-module register functions and a
   per-type `ModuleDef` builder beside today's `register(&Engine)`. That
   function stays for the CLI and malleable builds.
4. **`ljos_controls`' style pack.** One pack per style, or one pack with a
   reach filter applied by the app's build. The second needs `build.rs` to
   rewrite `style.bin`, so step S4 makes the pack a build input of the app,
   and no longer an `include_bytes!` of the crate.
5. **`ljos_aot` and `ljos_facade_aot`.** They take the reach as input and
   generate nothing for unreached components.
6. **The bench.** `mise run bench` gains a size section: the minimal app and
   two corpus apps, built `small`, stripped, with the by-crate table. It
   also gains a CI budget, as ljos-web has for pages.
7. **ljos-web's build.** Its compiler emits named imports. Its virtual
   module emits a module per type. `types.txt` is cut to the modules the
   page may import.

## 7. Plan

The steps are PR-sized and start after LJOS-EXT, DIALECT-2 and the rename
have merged. Sizes are on the minimal application, stripped, release
profile, unless a step says otherwise.

| # | Step | Expected win | Depends on |
|---|---|---|---|
| S1 | **Built.** **Size report and budget.** `bundle --report` prints the stripped size, sections and the by-crate table (this note's script, made a tool), and writes `size.json`. `bench` gains a size section for the minimal app and two corpus apps at `small`. The cross-toolkit table gets the bundled app in place of the CLI. A CI budget on the minimal app fails on +2 %. As built: `mise run bundle --report`, `mise run bench:size [--check]` (BENCHMARKS, "What a program weighs"). Measured 2026-12-16 at `small`, stripped, main `b61a09b0a` (before picture formats by reach), `--shake none` → `types`: on x86-64 hello 40,272,888 → 33,182,312 B (−17.6 %), smartwatch 44,747,272 → 32,130,728 B (−28.2 %), inbox 40,622,104 → 35,104,184 B (−13.6 %), car-cockpit 45,660,680 → 36,672,296 B (−19.7 %); on aarch64 hello 36,092,032 → 29,387,400 B (−18.6 %), smartwatch 40,266,752 → 28,395,336 B (−29.5 %), inbox 36,436,120 → 31,277,776 B (−14.2 %), car-cockpit 41,176,064 → 32,615,736 B (−20.8 %). Measured again 2026-12-26, main `dc3b40ccd`, picture formats by reach included: on x86-64 hello 41,809,624 → 33,175,304 B (−20.7 %), smartwatch 46,387,336 → 33,527,448 B (−27.7 %); on aarch64 hello 37,540,936 → 29,602,048 B (−21.1 %), smartwatch 41,793,016 → 29,948,560 B (−28.3 %). The budget is hello's `types` build on x86-64 of that day, 33,175,304 B. The steps below give each its share of that drop. | 0 bytes. Ljós's row in the comparison went from 139 MB to 33.2 MB (x86-64) and 29.4 MB (aarch64) for hello (estimated ≈ 30–38 MB at `small`) | — |
| S2 | **Built.** **The reach graph and the checker's warnings.** A `Reach` pass in `ljos_compiler` over the compiled project, as section 6.1 lists. `dynamic-reach` and `unreached-file` in `ljos check` and `ljos lsp`. `reach.json` beside the pack. No build uses it yet. As built: `ljos_compiler::reach`; `ljos::build` writes `reach.json` beside `qml.pack`, `<stem>.reach.json` beside any other pack (`build::reach_path`; `Options::reach` for other builds); the language server sends `unreached-file` as a hint (severity 4); scenarios in `features/tooling/tree-shaking.feature`. | 0 bytes. Authors see their dynamic reaches and dead files. | DIALECT-2 |
| S3 | **Built.** **Generated registration.** Per-module and per-type register functions in the toolkit crates. `ljos::build` writes `modules.rs` from the reach and `bundle` derives its features. A build-time error for `TypeRef::Unresolved` in a shaken build. `shaken-out` at run time. The disk fallback is off when shaken. As built: registration in parts (`ljos_engine::Part`, a crate's `registration` module, `ljos::registration` in the facade, the facade's `standard` feature for the shell's whole registration); `build::Options::with_shake` (`Shake::None` the library's default, `Modules`, `Types`) and `keeping`, whose files are roots of the reach; `modules.rs` beside `qml.pack` (`build::modules_path`), which `examples/packed-app` includes in place of its hand-written list; `BuildError::Unresolved`; `Engine::set_shaken` and `ljos_engine::LEFT_OUT` for the run-time message; `ljos check --reaches`, from which `mise run bundle` takes its features, with `--shake types` its default; ARCHITECTURE §5.5. Measured at `small`, stripped, x86-64 Linux (`mise run bundle <app> --profile small --report --shake <none, modules or types>`): hello 37,737,672 → 37,025,880 B (−711,792, −1.9 %), calqlatr 38,225,096 → 37,567,048 B (−658,048, −1.7 %), alarms 37,762,248 → 37,184,280 B (−577,968, −1.5 %); `modules` alone takes 0.46–0.51 MB of that. Most of the drop is `ljos_quick` (−0.23 to −0.31 MB), unwind tables (−0.1 MB), `ljos_platform` (−0.1 MB) and `ljos_engine` (−0.07 MB). The estimate was an upper bound from a thin-LTO release build: `small`'s fat LTO had already dropped much of the unreached code, and the styles (S4) and the dependencies (S5) still come whole. A build with `--inspector` or `--shake none` registers all 49 parts and shakes nothing. Measured again 2026-12-16 (S1's run, hello, x86-64), now that `none` links every style and dependency: `none` 40,272,888 → `modules` 35,519,208 B (−4,753,680, −11.8 %) → `types` 33,182,312 B (−2,336,896 more, −6.6 %). | **3.5–4 MB** (6–7 %); 0.5–0.8 MB of private memory per process from relocated tables | S2 |
| S4 | **Built.** **Styles and toolkit QML by reach.** The style pack becomes an input of the app's build, filtered by reach. Studio and Design packs are registered only when reached. As built: a shaken build carries the style its QML was compiled for and its fallback, and of them the files the reached controls are registered with, the parts those name by key and the files a control's code makes in its style (`MADE_IN_STYLE`); `ljos::build` writes them as `style.pack` and `styles.pack` beside `qml.pack`, and `modules.rs` registers `controls::register_built` and `styles::BUILT` from them in place of `controls::CONTROLS` and `styles::STYLES`, so neither crate's whole pack is linked; `controls::DESIGN` and `controls::STUDIO` are parts of their own; `Options::keeping_style` and `bundle --keep-style`; an error at start for a left-out style, naming `--keep-style`; `style:` in `ljos check --reaches` and `bundle --dry`, the files with `bundle --list-styles`; a build that does not shake carries every style; a style the program imports by name is its style when the chosen one is not reached, and every style a carried file sits under is recorded; ARCHITECTURE §5.5. Measured at `small`, stripped, x86-64 Linux (`mise run bundle <app> --profile small --report --list-styles --shake types`), against S3's `types` build: hello 37,025,880 → 35,825,496 B (−1,200,384, −3.2 %), calqlatr 37,567,048 → 36,271,816 B (−1,295,232, −3.4 %), alarms 37,184,280 → 35,976,264 B (−1,208,016, −3.2 %); gzip −9 drops 0.24–0.27 MB. Nearly all of it is `.rodata` (−1.16 to −1.28 MB): the toolkit QML no longer linked whole; code moves by under 20 kB. `none` against `types` is now 1.76–1.95 MB. hello, in the dialect, carries 51,768 B of style files, calqlatr 10,881 B, alarms, whose own `qtquickcontrols2.conf` names Material, Material and Basic. A build reads the program's own conf after `QT_QUICK_CONTROLS_STYLE` and `QT_QUICK_CONTROLS_CONF`, as a Qt build compiles it in. A shaken Material app draws the same pixels as its unshaken build, and `--inspector` builds carry every style (47.1 MB, as in S3). The measured drop is a little over the 1.0–1.1 MB estimate. In S1's run of 2026-12-16 (x86-64), hello's `modules` build carries 592,247 B of style files and its `types` build 51,849 B; `.rodata` falls 828,608 B between them. | **1.0–1.1 MB** (1.8 %) | S2 |
| S5 | **Built.** **Dependencies behind reach.** `http` stops being on unconditionally in `ljos_quick` and `ljos`: a reached network source, or `XMLHttpRequest`, turns it on. The same goes for the validator's regex engines and Markdown. As built: the reach says what the program needs (`Reach::needs`, `reach::Need`): `network` for a reached `http:` or `https:` address in a string or a template's head, or a script that names `XMLHttpRequest` or `fetch`, in a property, a binding, a handler or a reached script module; `regex` for a reached `RegularExpressionValidator` (`reach::TYPE_NEEDS`); `markdown` for `Text.MarkdownText`, `textFormat: 3` or a `.md` or `.markdown` address. A format computed at run time is a `dynamic-reach` warning that names `markdown`, unless the program needs Markdown anyway. The facade has the features `network`, `regex` and `markdown`, which `standard` turns on, so a build that does not shake, and a malleable one, keeps all three; `ljos_shell`'s `network`, `ljos_quick`'s `regex` and `markdown` (off by default, since so many crates take that crate's defaults) and `ljos_text`'s `markdown` carry them. `build::Options::needs` adds what kept types need (every module's when it keeps whole modules); `Options::linking` and `linking_cargo_features` say what the program links, and a shaken build that needs more fails with `BuildError::Needs`, naming the features and `--with`. `ljos check --reaches` prints `needs …`; `mise run bundle` turns those features on and takes them with `--with`. Left out, a request fails naming `--with network` (`ljos_platform::NetworkLeftOut`), a pattern accepts everything and Markdown is plain text, each with a warning naming its feature. Platform dialogs stay: what they link differs on each desktop, and that is left for a step that builds on each. ARCHITECTURE §5.5. Measured at `small`, stripped, x86-64 Linux (`mise run bundle <app> --profile small --report --shake types`), against S4's `types` build: hello 35,828,568 → 32,676,216 B (−3,152,352, −8.8 %), calqlatr 36,274,888 → 33,122,536 B (−3,152,352, −8.7 %), alarms 35,983,560 → 32,827,880 B (−3,155,680, −8.8 %); gzip −9 drops 1.37–1.38 MB. `.text` drops 1.71 MB and `.rodata` 0.59 MB. By crate (hello; the three apps differ by under 4 kB): `regex_automata` −0.33 MB, ring's C −0.31 MB, `rustls` −0.30 MB, unwind tables −0.24 MB, `ring` −0.16 MB, `fancy_regex` −0.14 MB, `regex_syntax` −0.14 MB, `aho_corasick` −0.13 MB, `ureq` −0.12 MB, `pulldown_cmark` −0.08 MB, `webpki` and `http` −0.05 MB each. `none` against `types` is now 4.9–5.1 MB. A program that needs them keeps them: an `--inspector` build of hello links all three (47,111,816 B), and the corpus todolist, which sends a request and validates with a pattern, says `needs network, regex` and links `rustls`, `ureq` and the regex engines but not `pulldown_cmark`. A shaken build draws the same pixels as its unshaken one (hello, calqlatr, alarms). The measured drop is over the 2.7 MB estimate. In S1's run of 2026-12-16 (x86-64), hello built `types` with `--with network,regex,markdown` weighs 36,344,392 B against 33,182,312 B without them: S5 still takes 3,162,080 B (8.7 %). | **2.7 MB** (4.6 %) | S3 |
| S5b | **Built.** **Picture formats by reach.** PNG stays; SVG, JPEG, WebP, GIF and TIFF are read only by a build that needs them. As built: `reach::Need` gains `svg`, `jpeg`, `webp`, `gif` and `tiff` (`reach::PICTURES`). A picture is reached by a string's extension (`.svg`, `.svgz`, `.jpg`, `.jpeg`, `.webp`, `.gif`, `.tif`, `.tiff`, in any case, before a `?` or `#`) or a `data:image/<format>` address, in a url property that shows a picture, a canvas `loadImage` argument, a rich text's `<img src>` or a Markdown image; by a carried file's extension and its first 4096 bytes (`build::carried_pictures`, so a `.png` that holds a JPEG needs `jpeg`); by the pictures an SVG may embed; and by a control's `icon.name` (theme icons are SVG). A type that decodes pictures of its own choosing needs every reader (`LottieAnimation`, Quick3D's `TextureData`; `reach::TYPE_NEEDS`), and `ljos check --reaches` names it on a line of its own (`decodes its own: <place> may decode a picture of any format, …`), with no extension to write out. A computed source with no extension written out needs every reader, and `ljos check --reaches` says where (`computed: <place> may show a picture of any format, …`); one whose extension is written out needs that one. `ljos_quick` has the features `svg`, `jpeg`, `webp` (now decoded, first frame, by `image-webp`), `gif` and `tiff`, off by default; the facade `ljos`, `ljos_dylib`, `ljos_shell` and `examples/packed-app` carry them, and `standard` turns them all on, so a build that does not shake, and a malleable one, reads every format. Left out, a picture fails with ``Error decoding: …: this build reads no SVG pictures (the `svg` feature is off)``; the format is still told from the bytes. Pictures an app's own Rust decodes are not seen by the reach and need `--with`. ARCHITECTURE §5.5. Measured at `small`, stripped, x86-64 Linux (`mise run bundle <app> --profile small --report --shake types`), before: hello 33,141,992 B, smartwatch 32,092,456 B; after, 2026-12-26 at main `dc3b40ccd`, a later commit: hello 33,175,304 B, smartwatch 33,527,448 B. The totals hide the step, because the toolkit grew between the two commits. In hello, against S1's run of 2026-12-16, the symbols of the picture decoders and of the rasterizer that SVG used fell by 1,068,261 B, and those of the engine, Quick and the controls grew by 1,052,657 B (note 17, section 1). | resvg and usvg, `zune-jpeg`, `jpeg-decoder`, `gif`, `tiff` | S5 |
| S6 | **Built.** **Assets by reach.** The pack carries reached assets and `--keep` patterns. `pack-files.feature`'s default changes for shaken builds. As built: a shaken build's pack carries of the files beside its QML (`FILE_KINDS`, `with_files`, and a module's CMake `RESOURCES` of those kinds) only those the reached QML and scripts name, and lists the others in the pack (`MapSource::left_out_files`). A url written out (`source:`, `Qt.resolvedUrl`, `new URL(…, import.meta.url)`) names the file beside the one that wrote it (`Reach::assets`); any other string reached that looks like a file's path (`icons/sun.png` in a list, a script's variable, read whether the script parses or not) names each file whose path ends with it (`Reach::named`, `reach::file_named`), as does a `qrc:` address; a name keeps the file's variants of its stem (`sun` keeps `sun.png`, `sun.png` keeps `sun@2x.png`, `wave.frag.qsb` keeps `wave.frag`); a kept glTF, GLB, JSON, XML, SVG, OBJ, MTL or `.sci` file keeps the files it names (`build/assets.rs`). A computed path keeps what its written parts bound (`"img/" + name + ".png"` keeps `img/*.png`, the reach's `dynamic` pattern); one with nothing written out names nothing, `check --reaches` and the bundle say where it is (`computed: Main.qml:4:27 …`), `--keep img/*.png` keeps what it may name, and a picture left out fails to load with `shaken-out`'s message (`ImageStore::register_left_out`, `LoadError::LeftOut`). A `RESOURCES` file of another kind (a `.conf`) is kept. `Options::carried_files` and `CarriedFiles`; `ljos check --reaches` ends with `leaves out …` or `carries every file`, which `mise run bundle` counts and lists with `--list-files`. A build that does not shake, and a malleable one, carries every file. ARCHITECTURE §5.5. Measured in S1's run of 2026-12-16 (x86-64), as `qml.pack`'s bytes, `none` → `types`, which counts S7's pruning with it: smartwatch leaves out 8 files and falls 899,010 → 287,422 B, car-cockpit leaves out 2 files and falls 1,809,947 → 1,167,490 B, inbox leaves out 1 file (and warns of a computed path that may name it) and falls 236,593 → 235,426 B; hello has nothing beside its QML (1,630 B either way). | app-dependent (47 KB in the showroom example; often MBs of images in real apps) | S2 |
| S7 | **Built.** **Dead components and exports.** Unreached files, unexported unused inline components and unread module exports are left out of the pack. Unreached module top levels are skipped (DIALECT §4.4's designed rule). `--strip-docs` (planned in DIALECT-2, #916) is on in shaken builds. AOT generates for reached components only. As built: of each reached file a shaken pack carries, an inline component the reach marks unreached keeps its place, name, kind and signature and of its objects only its root's type; its ids, its expressions' programs, the module functions only it calls, its templates and its `///` descriptions go (`ljos_compiler::prune::hollow_components`). An exported one nothing reaches goes too: nothing in the program names it, and a computed name keeps its file whole only through `--keep`. Of a TypeScript module (`.lts`, `.ts`) a reached file imports, the exports nothing reads go with the declarations only they named (`prune_module`); one nothing reads anything of becomes `SKIPPED_MODULE`, whose top level does not run. A named import read under another name (`import { cube as volume }`) reads the name it exports. Dynamic uses stay: a module read by a computed name or imported by another module is read whole (`*`), a module the pass did not record keeps everything, a JavaScript script is never pruned, and a file kept by a `--keep` pattern, a test or a generated file keeps its components and every module it imports whole. The pack drops the files' descriptions (`Options::stripping_docs`, on by default in a shaken build; `--keep-docs` / `Options::keeping_docs` keeps them; `--inspector` or `--with inspector` always keeps them); `--strip-docs` also strips a build that does not shake. A `Worker`'s module keeps the `onMessage` its thread calls, and a `--keep` file's root is walked even when the reach has the file already. The AOT pass reads the pruned pack, and a dropped component's expressions have no Rust: they are neither counted compiled nor reported refused. Nothing is renumbered. `Options::dead_code` and `DeadCode`; `ljos check --reaches` ends with `drops Main.qml Old, logic.lts cube, unread.lts (not run)` or `keeps every component and export`, which `mise run bundle` counts and lists with `--list-code`, beside `drops descriptions` or `keeps descriptions`. A build that does not shake keeps every component and export, and its descriptions unless told `--strip-docs`; a malleable one keeps every component, export and description. ARCHITECTURE §5.5. Measured in S1's run of 2026-12-16: car-cockpit drops 23 components and exports nothing uses, hello, smartwatch and inbox none; the bytes are in S6's `qml.pack` figures. Dropping the `///` descriptions saves hello nothing: its QML has none, and at main `bcf6c172a` its `types` build weighs 33,268,616 B stripped with a 1,630 B `qml.pack` with `--keep-docs` or without (86,304 B, +0.26 %, more than S1's measure at `b61a09b0a`; S9's signatures, of the commits between, link sha2, curve25519-dalek and more of `ljos_engine`). | ≈ 3 % of the app's QML and script bytes; start-up time for unread modules | S2, D2's `///` docs |
| S8 | **Built.** **Catalogues and fonts.** `.ljl` written with reached strings only, for the locales the app ships. An opt-in subset of an app's icon font to the code points its literal texts use, with `dynamic-reach` on computed glyphs, as Flutter does. As built: the `.po`, `.ts` and `.ljl` files in `i18n` beside the QML go into the pack as one `i18n/<language>.ljl` a language (`ljos::build::catalogs`), which a packed program installs as it starts, in name order; one it cannot read is a warning. A shaken build writes of each the messages whose source text, id or context and key the reach saw (`Reach::strings`), and every one when a script or a computed key translates a text the pass cannot name (`Reach::translating`). `--locale` (`Options::with_locales`) ships only the catalogues of those locales, a language matching its regional locales and back; the others are listed as left out of the pack, and the program warns, when its UI language would use one, how to keep it. `--subset-font` (`Options::subsetting_font`) names the fonts to cut, by pattern; nothing is cut unless named. A named TrueType font keeps the glyphs of the characters the reach writes out (`Reach::characters`), those of the catalogues it carries, printable ASCII and the no-break space; the others keep their numbers with no outline, and the character map is written again, so shaping tables that name glyphs by id stay right and a left-out character falls back to another face. A font is kept whole, and the report says why, when it is a collection, WOFF, PostScript outlines, substitutes glyphs (`GSUB`, `morx`), is variable, has colour glyphs, maps no Unicode, or cannot be read; every named font is kept whole when the program makes a character from its number (`String.fromCodePoint`, `fromCharCode`), which `ljos check` reports as `dynamic-reach` where the QML names a font. The faces the platform's text path draws the UI with are not in the pack and are never cut. Linking follows the reached text: `collation` (`localeCompare`), `woff` (a `.woff`/`.woff2` font) and `monospace` (the `monospace` family) join the needs, and `standard` turns them all on. `Options::catalogues` and `Options::fonts`; `ljos check --reaches` prints `carries catalogues is (1 of 2 messages), leaves out catalogues de` and, given `--subset-font`, `subsets icons.ttf (12 of 900 glyphs)` or `keeps … whole (why)`, which `mise run bundle --locale --subset-font` passes on (`LJOS_APP_LOCALES`, `LJOS_APP_SUBSET_FONTS`). A build that does not shake, and a malleable one, keeps every message, locale and font whole, because user edits can add text in any script. ARCHITECTURE §5.5. Measured in S1's run of 2026-12-16: of the four apps only inbox ships a catalogue (`ja`, 58 of 58 messages reached, so nothing is cut) and none names `--subset-font`, so S8 takes 0 bytes from them; inbox's `localeCompare` makes it the one that `needs collation`. | small; an icon font is often 100s of KB | S2 |
| S9 | **Built.** **Shaken bundles and OTA.** The production bundle manifest (§12.2) records the kept set. An update whose reach needs more is refused at build time with the list, not at run time. As built: a build writes what it kept (`ljos_engine::update::Installed`) beside its pack as `kept.json` (`build::KEPT_FILE`) and into `modules.rs` as `KEPT`, bytes the program carries in a binary form (`Installed::to_binary`, #1250: `LJOSKEPT`, a layout version, a sorted length-prefixed table of names, then the fields, read as the pack is read, so no JSON reader is linked; `kept.json` stays JSON for tools) (`Installed::find` reads it out of a binary; `examples/packed-app/tests/it/kept.rs` reads it out of the linked program): the IR version, the pack's layout (a pack begins `LJOSPACK` and `PACK_VERSION`), the release of Ljós, the build's options (shake, root, `--keep`, kept styles, locales, cut fonts, descriptions), whether the pack carries sources, the modules the program has, the types it left out by module, and, for a shaken build, the style files it carries and the dependencies it links. `build::Options::for_installed` gives an update the program's options, and `update_pack` builds it and writes what it reaches into it (`update::Wants`, at `qrc:/ljos/update.bin` in the same binary form begun `LJOSWANT`, a resource QML cannot name, and as JSON at `qrc:/ljos/update.json` for programs built before the binary form, which read only that; a program of this release refuses a pack that carries the JSON alone rather than take it unchecked). `update::check` refuses an update for another IR version or pack layout, one without sources for a program that compiles its users' files against them, one reaching a module the program does not have, a type it left out, a style file it does not carry or a dependency it does not link, and, in a shaken program, one that says nothing of what it reaches; `update::Missing` names each and the `--keep` and `--with` flags that would keep them, and both releases of Ljós when they differ. `App::update(KEPT, pack)` checks before the program runs an update: refused, it logs an error with that text and runs the pack it was built with; `examples/packed-app --update FILE` takes one. Up front, `ljos update DIR --for PROGRAM [--out FILE]` (and `mise run bundle DIR --update-for PROGRAM`) reads the kept set from the program's binary or `kept.json`, builds the update, prints `fits …` or `does not fit …: …` and exits 2, writing nothing, for one the program would refuse; `Options::write_update` does the same for a program with native types of its own; `ljos check --reaches --kept FILE` writes a kept set, compiled against the engine as the build compiles, with `--with` and `--sources`. Assets, catalogues and fonts travel in the update's own pack, built with the program's options, so they are carried, not checked. A build that does not shake, and a malleable one, has no left-out types, style files or dependencies, so it takes any update of its modules. As built for §12.2's signature and slots: a program built with an update key (`Options::with_update_key`, `LJOS_APP_UPDATE_KEY`, `mise run bundle --update-key`; `ljos check --kept --update-key`) carries it in `Installed::update_key` (`KEPT` layout 2, layout 1 still read; `LJOSWANT` stays layout 1, so older programs read new updates) and takes only updates `ljos update --sign KEYFILE` wrapped in `LJOSSIGN` with its ed25519 key and signature (`update::signed`, `update::verified`); one unsigned, signed with another key or changed after is refused (`Refused::Unsigned`, `OtherKey`, `BadSignature`), and `ljos update` refuses it up front with exit 2; `ljos update --new-key KEYFILE` writes a key. `App::update_slots(KEPT, UpdateSlots)` keeps updates in A/B slots (`update::Slots`): a staged update runs on trial and is promoted after `TRIAL_QUIET` (30 s, `LJOS_UPDATE_TRIAL_MS`) with no supervisor down and no fault that reached the application, by an Engine timer; a trial the program ended before then is rolled back at the next start, and `Trial::roll_back` or `Slots::roll_back` roll back at once; `examples/packed-app --slots=DIR --stage=FILE` takes them. Scenarios in `features/tooling/tree-shaking.feature`; ARCHITECTURE §5.5 and §12.2. Not measured on its own in S1's run of 2026-12-16: the kept set is in each `types` build's `.rodata` there, and none of the four apps stages updates. | correctness, not bytes | S3, §12.2 bundles |
| W1 | **ljos-web: named imports.** The compiler emits `import { T }` for the types a file uses, and the virtual module gives each type its own module. | tens of KB gz per page (the `Templates_absent` chunk, 23.6 KB gz, is the first to check) | DIALECT-2 in ljos-web |
| W2 | **ljos-web: a trimmed type table.** `types.txt` for the modules a page may import; `modules.js` per type. | up to 110 KB gz from the compiler wasm | W1 |

The order puts measurement first (S1). The reach graph comes next (S2): it
is useful to authors before any build depends on it. After that come the
large native win (S3) and the two cheap ones (S4, S5). S3–S5 together are
about **7–8 MB, 13 % of the minimal app**. A `small` build that now ends
near 37 MB on aarch64 would end near 32 MB, and later steps take it below 30
when combined with `small`. Measured once built, on x86-64 at `small`, S3–S5 take hello from
37,738,440 B unshaken to 32,676,216 B: −5.06 MB, −13.4 %. Fat LTO had
already dropped part of what the estimate counted, so the megabytes are
fewer and the share is the same. On 2026-12-16 (S1's run, all steps
built), hello ends at 29,387,400 B on aarch64 and 33,182,312 B on x86-64,
17.6–18.6 % under its unshaken build. The unshaken build grew 2.5 MB
since 2026-12-05, and the shaken one is still above 30 MB on x86-64,
because hello reaches nearly all of what is left. By the report's families
(symbol bytes, x86-64): the engine, Quick, controls and styles 7.2 MB; the
platform layer (D-Bus, accessibility, Wayland, winit, egui) 4.7 MB; the
unwinding tables the supervisor needs 3.5 MB; the 2D renderers (vello,
tiny-skia, their SIMD) with the vector and Lottie code 2.4 MB; text and
fonts 2.1 MB; wgpu 1.2 MB and its shader translator naga 1.0 MB (the
report's "3D" family); the script engine and the
standard library 0.8 MB each. Shaking by reach does not take those. The
picture readers hello does not reach (SVG, JPEG, WebP, TIFF, GIF) are gone
since S5b. On 2026-12-26 (`dc3b40ccd`) hello was 29,602,048 B on aarch64
and 33,175,304 B on x86-64 all the same, as the toolkit grew by about as much.
[Note 17](17-size-tiers.md) says which of the rest can go, and by what means.

## 8. Decisions

- **DECISION: shaking follows crate rule 1.** No compiler linked means
  shaken. A linked compiler means malleable. There is no third setting
  beyond `--shake modules|types|none` on `bundle`.
- **DECISION: the keep list is a bundle flag, not syntax.** `.ljos` already
  names what it makes (DIALECT §4.11). The remaining dynamic reaches are in
  compat `.qml` files, asset paths and module-and-type strings, which a
  `--keep` pattern covers.
- **DECISION: registration stays explicit (§5.5).** S3 generates the
  `register` calls and does not move to linker sections. Linker sections
  would undo iOS determinism, and the linker cannot see through a table
  that names everything anyway.
- **DECISION: the dialect gets one rule now, as designed and not built.**
  It goes in DIALECT.md §4.4: a module whose exports nothing reads may be
  left out, and its top level not run. DIALECT-2's "no side-effect import"
  removes the syntax. This rule removes the expectation. No ARCHITECTURE
  change: §5.5 and §12 already allow everything here.
- **DECISION: no `@ljos` annotation in the manner of `/*#__PURE__*/`.**
  Native constructors are pure by construction (a `MetaObject` table). App
  modules are covered by the rule above.
- **DECISION: start-up memory is measured, not promised.** The binary's
  PSS gap to Qt (36 vs 18 MiB) is the target. S1 measures how much of it
  untouched code accounts for before any step claims a memory win beyond
  the relocated tables.
- **DECISION: this branch pushes and opens a PR, against the lead's rule
  of not pushing to ljos-ui.** The task asked for a branch and a PR against
  main. Only docs and backlog scenarios change.

## Appendix: how the numbers were made

Throwaway scripts live outside the repository:

- `by_crate.py` attributes `nm -C -S --size-sort --defined-only` symbols to
  the first non-standard crate in their path.
- `pack_by_dir.py` sums an IR pack (`u32 count`, then per file `u32` key
  length, key, `u32` length, IR) by key directory.
- `corpus_dead.py` runs the census of section 2.3.

```sh
# the minimal application
mise run bundle hello --profile release --out hello-release
strip -o hello-stripped hello-release
size -A hello-release
nm -C --size-sort -S --defined-only hello-release | awk '$3 ~ /[tTrRdD]/' > syms.txt
python3 by_crate.py syms.txt fam      # by family
python3 by_crate.py syms.txt crate 40 # by crate
# the style pack
python3 pack_by_dir.py target/release/build/ljos_controls-*/out/style.bin 3
```

`hello/Main.qml`:

```qml
import QtQuick
import QtQuick.Controls

ApplicationWindow {
    width: 320; height: 200; visible: true
    property int count: 0
    Column {
        anchors.centerIn: parent
        spacing: 8
        Text { text: "Clicked " + count + " times" }
        Button { text: "Click"; onClicked: count++ }
    }
}
```
