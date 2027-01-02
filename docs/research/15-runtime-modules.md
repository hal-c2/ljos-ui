# Runtime modules: Ljós as shared libraries, loaded when needed

Design note, 2026-12-06. Dynamic linking is a basic feature of Ljós for
shipped programs. This was decided by the user on 2026-12-06, so this note
does not ask whether to build it. It asks how:

- which crates form the shared runtime, and which are modules loaded on
  use;
- what the seam between them is;
- how a module is found, checked, loaded and reported;
- what each platform allows;
- in what order to build it.

Static linking with tree shaking ([14-tree-shaking.md](14-tree-shaking.md))
stays as a build choice. [Note 17](17-size-tiers.md) says which size tiers
use which, and has an issue for each step here that is not built. Every number
here comes from a run on this machine, with the commands in the appendix.
Cited facts name their source.

## The answer in one table

| Question | Answer |
|---|---|
| What a program is | A small executable, the shared runtime `libljos_dylib<hash>.so`, the Rust standard library `libstd<hash>.so`, and, under `lib/ljos/`, one library per module and a manifest. A static build (`bundle` without `--dylib`) is still one file. |
| What the runtime holds | The `ljos` facade with a minimal program's features (`shell`): the engine, QuickJS, Quick, Controls with the Basic style, text, accessibility, the shell with egui, wgpu and the window system. Measured as one `dylib`: 96.32 MB stripped, 35.6 MB under gzip -9, with 38,576 exported symbols (§1.3). |
| What a module is | A crate that registers a QML module, or a subsystem behind one, built as a Rust `dylib` against the runtime. The first are Lottie, the compiler, the small import modules, PDF and media. Then comes the web engine, and then Quick3D with physics and the inspector. |
| The seam inside a set | A Rust `dylib`, built by one toolchain in one build as one versioned set. A `#[repr(C)]` header in each module carries the set's id. The loader reads the header before it calls any Rust function. |
| The seam for third parties | Not in the first steps. When it comes, it is a narrow hand-written `extern "C"` table, versioned by a number, that describes types as the derive already does. It is not `abi_stable`, which last released in 2023-10, and not `stabby`, whose format is still changing major versions. Untrusted code is a wasm component or IR, never native. |
| When a module loads | The first time a compiled file imports one of its URIs: in `Engine::check_imports`, and in the compiler's type oracle when the compiler runs on the device. A program built from a directory knows its static imports, so it can load them while the window opens. |
| What is reported | One log line per load, `Engine::loaded_modules()`, an inspector tool `modules`, and the Observer's list. Each entry has the URI, the library, the set id and the load time. |
| When a module unloads | Never. A Rust `dylib` with thread-local destructors and `'static` metadata cannot be safely closed. A loaded module costs nothing while idle. |
| Measured cost of a load | Opening the whole 96 MB runtime takes 8.9–10.2 ms warm (41 ms the first time) and adds 14.8 MiB RSS. A program on the runtime spends about 0.7 ms in the dynamic linker, against 0.15 ms static. A module is a fraction of the runtime's size (§1.6). |
| Measured benefit | Two programs on one runtime take 100.2 MB of disk against 117.9 MB static, and 36.1 and 42.5 MiB PSS against 41.7 and 45.6 MiB. Three take 29.2–34.5 MiB each against 40.0–46.0 MiB. One program alone costs more, 11–15 MiB PSS and about 40 MB of disk, because a shared library keeps everything any program could call. Step D1b shrinks that (§1.3, §1.7). |
| iOS | Static, or the same set as embedded frameworks that load at launch. Nothing is downloaded. A user's changes run as IR, as today. |
| The web | ljos-web already splits its wasm. The compiler is its own 4.86 MB file, fetched when an edit begins. The manifest gives its URIs to the same loader interface. |

## How to read the numbers

- **Measured** numbers come from this machine at `904b4e60b`, with the
  commands in the appendix. Sizes are of stripped files, in decimal MB, and
  memory is in MiB.
- **Cited** numbers come from [BENCHMARKS.md](../BENCHMARKS.md) and from
  note 14, named where used.
- The spike that made the dynamic builds was thrown away after it was
  measured. Its parts are in the appendix so the build lanes can make them
  again.

## Machine and method

- **Machine.** An AMD Ryzen AI Max+ 395 (x86-64, about 4.6 GHz under
  load) running Linux 7.2, and rustc 1.98.1.
- **Static builds** use the `release` profile, with thin LTO as the
  workspace sets it.
- **The `dylib` comparison** uses `release` without LTO, because LTO cannot
  cross a `dylib`. Static builds under that profile are measured too, so the
  two can be compared fairly.
- **Programs** are `bench/hello` (one `Item`) and the corpus demo
  `calqlatr`, built by `mise run bundle`. They run headless.
- **Sizes** come from `bundle --report`: stripped, and gzip -9.
- **Memory** is read from `/proc` once a program is idle.
- **Start-up** runs 7 times, and the tables give the median and the range.

## 1. Where the bytes and the memory are

### 1.1 A static program, and what each option adds

`mise run bundle bench/hello --profile release --report`, then one build per
`--with` option. Each row is the stripped executable.

| Program | Stripped | gzip -9 | Added to hello |
|---|---|---|---|
| hello (`shell` features only) | 58.68 MB | 22.57 MB | — |
| hello `--with user-qml` (the compiler) | 67.31 MB | 26.03 MB | +8.63 MB |
| hello `--3d` (Quick3D, physics) | 63.63 MB | 24.40 MB | +4.95 MB |
| hello `--with media` (with audio) | 68.63 MB | 26.52 MB | +9.95 MB |
| hello `--with pdf` | 64.66 MB | 24.99 MB | +5.98 MB |
| hello `--with lottie` | 59.01 MB | 22.72 MB | +0.33 MB |
| calqlatr (corpus demo) | 59.17 MB | 22.76 MB | +0.49 MB |

`--with webengine` was not measured here (§1.6 has it as a module). Its build script needs `libcef.so`,
which is a 1.48 GB library of its own already.

Where hello's 58.68 MB go, by the size report's symbol families:

| Family | MB | Family | MB |
|---|---|---|---|
| engine core | 11.73 | wgpu | 2.12 |
| D-Bus, accessibility, platform, egui | 8.01 | Rust std | 1.95 |
| other | 7.17 | script engine (QuickJS) | 1.68 |
| unwind tables | 6.23 | network, TLS, storage | 1.38 |
| text and fonts | 3.47 | images | 0.99 |
| Lottie, SVG, vector | 2.93 | 3D and physics | 2.34 |

Every program carries 2.34 MB of 3D and 2.93 MB of vector code, even when it
uses neither. Tree shaking (note 14) aims at that inside one file. Modules
aim at it across files.

### 1.2 The `ljos` command

The release `ljos` binary is 192.4 MB, and 148.0 MB stripped. Its largest
families:

| Family | MB | Family | MB |
|---|---|---|---|
| engine core | 20.61 | codecs | 6.80 |
| other | 16.23 | Rust std | 6.16 |
| unwind tables | 14.10 | text and fonts | 5.23 |
| compiler and parser | 12.03 | network, TLS | 3.87 |
| D-Bus, accessibility, platform, egui | 10.10 | Lottie, SVG | 3.48 |
| dev tooling (BDD, MCP, bench) | 9.86 | images | 3.38 |
| 3D and physics | 8.28 | wgpu | 2.76 |

Every test binary and tool that links the toolkit statically carries most of
this again. That is the disk the user wants back (step D8).

### 1.3 The runtime as one Rust `dylib`

The spike built a crate, `ljos_dylib`, that was `crate-type = ["dylib"]`
and `pub use ljos::*`, with hello's features (`shell`). hello and calqlatr
linked against it, which links `libstd` dynamically too. The `spike` profile is
`release` without LTO, because LTO cannot cross a `dylib`. The same
programs built static under that profile measure 58.38 MB and 58.87 MB, so
dropping thin LTO alone costs nothing measurable.

| File | Stripped | gzip -9 |
|---|---|---|
| `libljos_dylib-51f60f4e1e25a56c.so` | 96.32 MB | 35.6 MB |
| `libstd-64f5f36fb0927694.so` | 1.21 MB | — |
| hello's executable | 1.11 MB | 0.40 MB |
| calqlatr's executable | 1.60 MB | — |

**The shared runtime is 64 % bigger than a static program with the same
features.** Its `.text` is 57.6 MB against the static program's 38.1 MB. Its
other large sections are `.rodata` 15.1 MB, `.eh_frame` 7.7 MB,
`.dynstr` 4.35 MB, `.rela.dyn` 3.5 MB, `.data.rel.ro` 2.7 MB and
`.dynsym` 0.94 MB. It exports 38,576 dynamic symbols.

The reason is that the linker keeps what any program might call, not what
one program does call. A static link drops every function `main` cannot
reach. A `dylib` must keep every public item of every crate in it, every
generic instance those items use, and a symbol for each. Step D1b shrinks
that surface (§7).

The names carry cargo's metadata hash, in the file name, the `SONAME` and
each executable's `NEEDED`. That hash is a set's identity on disk, so two
sets can be installed side by side, and the layout keeps the names as cargo
makes them (§2.1).

### 1.4 One program alone

Headless, 7 runs each, median [range]. "To idle" is the CPU time and wall
time until the process's CPU time stops changing for 400 ms. Memory is read
from `smaps_rollup` at idle.

| Program | CPU to idle | Wall to idle | RSS | PSS (file, anon) |
|---|---|---|---|---|
| hello, static, release | 120 ms [100–140] | 106 ms [82–172] | 50.8 MiB | 47.0 (34.6, 12.5) |
| hello, static, no LTO | 110 ms [100–120] | 93 ms [77–160] | 50.5 MiB | 42.6 (30.2, 12.6) |
| hello, on the runtime `dylib` | 120 ms [110–120] | 148 ms [92–229] | 66.0 MiB | 57.9 (44.2, 13.8) |
| calqlatr, static, release | 130 ms [120–150] | 144 ms [93–201] | 59.5 MiB | 47.6 (31.6, 16.0) |
| calqlatr, on the runtime `dylib` | 140 ms [140–160] | 152 ms [113–234] | 74.7 MiB | 62.7 (45.5, 17.2) |
| hello `--with user-qml`, empty user directory | 110 ms [90–150] | 93 ms [72–158] | 56.3 MiB | 45.1 (32.4, 12.8) |

- **Alone, a program on the shared runtime uses more memory:** RSS
  +15.2 MiB for both programs, and PSS +10.9 MiB (hello) and +15.1 MiB
  (calqlatr). Almost all of it is file pages: the touched code is spread
  over a bigger file, so more pages are touched for the same work.
- **CPU to idle is the same within the ranges.** Wall time to idle is
  higher, with wider ranges.
- **The dynamic linker's own work is small.** `LD_DEBUG=statistics`, warm:
  - the `dylib` hello does 19,896 symbol relocations and 129,475 relative
    ones in about 3.1–3.2 M cycles, which is 10.2 M cycles cold;
  - the static hello does 1,084 and 100,873 in about 0.71 M cycles, 4.08 M
    cold.

  At this CPU's ~4.6 GHz, that is about 0.7 ms against 0.15 ms.
- **The compiler linked in costs a lone program 5.5 MiB more RSS at idle,**
  even with no user file to compile (56.3 against 50.8 MiB). The `compiler`
  module (D4) takes that off every program whose user has not changed it.

### 1.5 Several programs at once

The case a shared runtime is for. The programs were started together and read
once they were all idle. "Runtime share" is the `dylib`'s own Rss and Pss
from `smaps`.

| Run | Program | RSS | PSS | Runtime share (Rss / Pss) |
|---|---|---|---|---|
| two static | hello | 52.8 MiB | 41.7 MiB | executable 29.9 / 29.9 |
| two static | calqlatr | 56.7 MiB | 45.6 MiB | — |
| two on the `dylib` | hello | 62.9 MiB | 36.1 MiB | 42.1 / 22.7 |
| two on the `dylib` | calqlatr | 72.1 MiB | 42.5 MiB | 43.5 / 24.1 |
| three static | hello, calqlatr, hello | — | 40.0, 46.0, 40.7 MiB | — |
| three on the `dylib` | hello, calqlatr, hello | — | 29.2, 34.5, 29.3 MiB | hello: 43.9 / 16.6 |

- **Static executables share nothing with each other.** Each one's file
  pages count in full (Rss = Pss, about 30 MiB), even for two copies of the
  same program built separately.
- **With two programs, the shared runtime already wins:** PSS 36.1 and
  42.5 MiB against 41.7 and 45.6 MiB static. With three, 29.2–34.5 MiB
  against 40.0–46.0 MiB, a third less per program.
- **Disk breaks even at the second program.** hello and calqlatr static
  take 58.68 + 59.17 = 117.85 MB. On the runtime they take 96.32 + 1.21 +
  1.11 + 1.60 = 100.24 MB. Each further program costs its executable, a
  megabyte or two, instead of about 59 MB.

### 1.6 Opening a library

Opening a library with `dlopen(RTLD_NOW | RTLD_LOCAL)` from a small host
process, warm unless noted:

| Library | Time | RSS added |
|---|---|---|
| the whole runtime `dylib`, stripped (96 MB) | 8.9–10.2 ms; 41.4 ms the first time | +14.8 MiB (file 11.6, anon 3.2) |
| `libQt6Quick` | 13–16 ms | +20.2 MiB |
| Quick3D's runtime renderer library | 14–18 ms | +28.8 MiB |
| `libcef.so` (1.48 GB) | 15–24 ms | +53.5 MiB |

- Cold first loads of the Qt libraries took 71 ms and 62 ms.
- `RTLD_NOW` measured the same as `RTLD_LAZY` within the noise.
- A module is a fraction of the runtime's size, so its open costs a fraction
  of the 9–10 ms. D2 measures the Lottie module, and D4 the compiler.
  As built (D2, x86_64 Linux, the `dylib` profile, stripped), the Lottie
  module (`lib/ljos/libljos_lottie.so`) is 0.44 MB, 0.19 MB under gzip -9.
  Its open, header check and `register` take 0.2–0.8 ms (the
  `ljos.modules` log line). A program importing it has about 0.8 MB more
  RSS than one that does not (0.1–1.5 MB over six runs), 180–330 kB of
  it the module's own pages. The runtime is 97.15 MB with or without the
  module beside it, and so is the program, 1.11 MB: Lottie was
  never in the runtime, it was linked into each program that named it,
  and now none links it. `mise run bundle <dir> --dylib --with lottie
  --report` weighs it again.
  As built (D4, x86_64 Linux, the `dylib` profile, stripped), the
  compiler module (`lib/ljos/libljos_compiler.so`) is 14.91 MB, 5.71 MB
  under gzip -9 (`mise run bundle <dir> --dylib --with user-qml
  --report`, in `<out>.size/libljos_compiler.so.size.json`). The oxc
  parser is 1.64 MB of it, unwind tables 1.58 MB, `qml_compat` 0.82 MB,
  `ljos_ir` 0.45 MB and `ljos_front` 0.43 MB.
  - **The runtime and the program:** with user-qml the runtime is
    97.72 MB (36.16 MB under gzip -9) against 97.31 MB (36.01 MB)
    without, 0.40 MB for the user layer's watch and registry. The program
    is 1.13 MB against 1.12 MB, 7.6 kB more. The set is 114.96 MB
    (42.77 MB) against 99.65 MB (36.91 MB). Neither the program nor the
    runtime links the compiler: `readelf -d` names only
    `libljos_dylib<hash>.so`, `libstd<hash>.so`, `libgcc_s` and `libc`
    for the program, and `nm -D --defined-only` finds no `ljos_compiler`,
    `ljos_front`, `ljos_syntax` or `oxc_` symbol in either (the same
    pattern finds 372 in the module).
  - **The static program** built with `--with user-qml` is 43.26 MB
    against main's 43.24 MB, 19 kB (0.04 %) more. The compiler and parser
    are the same (6 bytes apart); the rest is the seam: `EngineOracle` in
    its own crate, `install_layer`, the shell's watch.
  - **The load on the first file:** 0.8–1.2 ms from the open to the
    `ljos.modules` line `module "compiler" loaded from
    lib/ljos/libljos_compiler.so in … ms`, and 21–27 ms from writing the
    user's first file to its item shown, which a static program takes
    25–36 ms for (six runs each, `packed-app --headless --user-dir=DIR`).
  - **RSS before and after:** with an empty user's directory the
    program of the set is idle at 60.2–64.3 MiB, and `/proc/<pid>/maps`
    names no `libljos_compiler` (all twelve runs). After the first file
    it is at 80.0–84.6 MiB, 19.9–20.5 MiB more: 10.6–11.2 MiB anonymous,
    the compile itself, which the static program pays too (+10.4–11.1
    MiB anonymous, 47.8–52.8 MiB before, 60.1–64.9 MiB after), and
    9.3–9.4 MiB of the module's file pages, clean and shared with every
    other program of the set that has loaded it. At rest the set's
    program uses about 1.6 MiB more anonymous memory than the static
    one. Idle CPU is 0.0 % over 5 s before and after the first file.
  As built (D5, x86_64 Linux, the `dylib` profile, stripped, `--shake
  none`), against main at `399d56b2fb`. On main each of these parts was
  linked into every program that asked for it, not into the runtime. The
  second column is what that added to a 1.16 MB program:

  | Part | In the program, before | Its library | gzip -9 |
  |---|---|---|---|
  | local storage (SQLite) | 2.24 MB | 2.37 MB | 1.21 MB |
  | JSON model | 0.24 MB | 0.31 MB | 0.13 MB |
  | positioning | 0.19 MB | 0.29 MB | 0.11 MB |
  | folder list | 0.16 MB | 0.22 MB | 0.09 MB |
  | XML list model | 0.16 MB | 0.21 MB | 0.09 MB |
  | timeline | 0.16 MB | 0.21 MB | 0.08 MB |

  - **The program** with all of them and Lottie is 1.16 MB, the size of
    one with none, against 4.26 MB. The runtime is 94.52 MB against
    94.44 MB, 74 kB more.
  - **A library costs 0.05–0.13 MB more** than the same code linked into
    one program, so the five small ones pay from the second program that
    uses them. They are libraries all the same: a file a user or an agent
    changes may import one, and the program need not be built again.
  - **The load** takes 0.1–0.3 ms at the median (the `ljos.modules` log
    line, 14 runs each), 2.4 ms at the slowest.
  - **Memory:** a program that imports none of them maps none, and its
    private memory is that of main's (10.35 MiB against 10.33 MiB). One
    that imports a part maps 188–260 kB of its library, 16–48 kB of it
    private, and has 32–52 kB more private memory than the same program
    on main, which has the part linked in.
  - **PDF** was in the runtime of a set that asked for it, which every
    program of the set maps: 102.82 MB against 94.44 MB. Its library is
    8.58 MB (3.24 MB compressed) and the runtime 94.60 MB with it or
    without, so a set with one program that uses it is 0.36 MB larger and
    every other is 8.2 MB smaller. It loads in 1.1 ms (0.9–1.4, the median
    of seven). A program that imports none of it has 10.34 MiB of private
    memory, against 10.83 MiB with PDF in its runtime. One that imports
    `QtQuick.Pdf` maps 2.8 MiB of the library, 0.5 MiB of it private, and
    has as much private memory as before (11.99 MiB against 11.96 MiB).
  - **Media** (D6, against main at `efc0c738bc`) was in the runtime of a set
    that asked for it as well: 107.01 MB, against 94.47 MB in a set without
    it. Its library is 11.46 MB (4.48 MB compressed). The runtime beside it
    is 95.73 MB: the codecs turn on every format of the `image` crate, and
    the runtime links that crate for both. So a set with one program that
    plays something is 0.18 MB larger, every other program of it maps
    11.3 MB less, and a set without media is 12.5 MB smaller. Only the
    library needs `libasound`. It loads in 1.6 ms (1.2–2.0, the median of
    seven). A program that imports none of it has 10.34 MiB of private
    memory, against 10.64 MiB with media in its runtime. One that shows a
    video maps 4.7 MiB of the library, 0.25 MiB of it private, and has as
    much private memory as before (13.77 MiB against 13.76 MiB). The first
    picture of a video comes 50 ms after the start (44–65, the median of
    fifteen), against 55 ms (43–69) with media in the runtime and 44 ms
    (39–58) in a static program. The three ranges overlap.
  - **The web engine and WebRTC** (D6b) were in no program `ljos bundle`
    built: a file that imported one was built without it, and without a word.
    The web engine's library is 2.19 MB (0.78 MB compressed), and Chromium
    is 377 MB beside it in `lib/cef/`, 278 MB of it `libcef.so`, stripped.
    The runtime is as large with it as without (82.47 MB and 82.48 MB, for a
    program shaken by types). Opening it opens libcef: 25 ms (17–66, the
    median of fifteen on a loaded machine), at the first import. A program
    that shows no page maps none of it, and has 7.6 MiB of private dirty
    memory against 49 MiB with a page. The page has loaded 526 ms after the
    start (409–881), against 523 ms (319–994) in a program linked against
    libcef. WebRTC's library is 7.61 MB (2.99 MB compressed). It links the
    media library rather than carry the codecs again, because a track's
    `Camera` and `AudioOutput` are that library's objects.
  - **Quick3D and physics** (D7, against main at `724fb3383d`): 3D was in the
    runtime of a set that asked for it, and wgpu with it, which every program
    of the set maps: 106.65 MB, against 94.63 MB in a set without. Its types
    were in each program that used them as well, 4.21 MB against 1.16 MB. The
    runtime is 93.97 MB now, with 3D in the set or without (93.94 MB). The
    library is 15.59 MB (5.53 MB compressed) and the physics, which a set left
    out without a word, 5.25 MB (2.12 MB compressed). So a set with one
    program that shows a scene is as large as before, and every other program
    of it maps 12.7 MB less.
    - **What wgpu costs, and whose it is.** With the runtime drawing its
      windows with it where GL cannot be had (`--with wgpu`), the runtime is
      102.71 MB and the library 7.32 MB: 8.7 MB more in the one and 8.3 MB less
      in the other. On Linux it is the library's, since GL draws the windows.
      A program its users change has it in the runtime.
    - **The load** takes 2.1 ms (1.5–2.6, the median of fifteen).
    - **Memory:** a program that shows no 3D has 10.35 MiB of private memory,
      against 11.16 MiB with 3D in its runtime. One that shows a cube maps
      10.9 MiB of the library, 0.5 MiB of it private, and has as much private
      memory as before, headless (26.1 MiB both) and in a window on a Radeon
      8060S (42.3 MiB both).
    - **The first frame** of the cube, in a window drawn with GL on that GPU,
      comes 124 ms after the start (90–233, the median of fifteen on a loaded
      machine), against 122 ms (88–220) with 3D in the runtime, and 123 ms
      (86–214) in a static program. The ranges overlap.

### 1.7 What the numbers say

- A shared runtime pays off with the second program on a machine, on disk
  and in memory, and more with each one after.
- Alone, a program on it costs about 11–15 MiB more PSS and about 40 MB more disk
  than a static build. That is the export surface of §1.3. Step D1b shrinks
  it, and the static build stays for a program that ships alone.
- The large optional parts weigh 5–10 MB each in every program that links
  them (§1.1), whether or not it uses them. As modules they are a file on
  disk, mapped only by a program that imports them.

## 2. The library layout

### 2.1 What is in the runtime

The runtime is what every program runs before it shows its first frame. It
is the `ljos` facade with the features of a minimal program (`shell`), built
as one `dylib`:

- the engine, the reactive graph, the IR, and the JS host (QuickJS);
- `ljos_quick`, `ljos_controls` with the Basic style, and `ljos_platform`;
- text (parley, skrifa, harfrust), layout and accessibility (AccessKit);
- the shell with egui and its painter, which is GL on Linux, and the window
  system (winit, the Wayland and X11 clients).

wgpu was in the runtime when this note was written, as B0 drew with it. On
Linux GL draws since #2005, so a set's runtime has wgpu only when it was
built `--with wgpu` or for programs their users change. Quick3D's library
brings wgpu otherwise (D7). Cargo builds both in one run, so there is never a
second copy: what the runtime has, the library takes from it.

One runtime library, not one per crate. Splitting the core into many shared
libraries would add PLT calls and relocations between crates that always
load together. Every program needs every core crate, so finer pieces save
nothing. The runtime's internal crate boundaries stay cargo's business.

### 2.2 What is a module

A module is something some programs use and others do not, at a size worth
a file of its own. Measured sizes are in §1.

| Module | Crates | Loads on | Added to a static program (§1.1) |
|---|---|---|---|
| `compiler` | `ljos_compiler`, `ljos_front`, `ljos_syntax`, the oxc fork, the user-QML host in `ljos_dev` | The user's first file, or the first edit (`user-qml`); `Qt.createQmlObject` on text | +8.63 MB |
| `quick3d` | `ljos_quick3d`, `ljos_3d`, `ljos_quick3d_physics`, `ljos_physics` | `import QtQuick3D…` | +4.95 MB |
| `media` | `ljos_media` and its codecs (FilmCraft) | `import QtMultimedia` | +9.95 MB (with audio) |
| `webengine` | `ljos_webengine` (glue to `libcef.so`, which is already a library of its own) | `import QtWebEngine` | 2.19 MB, and `libcef.so` with its files 377 MB in `lib/cef/` |
| `webrtc` | `ljos_webrtc`, with libopus and ring; `ljos_media` from the media library, which it needs | `import Ljos.WebRtc` | 7.61 MB |
| `pdf` | `ljos_pdf` and hayro | `import QtQuick.Pdf`; a picture that is a PDF document, by its bytes | +5.98 MB |
| `lottie` | `ljos_lottie` | `import Qt.labs.lottieqt` | +0.33 MB |
| small import modules | `ljos_xml`, `ljos_jsonmodel`, `ljos_localstorage`, `ljos_folderlistmodel`, `ljos_timeline`, `ljos_positioning` | their imports | tens of KB each. Each is a module for the rule's sake. Several may share one file if a measurement shows the file count matters. |
| native styles | `ljos_styles`' macOS, iOS, Windows, Material and FluentWinUI3 parts | `QtQuick.Controls.<Style>` | per style |
| `inspector` | `ljos_dev`'s MCP inspector and `ljos_mcp_core` | `--inspect`, `LJOS_MCP` | dev builds only |

A program's own native types live in its executable, or in a module of its
own built the same way. The rule is the same for the program as for the
toolkit.

### 2.3 Dependency rules

1. **A module depends on the runtime and on modules it names.** For example,
   `quick3d` and physics. It never depends on a sibling it does not name.
   Cargo enforces this, because a module crate's dependencies are its only
   path to symbols.
2. **The runtime never names a module crate.** It reaches a module only
   through what the module registers: types in the engine's registry, items
   through the facade's hooks (`register_paint_item` and the rest), and the
   shell's extension points (§3.4). This rule is new. Today `ljos_shell`
   names `ljos_3d`, `ljos_media`, `ljos_webengine` and `ljos_dev` behind
   features. Each step of the plan moves one of those behind a registered
   hook.
3. **The parser is in exactly one module.** Crate rule 1 (the parser is the
   application's choice) now has a run-time meaning. A program that lets its
   users change it ships the `compiler` module and loads it when a change
   comes. One that does not, does not ship the file.
4. **egui and wgpu stay where they are.** egui stays in `ljos_egui`,
   `ljos_shell` and B0, and those are in the runtime. A module that draws
   writes render ops, as `ljos_lottie` already does. `quick3d` writes a
   scene and never sees a device (ARCHITECTURE §7.8). What draws the scene, which does
   see a device, is the module's (D7); the shell keeps its GL context and
   its wgpu device, and hands them over through `ljos_render::scene3d`.
5. **One set, one build.** The runtime and its modules are built in one
   cargo invocation with one toolchain and one profile. A module from
   another build is refused (§3.2).

## 3. The seam

### 3.1 Inside a set: Rust `dylib`

The runtime and the toolkit's modules are Rust `dylib`s. The Rust reference
calls a `dylib` "a dynamic Rust library", as opposed to a `cdylib`, which is
"used when compiling a dynamic library to be loaded from another language".
Rust gives no layout guarantee for its default representation. The Rust
reference says the layout of its default representation "can be changed
with each compilation". So a `dylib` is only safe against the build it was
compiled with. That is what a set is.

Why a Rust `dylib` and not a C seam inside the set:

- **No wrapper.** A module calls `Engine::register_module`, `module!` and
  `register_paint_item` exactly as it does linked statically. `ljos_lottie`
  builds as a module with no source change (§3.4). It just becomes a
  `dylib`.
- **No cost on a call.** A call into the runtime is a call through the PLT,
  with no marshalling and no boxing of `MetaObject` tables.
- **One type system.** The `'static` `MetaObject` a module's derive makes is
  the same type the engine's registry holds.

What it costs, all measured in §1:

- `libstd<hash>.so`, 1.21 MB, ships beside the runtime, and each
  executable and module links against it dynamically;
- there is no LTO across the runtime boundary, which measured as no loss
  against thin LTO (58.38 against 58.68 MB);
- the runtime keeps everything any program could call. It is 96 MB against
  a static program's 59 MB, and a lone program touches 11–15 MiB more of it
  (§1.3, §1.4). D1b shrinks it.

Bevy ships a `dylib` re-export crate (`bevy_dylib`) for faster development
builds. Its guide says "Shipping your game with dynamic linking enabled is
not recommended". Ljós ships it anyway, for a reason Bevy does not have:

- several programs on one machine share one runtime;
- the parts are large and loaded by only some programs;
- the toolkit and its modules are released together, as Qt's libraries are.

### 3.2 The set's id, and the check before any Rust runs

Nothing at run time checks that two Rust `dylib`s came from the same build.
The dynamic linker resolves symbols by their mangled names. Those carry
cargo's crate disambiguator, which comes from the package and its features,
not from the source. So a changed struct with an unchanged name links and
then corrupts memory.

Each set therefore gets an id, and each module a header the loader reads
first:

```rust
#[repr(C)]
pub struct ModuleHeader {
    magic: [u8; 8],          // b"LJOSMOD\0"
    header_version: u32,     // 1
    set_id: [u8; 32],        // the runtime's id, as the module was compiled against it
    uris: *const UriList,    // the module URIs it registers (repr(C))
    register: unsafe fn(&Engine), // called only when set_id matches
}
#[unsafe(no_mangle)]
pub static LJOS_MODULE: ModuleHeader = …;
```

- **The set id is a `const` in the runtime.** A module reads it at compile
  time, so its value is copied into the module. The runtime compares the
  header's copy with its own before it touches `register`.
- **The id is a BLAKE3 hash** of:
  - `rustc -vV`;
  - the target and the profile;
  - the runtime's enabled features;
  - the digests of the runtime crates' sources.

  A build script computes it and reruns when any of them changes.
  As built (D2), `ljos_dylib`'s `build.rs` hashes every crate of the
  workspace, the vendored crates, the manifest and the lockfile, not
  only the runtime's crates. Which crates the runtime is built from is
  cargo's resolve, and a build script cannot read it without running
  cargo again. A change to a tool crate then costs a relink of the set,
  and never a stale id. Cargo gives a build script neither the profile's
  name nor its `lto` and `codegen-units`, so the hash also takes the name
  of the directory cargo runs the script in, which is a hash of those.
- **The runtime exports the id too,** as `LJOS_RUNTIME` (a
  `RuntimeHeader`: magic `LJOSRUN\0`, version, id). The loader finds the
  runtime library it runs in with `dladdr` and reads that symbol. A
  program linked statically has no `LJOS_RUNTIME`, and so loads no
  modules: everything it can import is linked in.
- **`ljos_dylib::export_module!(register, "Qt.labs.lottieqt")`** writes a
  module's header. The header types live in `ljos_engine`
  (`module_header.rs`), so the engine reads them without depending on
  `ljos_dylib`.
- **A mismatch is an error, not undefined behaviour.** The message is
  "module "…" was built for another runtime" (`runtime-modules.feature`).
  Undefined symbols, the dynamic linker's own check, are a second line and
  are reported with `dlerror`'s text.
- **The header is checked after the library's initialisers have run.**
  `dlopen` runs a library's `.init_array` before it returns, so the
  header can only be read once that code of the other build has run. Two
  checks come before it. The manifest's `set` must be the runtime's id,
  so a whole `lib/ljos/` of another build is refused before anything is
  opened. And a module built with other features than the runtime
  `NEEDED`s a `libljos_dylib-<hash>.so` of another hash, so the dynamic
  linker refuses it, and the loader reports that as "was built for
  another runtime" with `dlerror`'s text. The header catches the case
  left: the same features and another build, where the names match and
  the code does not. Closing that gap would need the header outside
  the library (in the manifest alone), which a copied file would not
  keep honest.

`register` is a Rust-ABI function pointer in a `repr(C)` struct. That is
sound only once `set_id` matched, and the loader never calls it before
then.

### 3.3 For modules built outside the set: a C table, later

A third party building a module with another toolchain, or against an older
runtime, needs a stable ABI. The candidates:

| | What it is | State (crates.io) | Fit |
|---|---|---|---|
| hand-written `extern "C"` | `#[repr(C)]` tables of function pointers and plain data | — | **Recommended.** The surface a module needs is already data: a `MetaObject` is a table of properties, signals and methods with function pointers. A versioned C mirror of it, plus a paint-op writer, is small. A macro can generate it from the same derive. |
| `abi_stable` | Rust-to-Rust FFI "with load-time type-checking" | 0.11.3, released 2023-10-12, none since | No. It is not maintained, and it would put its types in Ljós's public surface. |
| `stabby` | "A Stable ABI for Rust with compact sum-types" | 72.1.16, released 2026-07-20; docs.rs's build of it failed | Not now. It is maintained, but its version number moves by majors, and the stable surface would follow it. |
| wasm components | sandboxed, any language | wasmtime precompiles `.cwasm`. Pulley runs without a JIT, with "a performance penalty" | For untrusted modules, with plugins' sandbox tier (ARCHITECTURE §16 and its decision D5). Not for the toolkit's own modules. |

This is not in the first steps. ARCHITECTURE §16 keeps plugins trusted in
v1. The first third-party need is a program's own native types, and those
build inside the program's set.

### 3.4 Where the runtime meets a module today, and what changes

| Part | Today | As a module |
|---|---|---|
| Import modules: Lottie, XML, JSON model, local storage, folder list, timeline, positioning, media | `pub fn register(&Engine)`, called by the program (`examples/packed-app/src/modules.rs`) | The same function, called by the loader through the header. No source change (built: D2, D5, D6). Media has no per-frame hook in the shell: its `register` gives the engine the painter of a `VideoOutput`. |
| The compiler (`user-qml`) | `#[cfg(feature = "user-qml")]` in `ljos_shell` (`user.rs`, `roots.rs`, `lib.rs`). `ljos_dev::UserQml` and `UserSession`. `EngineOracle::from_engine` feeds the compiler the engine's types. | The configuration (`UserQml::dir`) moves into the runtime. The behaviour goes behind a hook the module registers, a `UserLayer` trait object the shell calls. The shell starts watching the directory, and loads the module when the directory first has a file. |
| Quick3D | `ljos_shell`'s `quick3d` feature (`scene3d.rs`, `gl_scene3d.rs`). `ljos_egui`'s `quick3d` feature. | Both features are gone (D7). The scene types register as before, and `register` gives the process what draws a scene (`ljos_render::scene3d::set_painter`), which the painters ask for when a view is drawn. |
| Web engine | `ljos_shell` feature `webengine` | Gone (D6b): the types register, and so does what is left to do at the end (`ljos_platform::at_end`). There was no per-frame hook. |
| A missing module | `Engine::check_imports` says "module "X" is not installed", with a hint from `register_module_hint` | `check_imports` first asks the loader (§4). In a set, the manifest names the modules. The hint stays for a static program, which has no manifest, to name the feature it was built without. |

## 4. Finding, loading, reporting

### 4.1 The manifest and the search path

The build writes `lib/ljos/modules.json` beside the modules:

```json
{ "set": "<hex id>",
  "modules": [
    { "name": "lottie", "file": "libljos_lottie.so",
      "uris": ["Qt.labs.lottieqt", "Ljos.Lottie"], "needs": [] },
    { "name": "xml", "file": "libljos_xml.so",
      "uris": ["QtQml.XmlListModel"],
      "types": ["Ljos.Models.XmlListModel", "Ljos.Models.XmlListModelRole"], "needs": [] },
    { "name": "quick3d", "file": "libljos_quick3d.so",
      "uris": ["QtQuick3D", "QtQuick3D.Helpers", "QtQuick3D.Physics"], "needs": [] } ] }
```

- **The runtime reads the manifest once,** when a program first imports a
  module it does not have. It is a few hundred bytes. A program that
  imports nothing beyond the runtime never opens it.
- **`uris` are the modules a library has whole,** under each of their
  names: Qt's and Ljós's.
- **`types` are those it adds to a module the runtime has itself.**
  `Ljos.Models` is the runtime's, and the XML, JSON and folder list
  libraries each add their model to it. The import does not say which
  model a file uses, so it loads none of them; the type does (§4.2).
- **Every set has one,** even one with no modules (`"modules": []`).
  `bundle --dylib` writes it, and a set with a manifest says what it
  carries whether or not a file ever asks.
- **The search order is fixed:**
  1. `lib/ljos/` beside the runtime library. The runtime finds it from its
     own path (`dladdr`, `GetModuleFileNameW`, the bundle on Apple).
  2. `LJOS_MODULE_PATH`, in debug builds only. A release build ignores it,
     as it ignores `LD_LIBRARY_PATH`-style overrides for its own modules.
- **No other directory, and never the current one.** Windows' default DLL
  search includes the current folder. Ljós passes full paths and
  `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS`.
- **The executable finds the runtime by a path relative to itself:**
  an `RPATH` of `$ORIGIN/../lib` on Linux, `@rpath` with
  `@executable_path/../Frameworks` on macOS, and the executable's own
  folder on Windows.

### 4.2 Loading

The loader is a small part of `ljos_engine` (`ModuleLoader`, an
`Engine::extension`), with one platform function (`open(path)`) per OS.
The steps, as built in D2 (`crates/ljos_engine/src/module_loader.rs`):

1. **Find the URI in the manifest.** If it is not there, the old error
   stands: "module "X" is not installed", with a hint if one is
   registered. The manifest's `set` must be the runtime's id, or the
   module "was built for another runtime" before its library is opened
   (§3.2). A library the manifest names that is not on disk is "is not
   installed: its library lib/ljos/… is missing", also before any open.
   What a module `needs` is loaded first, by the same steps, so the
   order is step 4 before step 2.
2. **Open the library.** On Linux this is `dlopen(path, RTLD_NOW |
   RTLD_LOCAL)`. A load that fails is an error carrying `dlerror`'s text,
   and the file it looked for: "is not installed: its library … is
   missing".
3. **Read `LJOS_MODULE`** and check `magic`, `header_version` and
   `set_id`.
4. **Load what it `needs` first,** by the same steps.
5. **Call `register(&engine)`** on the UI thread. This is where every
   module's types are registered today.
6. **Record the load:**
   - the URI and the name;
   - the path;
   - the set id;
   - the time spent in each of open, check and register.

A type a library adds to one of the runtime's modules (`types`, §4.1) is
found the same way, later: when an object of it is first made, or a
script first reads it, and the engine does not have it
(`Engine::load_type`). A script may also work the name out
(`this["Json" + "ListModel"]`): the modules the file imports are asked
in their order, each with its library, so the type is the one it would
be with every library linked in. If the library cannot be loaded, the
error names it, and the log does where a script reads the type and gets
`undefined`: `type "JsonListModel" is not in module "Ljos.Models": module
"jsonmodel" is not installed: its library lib/ljos/libljos_jsonmodel.so
is missing`. A module only a script imports (`.import
QtQuick.LocalStorage as Sql`) is loaded when the script first uses it.

Loading is synchronous on the UI thread when a file being compiled or
loaded imports the module. The file cannot go on without the types. §1
measured what it costs. A program built from a directory knows its static
imports at build time, so `ljos::build` writes them into the program. The
shell can then start `open` on a worker thread while the window is made. A
library open on one thread is visible to all, and `register` still runs on
the UI thread.

`RTLD_NOW`, not `RTLD_LAZY`. Missing symbols then show at load, as an
error, not later as a crash inside a frame. §1 measured no difference in
time between the two.

### 4.3 Unloading

Never, in a process's life. Reasons:

- A module's `MetaObject`s are `'static`. Objects of its types point at
  them, and so may closures in the JS heap.
- Rust `dylib`s register thread-local destructors that `dlclose` does not
  run.

A loaded module costs its mapped pages, and only the touched ones count. It
does no work while idle (below).

### 4.4 0 % CPU when idle

- Nothing scans for libraries, watches `lib/ljos/`, or loads on a timer.
  A load happens because a file imports something, and only then.
- The background open of build-time imports is one task at startup.
- A module's own idle behaviour is the same as linked statically: it is
  the same code.
- The `runtime-modules.feature` scenario "An idle program with modules
  loaded does no work" holds the program to it.

### 4.5 Reporting

- **The log.** One line per load, at the info level:
  `module "Qt.labs.lottieqt" loaded from lib/ljos/libljos_lottie.so in 1.8 ms`.
  The category is `ljos.modules`. A library that registers several URIs
  says `modules "A", "B" loaded from …`. The path is relative to the set
  (the directory above `lib/`), which is where a person looks and what
  stays the same wherever the set is installed. A library from
  `LJOS_MODULE_PATH`, outside the set, is named whole.
- **API.** `Engine::loaded_modules() -> Vec<LoadedModule>` lists the
  module libraries, first loaded first. Each has its name, URIs, path,
  set id, and the time spent opening, checking and registering. The
  runtime itself is not in the list: it is `Engine::runtime_library() ->
  Option<RuntimeLibrary>` (path and set id), `None` for a program linked
  statically. A list of only modules is what a test compares, and the
  runtime is not loaded the way a module is. `Engine::loadable_modules()`
  gives the URIs the set's manifests name, for the compiler (below).
- **The compiler's oracle** treats a URI the manifests name as installed,
  so a file that imports it compiles before the module is loaded. Until
  D4, the types of such a module come from Qt's table, as for any module
  the engine has not registered. A compiler that asks the module itself
  needs the module loaded, which is D4's lazy oracle.
- **MCP.** An inspector tool, `modules`, returns the same list. Every
  capability is an MCP tool first, and `ljos observe` shows it as a tab of
  its own. Each row has the mapped size, from `/proc/self/smaps` on Linux.
  As built (D3): the tool is `app_modules`, named as every inspector tool
  is. It answers `runtime` (path from the set's root, set id and mapped
  size, or `null` when linked statically), `modules` (name, URIs, path,
  set id, `load_ms` with `open_ms`, `check_ms` and `register_ms` beside
  it, mapped size) and `loadable`, the libraries the manifests name that are
  not loaded yet (`Engine::loadable_libraries()`: name, URIs, types added
  to other modules, capabilities, path). They were URIs until D5, when
  several libraries came to add types to `Ljos.Models`: with one of them
  loaded the URI is there, and says nothing of the others. The mapped size is `{rss_kib, pss_kib}`, the sums of
  `Rss` and `Pss` over the library's mappings, read from
  `/proc/self/smaps` only when the tool is called; elsewhere it is `null`
  until D9. The Observer's Modules page sits before Audit, which stays
  the last; it asks when shown and when an `ljos.modules` line comes in
  on the logs `app_watch` already delivers, with no timer. A set's
  program serves the inspector only when built with `--inspector`, so the
  scenario's program is built with `--dylib --inspector`.
- **Errors** are ordinary load errors, `EngineError::Load`. They reach the
  same places as a compile error today: the reload error, the ShellLoader's
  `error`, and the fault sink.

## 5. Per platform

| Platform | Layout | Loading | Signing and policy | Sharing between programs |
|---|---|---|---|---|
| **Linux** | `bin/<app>`, `lib/libljos_dylib<hash>.so`, `lib/libstd<hash>.so`, `lib/ljos/*.so` | `dlopen`, full path, `RTLD_NOW` | none | **Yes.** Programs installed against one set, one package per set (`ljos-runtime-<set>`), map the same files. Measured in §1. |
| **macOS** | `<App>.app/Contents/Frameworks/libljos_dylib<hash>.dylib` and `…/Frameworks/ljos/*.dylib`, with `@rpath` | `dlopen`, full path | Every `.dylib` is signed with the app's Team ID and goes into the notarised bundle. With the Hardened Runtime, library validation accepts libraries signed by the same team. No `disable-library-validation` entitlement is needed for a set that ships inside the bundle. This is from Apple's documentation as generally known. The pages could not be fetched for this note, so step D9 verifies it on the Mac. | Inside one bundle, a main app and its helpers or extensions share one copy. Between bundles, no, unless a set is installed once as a framework, which is not the default. |
| **Windows** | `<app>.exe`, `ljos_dylib-<hash>.dll`, `std-<hash>.dll` and `ljos\*.dll` beside it | `LoadLibraryExW(full path, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR \| LOAD_LIBRARY_SEARCH_DEFAULT_DIRS)` after `SetDefaultDllDirectories`. Microsoft's docs say this eliminates "the most vulnerable directories" from the search. | Smart App Control refuses apps and binaries that are not "signed with a trusted certificate" or known to Microsoft, so every DLL is signed. **Risk to measure in D9:** a PE export table is limited to 65,535 ordinals, and a Rust `dylib` exports every public monomorphisation. The Linux runtime with `shell` features exports 38,576 symbols (§1.3), so a runtime with more features may pass the limit. It may need a `.def` file or a smaller export surface. | Beside one exe only, unless installed into one shared folder. |
| **Android** | `lib/<abi>/libljos_dylib<hash>.so`, `libstd<hash>.so` and module `.so`s in the APK, stored uncompressed and mapped in place | `System.loadLibrary` for the runtime. `dlopen` of modules from `nativeLibraryDir`. | Google Play forbids code downloaded from outside Play. Play Feature Delivery splits are allowed, and Flutter already ships deferred components that way ("split AOT shared libraries as separate SO files", Flutter's docs). Code run by an interpreter is exempt, which is how IR updates work (ARCHITECTURE §12.2). | No, one APK per app. The win is size on install, with feature modules, and memory, because untouched modules are never mapped. |
| **iOS** | **Static by default.** The option is the same set as embedded frameworks in `<App>.app/Frameworks`, signed with the app. | Embedded frameworks load at launch or by `dlopen` of a path inside the bundle. | Native code may not be downloaded (App Review 2.5.2; DPLA §3.3.1(B)). A user's changes run as IR, interpreted, as they do today (goal 1). | Between an app and its extensions (a widget, a share sheet), through one embedded framework. That is the one iOS case dynamic linking pays for. |
| **Web** | ljos-web's wasm files: the runtime's wasm, and per-module chunks. The compiler is `ljos_web_compiler.wasm`, 4.86 MB, 1.38 MB under gzip -9. | `WebAssembly.compileStreaming` on first import. In node, the 4.86 MB compiler compiles in 5.4–6.8 ms and instantiates in 0.5 ms. | The browser's | **Yes**, through the HTTP cache, between pages of one origin. |

## 6. How it fits

### 6.1 Malleable software

Goal 1 says a shipped program may carry the compiler. As a module it
carries it **on disk, not in memory**, until the user changes something:

- A program built with `user-qml` and run by someone who never edits it
  maps none of the parser's pages.
- The first file in the user's directory loads the `compiler` module. On
  this machine that load takes 0.8–1.2 ms, a fraction of the whole runtime's 9–10 ms warm open (§1.6).
- Rule 5 holds more strictly than today. Runtime crates still depend on
  `ljos_ir` alone. The parser now also lives in a file of its own, which a
  program that does not let users change it simply does not ship.

iOS is the exception, as it is for any native code: there the compiler is
linked in, or in an embedded framework, and changes run as IR.

### 6.2 Beating qml6

Qt ships as shared libraries, so qml6's code pages are shared by every Qt
program on the machine. Ljós's static binary cannot share its pages with
another Ljós program, and note 14 measured it at 36 MiB mapped PSS against
Qt's 18. The dynamic layout changes the comparison:

- **Alone,** the runtime's touched pages are 42–44 MiB (§1.5's Rss), more
  than a static binary's 30 MiB. A lone program on the runtime is further
  from qml6 than a static one. That is why the static build stays and D1b
  shrinks the export surface.
- **With two programs,** each pays 22.7–24.1 MiB of the runtime's PSS.
  **With three,** each pays 16.6 MiB. That is level with the 17.5–17.8 MiB
  that BENCHMARKS measured for Qt's libraries. The two were measured in
  different runs, so the comparison is only as close as the setups are,
  and D1's report measures both side by side.
- **Optional parts stay off disk and out of memory** for programs that do
  not import them. Qt's equivalents are separate libraries too, so this
  closes a gap rather than opening a lead. The lead comes from what qml6
  cannot do: start from IR with no QML parsed at start-up, and
  keep the parser out of memory until a user changes something.

### 6.3 Tree shaking

The two serve different builds and do not fight:

- **A static, shaken build** (note 14) is the smallest single file. It is
  the default for iOS and for a lone program shipped as one download.
- **A shared runtime cannot be shaken per program,** because it serves them
  all. Shaking applies at the granularity of modules instead: a program
  whose files never import `QtQuick3D` never loads `quick3d`. Within the
  runtime, note 14's steps S3 to S5 still decide what the runtime carries
  by default, for example whether HTTP is in the core or a module.
- **The reach graph of note 14 (S2) feeds both.** In a static build it
  decides what to link. In a dynamic build it decides which modules to
  open early, and which to ship at all in a program's package.

## 7. Plan

Each step is one PR. Its scenarios leave `@backlog` as its code lands.

| # | Step | What it gives | Depends on |
|---|---|---|---|
| D1 | **The runtime as a shared library on Linux.** A `ljos_dylib` crate (`crate-type = ["dylib"]`, the `ljos` facade's `shell` features re-exported). A `dylib` profile, `release` with no LTO. `mise run bundle --dylib` lays out `bin/`, `lib/libljos_dylib<hash>.so` and `lib/libstd<hash>.so`, with an `RPATH` of `$ORIGIN/../lib` (not a `RUNPATH`, which is searched only for the program's own needs, not for what the runtime and its modules load in turn, and comes after `LD_LIBRARY_PATH`). `bundle --report` weighs each file. packed-app's `--with` list gains `user-qml`, `media` and `pdf`. Three scenarios: the layout, two programs sharing pages, and the static build unchanged. | Measured sharing. The layout that tests and tools move onto. | — |
| D1b | **A smaller export surface.** Measure, then take what pays: a version script that exports only what the set's modules and the facade's public API reach, so `--gc-sections` can drop the rest; `#[inline]` and generic instances that need not cross the boundary; `pub` items of inner crates made `pub(crate)`. The target is a runtime whose file and touched pages are close to a static program's. | A lone program on the runtime close to a static one in memory | D1 |
| D2 | **The loader and the first module: Lottie.** `ModuleLoader`, the header and set id, `modules.json`. `check_imports` and the oracle ask the loader. `Engine::loaded_modules`, the log line, and the error messages. `ljos_lottie` built as `lib/ljos/libljos_lottie.so`. As built: the crate `ljos_lottie_module` wraps `ljos_lottie` in `export_module!`, and `bundle --dylib --with lottie` builds it in the program's cargo run. The scenarios build their set with `--with lottie`, since a set carries only the modules asked for. | A module loaded on import, refused when from another build, and reported | D1 |
| D3 | **The inspector tool and Observer tab.** `modules` in the inspector's tools, with mapped size. A tab in `ljos observe`. As built: the tool is `app_modules`, the tab is Modules before Audit, and the scenario's program is built with `--dylib --inspector` (§4.5). | What is loaded is visible to agents and people | D2 |
| D4 | **The compiler as a module.** `UserQml`'s configuration moves to the runtime, and the `UserLayer` hook goes to the shell. The `compiler` module (compiler, front end, parser, user host) loads on the user's first file. As built: `ljos_engine::user` holds `UserQml`, the `UserLayer`/`UserRun` trait objects and the `UserLayers` registry. A program with `user-qml-module` links only those, a directory watch (`notify`) and `ljos_quick::reload_state`. `ljos_dev::install_layer` registers the layer: a static program calls it at setup (`user-qml`), and the crate `ljos_compiler_module` calls it from `export_module!(provides, register)`. The manifest's `"provides": ["compiler"]` and `Engine::load_capability` find the module. The shell's watch sees the first file, or a run-time compile (`Qt.createQmlObject`), or a file the application loads from its user's `loads_from` directory, and loads it. `EngineOracle` moved to its own crate, `ljos_oracle`, so the module links it without the facade's features. `bundle --dylib --with user-qml` builds the module, and packed-app takes `--user-dir`. Measured (§1.6): the module is 14.91 MB (5.71 MB gzipped), unmapped until the first file, loaded in about 1 ms; the runtime grows 0.40 MB and a static program 19 kB. | Programs users may change stop mapping the parser until they do | D2 |
| D5 | **The small import modules and PDF.** XML, JSON model, local storage, folder list, timeline, positioning and PDF, each a module. `register_module_hint` gives way to the manifest. As built: a crate `ljos_<name>_module` for each part. PDF also `provides` the capability `pdf`, which an `Image` asks for when its bytes are a document (§4.1). `modules.json` also has `types`, for a library that adds a type to a module the runtime has (`Ljos.Models`): it loads when the first object of that type is made (§4.1, §4.2). The hint stays for static programs, which have no manifest. Measured (§1.6): a program with all of them is 1.16 MB against 4.26 MB, and a library loads in 0.1–0.3 ms. | Each program maps only what it imports | D2 |
| D6 | **Media and the web engine.** The shell's `media` and `webengine` hooks become registered ones. FilmCraft's codecs live in `media`, and `ljos_webengine` sits beside `libcef.so`. | The two largest optional parts out of programs that do not use them. Media is built, as the crate `ljos_media_module`; the web engine is step D6b of note 17. Measured (§1.6): the runtime is 12.5 MB smaller without media, whose library is 11.46 MB and loads in 1.6 ms | D2 |
| D7 | **Quick3D and physics.** The scene painter is registered. wgpu goes with it on Linux, where GL draws the windows. | 3D out of every program without it | D2, D6's pattern |
| D8 | **The `ljos` CLI on the layout.** `ljos run` is an executable plus the runtime and every module. Tests, `features:ljos` and the tools build the set once (BUILD-SIZE's part). | One build of the toolkit for all tools. Less disk. | D1–D2 |
| D9 | **macOS and Windows.** Bundle layouts, `@rpath`, `LoadLibraryExW` with fixed search flags, signing the set, the PE export limit. Checked by `cargo check --target`, then run on the Mac. | The layout on both desktops | D2 |
| D10 | **Android.** Module `.so`s in the APK, loaded from `nativeLibraryDir`. Play Feature Delivery for optional modules. | Smaller installs, untouched modules unmapped | D2 |
| D11 | **iOS.** Static by default. An embedded-framework option for apps with extensions. | Shared code between an app and its extensions | D2 |
| D12 | **A C table for third-party modules.** A versioned `extern "C"` mirror of `MetaObject` and the paint hooks, generated by the derive. Wasm components for untrusted plugins with §16's sandbox. | Modules built outside the set | D5, plugin sandbox |
| W1 | **ljos-web.** The manifest's URIs map to wasm chunks, and the loader interface is the same. The compiler chunk is fetched on the first edit. | One module model on all targets | D2 |

## 8. Decisions

- **DECISION: one runtime library, not one per crate.** Every program needs
  every core crate. More files would add relocations and PLT calls between
  pieces that always load together.
- **DECISION: Rust `dylib` inside the set, C tables only for third
  parties.** Inside the set, a C seam would cost a wrapper on every call and
  duplicate `MetaObject`. The set is built by one toolchain anyway.
- **DECISION: the loader checks a `repr(C)` header with the set's id before
  calling any Rust-ABI code.** Mangled names do not change with layouts,
  so the dynamic linker alone cannot catch a module from another build.
- **DECISION: loading is on import, not on a list given by the program.**
  It is the import that needs the types, and the place that already says
  "not installed". A program built from a directory adds an early
  background open of its static imports as an optimisation, not a second
  mechanism.
- **DECISION: modules are never unloaded.** `'static` metadata and Rust's
  thread-local destructors make `dlclose` unsound. An idle module costs
  nothing.
- **DECISION: `RTLD_NOW | RTLD_LOCAL`.** A missing symbol is a load error,
  not a crash in a frame. Measured as no slower.
- **DECISION: no `LJOS_MODULE_PATH` in release builds.** A shipped program
  loads its own set from beside itself, and nothing else.
- **DECISION: the first module is Lottie.** It depends on the facade alone,
  registers with one function, and draws through the facade's paint hook,
  so it needs no new seam. It is also the smallest of the optional parts (+0.33 MB, §1.1), so D2 proves the loader without a large build to wait on. The compiler follows in D4, after
  the loader is proven, because it needs the shell hook.
- **DECISION: the files keep cargo's names.** The runtime's file,
  `SONAME` and each executable's `NEEDED` carry cargo's metadata hash
  (§1.3). Renaming would mean rewriting `NEEDED` after the link. The hash
  already tells two sets apart on disk, so they can be installed side by
  side.
- **DECISION: the shared runtime ships now, and shrinks after.** Measured,
  it already wins from the second program on. Alone, it costs 11–15 MiB
  PSS more than a static program (§1.4). D1b goes after that cost, and the
  static build stays the choice for a program that ships alone.
- **DECISION: iOS stays static by default.** Nothing can be shared between
  iOS apps. The size win comes from tree shaking there.
- **DECISION: this note changes ARCHITECTURE.** The crate rules gain the
  layout and the dependency rules (§2.3). §5.5 gains loading on import
  beside explicit registration. §12.2 and §16 say where modules may come
  from.

## Appendix: how the numbers were made

All runs at `904b4e60b`, with `LJOS_QT_TYPES=none` and rustc 1.98.1.

**Static sizes.** `mise run bundle bench/hello --report --profile release
[--with user-qml | --3d | --with media | --with lottie | --with pdf]`,
and `mise run bundle corpus/qtdoc/examples/demos/calqlatr --report
--profile release`. The figures are the report's `bytes.stripped`,
`bytes.gzip9` and its symbol families. The `ljos` command was built with
`cargo build --release -p ljos_cli --bin ljos` and weighed with the same
size report.

For the spike, packed-app gained features passing `user-qml`, `media` (with
`media-audio`) and `pdf` through to the facade. Those are the build lanes'
first job in D1, because packed-app's `--with` list lacks them today.

**The spike `dylib`.** These parts were thrown away after measuring:

- the crate `crates/ljos_dylib`:

  ```toml
  [lib]
  crate-type = ["dylib"]
  [dependencies]
  ljos = { path = "../ljos", default-features = false, features = ["shell"] }
  ```

  with `src/lib.rs` being `pub use ljos::*;`;
- packed-app's feature `dylib = ["dep:ljos_dylib"]`, and in `main.rs`
  `#[cfg(feature = "dylib")] use ljos_dylib as _;`;
- a profile `[profile.spike] inherits = "release"`, `lto = false`;
- the build `mise run bundle … --profile spike --with dylib`. The spike
  linked with no `prefer-dynamic` flag, but D1's build under rustc 1.98.1
  did not: a `dylib` built without it carries `std` inside, and the
  executable then meets `std` twice (rustc: "cannot satisfy dependencies so
  `std` only shows up once"), even for a one-function `dylib` and the
  program calling it. So `bundle --dylib` passes `-C prefer-dynamic` to the
  target's crates, naming `--target` so that build scripts and proc-macros
  do not get it, and the program and the runtime both need `libstd`.

The bundle has no `--dylib` layout yet, so the runtime and `libstd` were
copied out of `target/spike/deps` by hand, and the programs ran with
`LD_LIBRARY_PATH` pointing at them (D1 gives them an `RPATH`).

**Start-up and memory.** A small Python script started each program
headless, sampled `/proc/<pid>/stat` every 10 ms, and called the program
idle once `utime + stime` stayed unchanged for 400 ms. It then read
`/proc/<pid>/smaps_rollup` and, for the runs of several programs together,
summed `Rss` and `Pss` per mapped file from `/proc/<pid>/smaps`. Programs
alone ran 7 times each, and the tables give the median and the range.
Programs together ran once, all started at the same moment and read after
all of them were idle plus 0.5 s.

**The dynamic linker.** `LD_DEBUG=statistics` on each program: the warm
figure is the median of repeated runs, and "cold" is the first run after
the build.

**Opening a library.** A Python host called `ctypes.CDLL(path,
RTLD_NOW | RTLD_LOCAL)` once per process, timed with `perf_counter`, and
read `VmRSS`, `RssFile` and `RssAnon` from `/proc/self/status` before and
after. There were five processes for the runtime, and the first was the
cold one. The Qt and CEF rows are the same script on the system's Qt 6.11
and on `libcef.so` 156.0.

**The web.** `node` with `WebAssembly.compile` and `WebAssembly.instantiate`
on ljos-web's `ljos_web_compiler.wasm` (4,863,305 bytes, 1,384,416 under
gzip -9), repeated in one process.
