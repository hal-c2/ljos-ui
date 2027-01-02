# 17. Size tiers: one app, from a microcontroller to everything

Design note, 2026-12-26, read at main `5835c7ff9`. The sizes were measured again the same day
at main `dc3b40ccd` (step G1, #1998). What is built since says **Done** in section 9 (section 2.2 is step G8,
#2005; the title bar and X11 in section 3 are step G11, #2008).
The steps are issues, in order, in #2031. The behaviour it promises is in `features/tooling/size-tiers.feature`; a rule
that is not built yet is `@backlog`.

The same `.ljos` files run today on a microcontroller with no operating system
([16](16-small-devices.md)) and on a desktop ([14](14-tree-shaking.md),
[15](15-runtime-modules.md)). `examples/smartwatch` is a 4.2 MB image on the first and a 33.5 MB
program on the second, and there is nothing between them. This note asks what belongs between,
what keeps it from existing, and how an author picks a point without knowing any of this.

## The answer

**Five tiers, one setting.** Each says where the program runs, not how big it is:

| Tier | Runs on | Draws with | Types | Script engine | Linking | Size today | Size expected |
|---|---|---|---|---|---|---|---|
| `device` | a microcontroller, no operating system | T, 16-bit tiles | the small set | none | static | 4,212,045 B (smartwatch, board image), measured | smaller with less app |
| `panel` | Linux with no window system: a framebuffer | T | the small set | none | static | 6,033,688 B (the smartwatch, x86-64), 5,308,240 B (aarch64, static), measured 2026-12-28 | as measured |
| `compact` | a desktop window | R, on the processor | the small set, and text input, lists and focus | none | static | does not exist | 10–12 MB, estimated |
| `app` (default) | a desktop or phone window | GL or wgpu, or R | everything the program reaches | by reach | static and shaken, or on the shared runtime | 23,791,016 B (hello), measured 2026-12-29 | about 23.4 MB, estimated |
| `full` | the same, changed by the person using it | the same | everything | yes | the shared runtime and its modules | 114.96 MB, a set with the compiler, measured | the same, with 3D, media and the web engine as files of their own |

- **Tree shaking is close to its end.** Leaving out what a program does not reach takes hello
  from 41.8 to 33.2 MB (one commit, 2026-12-26). What is left is linked whatever the QML
  says. wgpu and naga were 3.5 MB of that, and are gone from a Linux program that does not need them
  (section 2.2). Another 2 MB or so can go from `app`, but by making parts optional, not by finding
  more unreached code (section 3).
- **The toolkit grew as fast as shaking cut it.** Picture readers by reach (note 14, S5b) took about
  1.1 MB of symbols out of hello after 2026-12-16, and the engine, Quick and the controls put 1.1 MB back
  in ten days, so the program weighs what it did. The smartwatch, which uses no control, gained 1.4 MB
  and gave back 1.5 when it stopped linking them (section 1).
- **Dropping the GPU does not make a small program.** It is worth 12 % of the file and, on a machine
  with a GPU, about 16 MiB of private memory (both measured, section 2.2). The step from 29 MB to 10 comes from the other
  end: giving the device path a window.
- **Loadable modules work on Linux for fourteen parts:** the compiler, Lottie, PDF, media, the web engine, WebRTC, 3D, its
  physics and six small import modules (XML, the JSON model, local storage, the folder list, the timeline and
  positioning) (section 5).
- **An author cannot reach any of this without a checkout of the toolkit** (section 6). For "easy",
  that comes before any megabyte.

## How to read the numbers

- **Measured** has a date and a commit. The sizes of hello and the smartwatch are of 2026-12-26, main
  `dc3b40ccd`, rustc 1.98.1, all from one run on one machine (BENCHMARKS.md, "What a program weighs"),
  unless another date stands beside them.
- **Cited** names the note that measured it.
- **Estimated** is arithmetic on measured symbol sizes. Symbols are not file bytes: hello's add up
  to 25.8 MB of its 33.2. An estimate is a reason to do a step, and never a result of it.

Sizes are stripped x86-64 Linux programs at the `small` profile unless a row says otherwise.
MB is 10⁶ bytes, MiB is 2²⁰.

## 1. What exists today

| Point | Program | Size | Memory | Source |
|---|---|---:|---:|---|
| ESP32-S3, core only | `esp32s3-qemu`, four colour bands | 157,120 B | heap 17,376 B | cited, note 16, 2026-12-19 |
| ESP32-S3, the whole app | `examples/smartwatch`, board image | 4,212,045 B | statics 216,324 B, heap 4,970,725 B | cited, note 16, 2026-12-28 |
| **nothing between** | | | | |
| Desktop, shaken | `bench/hello` | 33,175,304 B (14.4 MB gzipped); aarch64 29,602,048 B (13.3) | — | measured, `dc3b40ccd` |
| the same | `examples/smartwatch` | 33,527,448 B (14.5 MB gzipped); aarch64 29,948,560 B (13.4) | — | measured, `dc3b40ccd` |
| the same, before picture readers went by reach | `examples/car-cockpit`, 3D | 36,672,296 B | — | cited, note 14, `b61a09b0a` |
| Desktop, unshaken | `bench/hello` | 41,809,624 B; aarch64 37,540,936 B | — | measured, `dc3b40ccd` |
| the same | `examples/smartwatch` | 46,387,336 B; aarch64 41,793,016 B | — | measured, `dc3b40ccd` |
| Shared runtime, one program | hello, `--dylib`, `release` | 99.65 MB on disk | 10.9–15.1 MiB more than static | cited, note 15, `904b4e60b` |
| Shared runtime with the compiler | the same, `--with user-qml` | 114.96 MB on disk | — | cited, note 15 |
| Everything | the `ljos` command | 160.63 MB | — | cited, BENCHMARKS.md, 2026-12-16 |

Memory in a window, `minimal` (BENCHMARKS.md, SHM1, 2026-10-26, software GL): 11.7 MiB private drawn
on the processor, 37.9 MiB through GL, 83.2 MiB for `qml6`. On a machine with a GPU, hello has 11.3 MiB
on the processor and 27.0 through GL (section 2.2).

hello's 33.2 MB, by family of symbols (x86-64, `dc3b40ccd`):

| Family | Bytes | | Family | Bytes |
|---|---:|---|---|---:|
| engine, Quick, controls, styles | 8,215,035 | | wgpu | 1,213,077 |
| platform: D-Bus, accessibility, Wayland, winit, egui | 4,718,578 | | naga | 1,021,936 |
| unwinding tables | 3,560,596 | | script engine | 818,688 |
| text and fonts | 2,058,163 | | standard library | 724,348 |
| 2D rasterizers (its "lottie / svg / vector") | 1,814,324 | | pictures | 110,192 |

naga is two crates, `naga` and `naga_types`. The report counts them in its family "3D + physics", which
in hello is 1,064,205 B: naga, and 42,269 B of Ljós's own shader code (`ljos_shader` and `ljos_3d`),
which stays without wgpu. **wgpu and naga together are 2,235,013 B**, the two rows of this table, and
that is the number the rest of this note uses.

**What changed since 2026-12-16.** hello was 33,182,312 B at `b61a09b0a`. Since then the picture readers
it does not reach went, and with them the rasterizer code only they used: the "pictures" and "2D" families
fell by 1,068,261 B. The engine family grew by 1,052,657 B: `ljos_engine` by 587,988, `ljos_controls`
by 227,261 and `ljos_quick` by 189,129. By module path, the largest part is `ljos_engine::engine`, from
1.40 to 1.81 MB. A branch's build of 2026-12-19 was 31,748,872 B, with the readers gone and the growth
not yet there. Why it grew is #1999's question.

**The smartwatch grew by 1,396,720 B in the same days,** from 32,130,728, and most of that is the
controls. It uses none, and it linked as much of `ljos_controls` as hello does: 1,552,761 B, where it
had linked 550,025. It uses `Ljos.Design`'s `Motion`, which since `62b79a72a` (2026-12-20) reads
`Application.styleHints`. `Application` was registered by the controls' part, and a part is kept whole
(ARCHITECTURE.md §5.5). So a program that read `Application` linked every control, and since that
commit so did one that uses `Motion`.

**Built, #2063:** `Application`, `Screen` and the window types are a part of their own, which every
program has, and the controls come with a control. The smartwatch weighs 32,015,032 B on x86-64, of
which `ljos_controls` is 694,787, and 28,505,264 B on aarch64 (2026-12-26). The tables of this
section are of the build before it.

Two things in hello were not expected:

- **The script engine is still there.** `mise run bundle` leaves QuickJS out of a program that does
  not need it, and hello, a text and a button, needs it: `ljos check bench/hello --reaches` names
  `Ljos/Controls/Button.qml:81:46` and 27 more places, and so do the bundles of `dc3b40ccd`. Those
  places are the toolkit's own.
- **`tiny_skia`, 329,669 B, and `ttf_parser`, 72,735 B, draw the title bar.** In a shaken program they
  come only from `sctk-adwaita`, winit's title bar for Wayland compositors that draw none
  (`cargo tree -i`, 2026-12-26). It is a feature since #2008 (section 3).

## 2. The middle

### 2.1 From below: the device path on Linux

What a device runs is `ljos_bare` (a loop, and what it asks of a board), `ljos_bare_ui` (the types),
`TileRenderer`, baked glyphs, and QML compiled to Rust. All of it also builds with the standard
library: the tests run it on the host.

A board is five traits in `crates/ljos_bare/src/seams.rs`: `Display`, `Touch`, `Buttons`, `Timer`
and `Wait`. So **a Linux framebuffer needs one implementation of those five** and nothing else
changed: a DRM buffer, evdev, a timer, and one blocking wait on all of them. Nothing blocks it. About
5 MB is the smartwatch's board image and the standard library (4.8 MB), estimated.

**Measured** (#2011, 2026-12-28): `examples/smartwatch/panel`, the `small` profile, panics that abort.
Its picture is 454×454 in 16-bit colour. The times are those of
`examples/smartwatch/panel/examples/measure.rs`, on x86-64 with other builds running on the machine, and
drawn into memory, as no real panel was at hand:

| What | Measured |
|---|---:|
| file, x86-64, glibc | 6,033,688 B |
| file, x86-64, musl, static | 6,115,824 B |
| file, aarch64, musl, static | 5,308,240 B |
| private memory, of which its screen is 402 kB | 13,152 kB |
| loaded, first frame, after the start | 25.6 ms, 44.5 ms |
| drawing a whole frame, 454 lines | 20.0 ms |
| drawing a damaged frame, 145 lines | 7.4 ms |
| an idle minute asleep: CPU time, wakes, frames | 7.0 ms, 7, 1 |

The two frame times are of drawing the lines alone. What it takes to find out what changed and to
prepare the scene comes before them and is not in them; the example prints a damaged frame with it.

The minute is not 0: the watch changes its minute in it, which is the one frame, and all 7 wakes are
timers of the watch's own. Nothing woke it for nothing. On aarch64 only the file was measured: the
program ran there under an emulator, whose times and memory are not a board's. A Rectangle, a Text and a
Tap bundled by `ljos bundle --tier panel` are 3,864,160 B on x86-64 and 3,430,280 B on aarch64.

A window asks for more than the seams have:

| Missing | Why it matters | Where |
|---|---|---|
| colours over 16 bits | `Display::flush` takes RGB565. Gradients band on a desktop | `seams.rs` |
| a keyboard, and text from an input method | `Buttons` knows a press, a release and a turn | `seams.rs` |
| a scale, and a size that changes | `size()` is asked and never told | `seams.rs` |
| an accessibility tree | `Accessible` is a type on a device and publishes nothing | `ljos_bare_ui/src/attached.rs` |
| text nobody baked | a text field shows what is typed, in any script | `ljos_glyphs` |
| a fast whole frame | T takes 17.8 ms for 480×480 on a desktop where vello_cpu takes 3.7 (note 16) | `ljos_render` |

The fourth row is why the device path cannot be shipped in a window as it is. So:

- **DECISION: `panel` has no window.** It is the device path on a framebuffer, with T, the small set
  and baked glyphs. `ljos run --tier device` and `--tier panel` show it in a window as a preview
  for the author, and `ljos bundle` does not ship that.
- **As built (#2011):** `ljos_panel` is the screen (DRM, or fbdev where there is no DRM), the input
  devices (evdev) and the one wait behind `ljos_bare`'s traits. `ljos bundle --tier panel` builds
  `examples/packed-panel` with the application's files in it, so a directory with no Rust of its own is
  enough. A font computed while the program runs has to be named in a build script
  (`build::Device::with_style`), which such a directory does not have: its build stops and says so.
- **DECISION: `compact` is the device path with a real window.** It publishes its accessibility tree
  from the first version. It shapes text as `app` does (`ljos_text`), so it takes any language. It
  draws with R, which is quicker on whole frames; T's reason was the 256 KB of a microcontroller,
  which a desktop does not have.

What `compact` would weigh is estimated from the board image and hello's symbols:

| Part | Bytes |
|---|---:|
| the smartwatch's board image: engine, types, compiled QML, glyphs | 4,212,045 |
| R: `vello_cpu`, `vello_common`, `fearless_simd` | 1,383,897 |
| text and fonts | 2,058,163 |
| window and accessibility: winit, the Wayland crates, AccessKit, D-Bus and its codecs | 2,416,065 |
| the standard library | 724,348 |
| **sum** | **10,794,518** |

With unwinding tables on top and the baked glyphs off, **10–12 MB, estimated**. The board image is
Xtensa code, so its share is the least certain. The first build of #2015 replaces this table.

The window layer is a crate of its own over winit and softbuffer. It does not use egui, which stays in
the three crates that have it.

### 2.2 From above: `app` without a GPU

The other way to a middle is to take the GPU out of `ljos_shell`. The drawing is there:
`crates/ljos_shell/src/cpu.rs` draws a window with R through shared memory, and
`features/window/cpu-drawing.feature` holds it to the reference picture. What blocked a build
without the GPU was in the manifest and two enums:

- `egui-wgpu`, and `ljos_egui`'s `wgpu` feature, were not optional in `crates/ljos_shell/Cargo.toml`;
- `egui_glow`, `glow`, `glutin` and `naga` were not optional on Linux;
- `Gpu::Wgpu` and `Painter::Wgpu` in `surface.rs` were in every build, and `Painter::Gl` in every
  build for a platform with EGL (`cfg(gl_painter)`, set by target in `build.rs`);
- naga ran while the program ran, to turn the shell's own WGSL into GLSL (`gl_backdrop.rs`,
  `gl_blend.rs`). Those shaders are known when Ljós is built.

**As built.** `ljos_shell` and the facade have the features `gl` and `wgpu`, both on by default.
`quick3d` brings `wgpu` (in a static program; a set's 3D library has its own), and a platform without EGL has wgpu whatever they say. The shell's build
script runs naga and writes the GLSL, and a test holds it to what naga writes. The bundler asks for
`gl` alone unless the program needs more (`features/tooling/gpu-drawing.feature`).

**Measured, 2026-12-28** (x86-64, on main `004224c8de`; BENCHMARKS.md, "What a program weighs"):

| Program | GL and wgpu, as before | GL | the processor alone |
|---|---:|---:|---:|
| `bench/hello` | 32,461,048 B | 28,943,104 B | 28,512,480 B |
| `examples/smartwatch` | 31,754,440 B | 28,236,624 B | not built |

Leaving wgpu and naga out saves 3.52 MB. This note expected less, from their 2,235,013 B of symbols
(section 1): their unwinding tables, relocations and constants go with them. Leaving GL out as well saves
only 0.43 MB more, as egui, winit and the platform layer stay. aarch64 was not built again.

**On a GPU, 2026-12-28** (hello in a window on an AMD Radeon 8060S with Mesa 26.3.1; medians of 16 starts,
and of 6 for wgpu on Vulkan alone; BENCHMARKS.md, "hello on a GPU"):

| Drawn by | Driver | Private memory | PSS | First frame |
|---|---|---:|---:|---:|
| GL | radeonsi | 27.0 MiB | 66.9 MiB | 196 ms |
| wgpu, as the shell starts it | RADV, with radeonsi opened beside it | 22.2 MiB | 64.4 MiB | 186 ms |
| wgpu, on Vulkan alone | RADV | 17.5 MiB | 53.5 MiB | 156 ms (another run) |
| the processor | none | 11.3 MiB | 34.2 MiB | 137 ms |

The processor's window has 15.7 MiB less of its own than GL's, and is up first. GL and wgpu cannot be
told apart by their first frame: the machine was busy, and their ranges overlap. wgpu takes less
memory than GL here, so leaving it out is a gain in the file and not in memory. Leaving it out does not
change what a window drawn by GL takes (27.1 MiB before, 27.0 after).

- **DECISION: "no GPU" is not a tier.** It is a build option of `app`.
- **DECISION: on Linux `app` keeps GL and leaves wgpu out,** unless the program reaches 3D or asks for
  wgpu. GL is what the shell tries first there, and wgpu is the fallback (#2005). What is lost: where
  GL does not start, the window is drawn on the processor instead of through Vulkan. macOS, iOS,
  Windows and Android keep wgpu.
- **DECISION: where GL does not start, what the processor cannot draw is left out and logged:** a
  `ShaderEffect`'s own program (or a shader file's a `.ljos` file imports as a type), and what is
  behind a window that can be seen through. The bundler names the first line that makes a `ShaderEffect`
  or a shader file's type and counts the rest, so the author can keep wgpu with `--with wgpu`. GL that
  is refused for one window leaves the others drawn with it; only where EGL does not start does the
  processor draw them all. Nothing else in a Linux
  program used wgpu: screenshots and grabs draw on the processor, and the list of drivers left out
  (`drivers.rs`) only sets the environment.
- **DECISION: a program its users change keeps wgpu,** as does `full` and the `ljos` command. What a
  file written later will need is not known when the program is built.
- **DECISION: `--no-gpu` is refused at the line** of the first `ShaderEffect`, shader file or `View3D`
  the program makes, one a script makes by its name (`Qt.createComponent("QtQuick", "ShaderEffect")`)
  included. A type kept by name (`--keep`) and a later update's files are not counted: the running
  program logs what it leaves out.
- **DECISION: a window that can be seen through is a warning with `--no-gpu`, not a refusal.** The
  processor draws it over black, and the program still works. The bundler knows it beforehand where the
  window's colour is written out (`"transparent"`, `"#80ffffff"`, `Qt.rgba(0, 0, 0, 0.5)`), and names
  the window's line. A colour worked out while the program runs is told of by its log.

## 3. Have we exhausted tree shaking?

Nearly, if it means leaving out what nothing reaches. Every step of note 14's native plan is built.
What it leaves, by family, and what could still go:

| Family (hello, symbols) | Can it go? | By what | What is lost | Step |
|---|---|---|---|---|
| engine, Quick, controls: 8.22 MB | partly; **how much is not known** | first a report by module and by who names it. A type is registered by reach, but the scene, the layout and the input code name types themselves, which keeps them linked | nothing, if unreached | #1999 |
| platform: 4.72 MB | little | the drawn title bar (0.57 MB of the file) and X11 (0.69 MB) **are features**, both on by default | without the first, a plain frame with no title on a compositor that draws none; without the second, no X11 | #2008 |
| unwinding tables: 3.56 MB, 11.8 % of the file with their headers | in `device` and `panel` | panics that abort | a failing part takes the program down, and no `ErrorBoundary` catches it | #2012 |
| 2D rasterizers: 1.81 MB | the title bar's part, 0.36 MB, with `--no-title-bar` | R stays: grabs and processor windows draw with it | — | #2008 |
| text and fonts: 2.06 MB of code, 0.83 MB of faces | Liberation Sans Bold, 414,568 B, when no reached text is bold | reach on `font.weight`, `font.bold` and rich text; any that is computed keeps the face (note 14 keeps it always, as the matcher chooses at run time) | nothing, if unreached | #2009 |
| wgpu and naga: 2.24 MB | **gone** on Linux, unless the program needs them | section 2.2 | section 2.2 | #2005 |
| script engine: 0.82 MB | **gone** from a program whose code all runs without it | below | nothing | #2006, #2007 |
| standard library: 0.72 MB | no | building it with the program needs a nightly compiler | — | — |

**X11 and the title bar stay unless the author leaves them out.** Both are weighed in
`docs/BENCHMARKS.md`; without either, hello is 27,683,360 B.

- **DECISION: a setting and not reach.** Nothing in a program's files says which desktops its users
  have. So `ljos bundle` keeps both parts, and `--no-x11` and `--no-title-bar` leave them out. A program
  built without its default features names `x11` and `title-bar` itself.
- **DECISION: the title bar is winit's, made a feature,** and Ljós draws none of its own. Without it a
  compositor that draws no title bars shows a plain dark frame: it moves, resizes, minimizes,
  maximizes and closes the window, and has no title.
- **DECISION: a program without X11 says so** where there is only X11, and names the feature to add.

**Accessibility stays,** in every tier with a window, and there is no setting that takes it out.
D-Bus, AccessKit and their codecs are about 1.3 MB of hello's symbols (`zbus`, `zvariant`,
`accesskit_unix`, `accesskit_consumer`). The report shows that number with its reason, so an author
who wants a smaller program sees why it is there. `device` and `panel` have no one to publish to: no
screen reader reads a framebuffer. `ljos bundle --tier panel` says so of each program it makes.

**The unwinding trade, spelled out.** The supervisor catches a panic, replaces the part that failed
and keeps the rest running; that needs the tables. With no operating system there is no unwinder, and
a panic already aborts (`crates/ljos_engine/src/unwind.rs`). `panel` does the same and leaves
restarting to the system that started it. `compact`, `app` and `full` unwind. D11 in ARCHITECTURE.md
asked for the cost to be measured. The tables are measured, and so is the smartwatch for a panel both
ways (2026-12-28): with panics that abort it is 652,784 B smaller on x86-64 (9.8 %) and 621,424 B on
aarch64 (10.5 %). hello without them is not measured (#2012). It will save less than the whole 3.9 MB,
since the standard library comes with its own.

**Why the script engine stays, and how it goes.** The compiler has two answers for an expression it
does not run through the engine: the interpreter's bytecode, and Rust generated ahead of time. A
device's build uses both. When this was written a packed desktop program registered none of the
generated Rust, so `crates/ljos/src/build/js_engine.rs` counted only the first. `ljos check --stats` (2026-12-26, the same
debug `ljos`) gives the difference:

| Files | Need the engine as bundled then | Need it when generated Rust counts |
|---|---:|---:|
| `examples/smartwatch` | 148 places | 0 |
| the toolkit's controls | 28 places, for a program with one Button | 20, over all the controls |

So two steps: register the generated Rust (#2006), then rewrite or lower the 20 places (#2007).
The generated Rust has a weight of its own, so #2006 may cost more than the 0.82 MB it saves. It
measures both, and if it loses, the bundle picks whichever is smaller for the program.

**Built, #2006:** a shaken build for a program without the engine writes Rust for the modules its files
import and for the expressions neither tier runs, and only for those. It is in the build's `modules.rs`,
which the program compiles and registers already. An update carries a pack and no Rust, so the files of
an update, and those of a program that takes signed updates (`--update-key`), are counted by the two
tiers alone. A script with no `export` (Qt's own kind, whose variables its importer may write) has Rust
too (#2255), as has a `let` of a module: with no engine in the program, all the code that can write a
variable is what the build reads, so one that nothing writes is a constant. A script that writes a
variable or a member of a record of its own keeps the engine, and so does the file that writes one of
the script's. A program with the engine has no Rust for such a script: a write there reaches the
engine's copy, which the Rust would not read.

A constant given an object (`const it = held; it.width = 3`) is that object, so the compiler keeps no
place to write it back to and the tiers run the code (#2256). It takes a property declared to hold an
object, or an id. A `property var` may hold a point, which is a copy, so a write to it needs the engine.

A write to a member (`it.width = 3`) reaches what it is written on only if that is an object. A record and
a value type are copies, and the write has to go back to where the copy was read from, which only the engine
does. So the build takes such a write without the engine only where the compiler knows of an object (#2287):
an id, a property declared to hold one, a group, what a type attaches, a singleton, a signal's argument, and
a parameter or variable written with an object's type, which is taken at its word. Any other write needs the
engine: on a `var`, on a `rect`, on a parameter with no type, and on any parameter of a script. Before this
the build left the engine out and the write was lost. In a delegate a model's role comes before an id of
the same name, and the build takes `root.current = 3` as a write to the id: without the engine, a write to
a member of a value such a role holds is lost.

**Built, #2007:** the build writes Rust for `Qt.alpha`, `Qt.tint`, a string's `split`, what a type
attaches to an object (`control.Accessible.name`), several names in one declaration, `void`, and a
member the object lacks. Five of the controls' files are written another way. Three handlers of the PDF
views still need the engine: they open a link in the browser, which only a script can ask for. A test
holds the controls to those three. The styles in `ljos_styles` are not part of this.

**Measured, 2026-12-29** (x86-64; BENCHMARKS.md, "Without the script engine"), each program built from one
commit with the engine and without it:

| Program | With the engine | Without it | Less |
|---|---:|---:|---:|
| `bench/hello` | 28,649,232 B | 23,791,016 B | 4,858,216 B |
| `examples/smartwatch` | 26,703,024 B | 21,877,960 B | 4,825,064 B |

This note expected 0.82 MB, the engine's own symbols. The generated Rust did not eat that up: `.text` is
smaller too, and more than half of what goes is read-only data. Neither program is
near losing, so the bundle does not weigh both and pick one.

#2005, #2006, #2007 and #2008 are done, and hello is 23.8 MB as `bundle` builds it: #2008 takes 1.26 MB
only from a program whose author asks for it. The bold face (#2009) is 0.41 MB more: **about 23.4 MB for
hello, and 22.1 MB without X11 and the title bar, estimated**. #1999 may find more, and is the only step
that could find much more.

## 4. Two sets of types

`ljos_quick` and `ljos_bare_ui` each have an `Item`, a `Rectangle`, a `Text`. They are separate Rust
types with the same names and the same meaning. The device's has what a device's programs ask for:

- Item, Rectangle, Text, Shape and its paths and gradients, MultiEffect;
- Row, Column, Grid, Flow and the layouts, Repeater, Positioner;
- the property animations, Behavior, Transition;
- the tap, drag and wheel handlers, Keys, and Accessible as a type.

It has no Image, ListView, Loader, text input, controls, states or Window.

**An author learns that when the program loads.** Neither the compiler nor `ljos check` knows the
small set, and there is no way to say a program is meant for a device, so `ljos check` passes a
`ListView` in one. On a board the load error is a line on a serial port.

- **DECISION: two sets, not five.** `device`, `panel` and `compact` use the small set, `app` and
  `full` the whole one. `compact` adds what needs a window. Every tier has what the one before it has,
  and a test holds that.
- **DECISION: each tier's types are a table in the repository, written from what the types declare,**
  as `crates/qt_types/src/ljos.txt` is. A type added to `ljos_bare_ui` cannot be missing from the
  table, because the test fails (#2000).
- **DECISION: a type outside the tier is an error of `ljos check`,** at its line, with the tier that
  has it: `ListView is not in the "device" tier: it is there from "compact" on`. So are a property
  outside it, and an expression that needs the script engine in a tier with none (#2001). The language
  server says the same as the author types.
- **DECISION: the two share declarations and not behaviour.** A property's name, type and default are
  written twice today, and nothing but a picture test notices when they part. One list per type,
  read by both crates' derives, ends that (#2013). What a change does stays separate: the desktop's
  Item feeds focus, states, palettes and an accessibility tree, and the device's must not link them.
  One type with features was the alternative. It would put a condition on most hooks of `ljos_quick`
  and bring its dependencies into the no_std build.

PR #1988 changes how `ljos_bare_ui` registers its types, so #2000 and #2013 start after it.

## 5. Loadable modules

Dynamic linking is a feature of the product (D17). What note 15 planned and what is built, read from
the code and the history:

| Step | State |
|---|---|
| D1 the shared runtime, `bundle --dylib` | built, `80461152d`, `03fe4c129` |
| D2 the loader, Lottie as a module | built, `602a57f68` |
| D3 `app_modules`, the Observer's tab | built, `1a4ebf49c`, `2639c74b5` |
| D4 the compiler as a module | built, `650d67a56` |
| D1b a smaller export surface | not built |
| D5 small import modules and PDF | built (#2018) |
| D6 media | built (#2019) |
| D6b the web engine and WebRTC | built (#2020) |
| D7 Quick3D and physics | built (#2021). wgpu is in their library and not in the runtime, unless that draws windows with it. `MODULES` in `crates/ljos_cli/src/bundle/plan.rs` names every part that is a library; any other a set asks for goes into the runtime every program of it maps |
| D8 the `ljos` command on the layout | not built |
| D9 macOS and Windows, D10 Android, D11 iOS | not built. `bundle --dylib` refuses the targets by name |
| D12 a C table for others' modules, W1 the web | not built |

How it meets the tiers:

- `device`, `panel` and `compact` are **static**. A shared runtime cannot be shaken for one program,
  and it is 97 MB.
- `app` is static by default, because one shaken file is smallest. `--dylib` puts it on the shared
  runtime, which pays from the second program: 100.24 MB against 117.85 for two (cited, note 15).
- `full` is on the shared runtime by default, with each heavy part a file that is loaded when a QML
  file imports it. Static stays a choice, and is what iOS gets.

**DECISION: the order is D5, D6, D7, then D8, with D1b beside them.** D5 is first, as the
smallest use of the pattern on many parts. D6 and D7 take the most out of a program that does not
use them: media is 9.95 MB and 3D 4.95 (cited, note 15, `release`). D8 needs them, since the command
carries every part. The other platforms come after, and D9 comes first of those. D12 waits for the
plugin sandbox.

## 6. What an author does

### Today

| To | An author |
|---|---|
| start an app | `ljos new counter` (#2003, built) |
| run it | `ljos run Main.ljos` |
| build a program | `ljos bundle`, with Rust installed (#2002, built) |
| build for a device | writes a cargo workspace whose build script calls `ljos::build::Device` (`examples/smartwatch/device`), and the firmware around it |
| see what it costs | reads `ljos check --reaches` (what is kept, no bytes) and `bundle --report` (bytes by Rust crate, no QML). Nothing joins them |

### Designed

```sh
ljos new counter            # Main.ljos, Main.test.ts, Cargo.toml, .gitignore
cd counter
ljos run                    # the directory's Main; --watch shows every save
ljos bundle                 # one program in target/bundle/, and what it weighs
ljos bundle --tier compact  # the same files, smaller
```

- **DECISION: the setting is `tier` under `[package.metadata.ljos]` in the app's `Cargo.toml`,** where
  the Android settings already are. `--tier` on `ljos check`, `run` and `bundle` overrides it. With
  neither it is `app`. `ljos run` alone does not read the manifest: the preview of a tier has no hot
  reload, and the inspector sees one picture in it, so it is shown when it is asked for. A directory
  of QML with no `Cargo.toml` is an `app` and still bundles.
  The manifest is the nearest one from the file's directory up, so in an editor each application of a
  workspace is checked for its own tier.
  Firmware that is a package of its own below a window's application (`examples/smartwatch/device`)
  sets the tier of its build alone: `ljos check --tier device` checks the application's files for it.
- **DECISION: `ljos new --tier` starts only what `ljos bundle` builds** (#2003, built), so today
  `app` and `panel`. The files of a tier with no program yet could not be run as that tier, nor its
  size said. It refuses the others before it writes, and each tier's own starting files come with the
  step that builds it.
- **DECISION: a tier is a starting point, not a lock.** `--with` and `--without` still add and remove
  parts, and the report says how the program differs from its tier.
- **`ljos bundle` replaces the task for people outside this repository** (#2002, built). It builds
  `examples/packed-app` in the Ljós that `ljos` was built from: the tree cargo keeps after `cargo
  install --git`, or the revision, which cargo fetches. `mise run bundle` calls the same code. A
  device's build script is a call into `ljos::build` (`Device`, #2010), which
  `ljos bundle --tier device` makes too.
- **DECISION: the program is built inside that tree, not by a crate written into the app that names
  Ljós as a dependency.** Cargo reads the profiles, the patches and the lock file of the workspace it
  builds, never a dependency's. A written crate would need a copy of each, and its program would be
  another one than the budgets here measure.
- **DECISION: what is built goes below `target/`, not into `dist/`.** Every build of a directory reads
  its files, and skips `target/`. A program in `dist/` would be carried by the next build that keeps
  every file.
- **DECISION: a program on the shared runtime needs no Rust compiler** (#2024). The runtime is the same
  file for every program of a release, and an app is a pack of compiled QML. So Ljós can ship the
  runtime, its modules and a small runner, and `ljos bundle --dylib` lays the pack beside them. This
  holds for an app with no Rust of its own. It is the shortest way from a file to a program, and only
  dynamic linking gives it.

### The report

One report, the same for each tier, from `ljos bundle` and, without building, from
`ljos check --costs`:

```text
counter, tier app, x86_64 Linux                                     (sizes are made up)
  31.2 MB   9.8 MB gzipped   budget 33.0 MB: kept

  what it is made of
    20.1 MB  every app: engine, window, text, accessibility (1.3 MB)
     3.4 MB  Ljos.Controls        Main.ljos:3
     0.8 MB  the script engine    Main.ljos:14: this binding runs as a script
     0.3 MB  JPEG pictures        Main.ljos:22: "photo.jpg"

  smaller
    compact   Main.ljos:3: Ljos.Controls is not in it
```

- Each line names the file and line that brought it in. The reach already knows them.
- What is not built yet is a table of measured costs, shipped with `ljos` and marked as such; a built
  program's report is measured. The table is made by building with and without each part (#2004).
- "smaller" says what stands between the program and the next tier down.

## 7. Budgets

| Tier | Program | Budget | Now |
|---|---|---|---|
| `device` | `examples/smartwatch`, board image | the last measurement + 2 % | no size budget. The heap has one (`bench/baseline/esp32-heap.json`) |
| `panel` | `examples/smartwatch/panel` | the last measurement + 2 % (#2017) | 6,033,688 B, x86-64, 2026-12-28; no check runs it yet |
| `compact` | `examples/smartwatch` | set by the first build | no program |
| `app` | `bench/hello` | the last measurement + 2 % | 33,175,304 B, hello at `dc3b40ccd` |
| `app`, with no control | `examples/smartwatch` | the same | 32,015,032 B, 2026-12-26 |
| `full` | the runtime, and each module | the same | no budget |

**The nightly check runs the two of `app`** (`size-budgets` in `ci.yml`, since #2063) and the `ljos`
command's own (`cli-size.json`), and nothing runs the others yet. `bench:size` needs a fat-LTO build, and the few runners are shared by everything.

- **DECISION: the budgets run in the nightly check, in one job,** and never on a pull request. A break
  opens the `main-check` issue as any other does. #2017 adds the other tiers to that job, measures what
  each adds first, and the ones that do not fit run weekly.
- `bench:size --from <report> --check` compares without building, so a lane that has built a program
  for another reason can hold it to the budget for nothing.
- A step that makes a program smaller lowers the budget in the same change.

## 8. What must be measured

Each of these belongs to the step named:

| What | Why | Step |
|---|---|---|
| hello and the smartwatch on main, x86-64 and aarch64, `none` and `types` | **measured,** 2026-12-26, `dc3b40ccd`: section 1 | #1998 |
| hello and the smartwatch with and without QuickJS, and the generated Rust's size | **measured,** 2026-12-29: 4.86 MB and 4.83 MB less without it, section 3 | #2006, #2007 |
| which modules of `ljos_quick`, `ljos_engine` and `ljos_controls` hello keeps, and who names them | 8.22 MB, the largest family, never explained, and 1.1 MB of it is ten days old | #1999 |
| memory and first frame on a machine with a GPU: R, GL, wgpu | **measured,** 2026-12-28, on AMD only: section 2.2 | #2005 |
| the smartwatch on a framebuffer: file, memory, drawing a whole frame and a damaged one, idle CPU | **measured,** 2026-12-28, drawn into memory, and on aarch64 the file alone: section 2.1. A real screen and a real board are to do | #2011 |
| the first `compact` window: the same, and a screen reader reading it | the 10–12 MB is an estimate | #2015 |
| hello and the smartwatch with panics that abort | D11 asked, and the tables are not the whole answer. The smartwatch for a panel is **measured:** section 3 | #2012 |
| the runtime and its export surface after D1b | a lone program costs 10.9–15.1 MiB more than static | #2022 |

## 9. Steps

In order. A step starts when what it depends on has merged; steps with nothing between them can run
side by side. Each is a pull request with its scenarios out of `@backlog` and its measurement in it.

| # | Step | Depends on | Issue |
|---|---|---|---|
| G1 | **Done.** Weigh hello and the smartwatch again on main | — | #1998 |
| G2 | The size report by module, and who keeps it | G1 | #1999 |
| G3 | **Done.** The small set's type table (`crates/qt_types/src/ljos_device.txt`) | PR #1988 | #2000 |
| G4 | **Done.** The `tier` setting, and `ljos check --tier` | G3 | #2001 |
| G5 | **Done.** `ljos bundle`, outside the repository | — | #2002 |
| G6 | **Done.** `ljos new` | G5 | #2003 |
| G7 | What an import costs: `ljos check --costs` | G2, G5 | #2004 |
| G8 | **Done.** Linux programs without wgpu and naga | G1 | #2005 |
| G9 | **Done.** Packed programs run the Rust compiled ahead of time | G1 | #2006 |
| G10 | **Done.** The toolkit's controls need no script engine | G9 | #2007 |
| G11 | **Done.** The drawn title bar and X11 are features | G1 | #2008 |
| G12 | The bold face by reach | G1 | #2009 |
| G13 | **Done.** `ljos::build` builds a device program (`build::Device`) | — | #2010 |
| G14 | **Done.** `panel`: the device path on a Linux framebuffer (`ljos_panel`) | G13 | #2011 |
| G15 | Panics by tier, and D11's measurement | G14 | #2012 |
| G16 | One declaration for both sets of types | G3 | #2013 |
| G17 | The seams grow: colour, keyboard, scale, size | G14 | #2014 |
| G18 | `compact`: a window that publishes accessibility | G4, G17 | #2015 |
| G19 | `compact`: text input, focus and lists | G16, G18 | #2016 |
| G20 | A budget for each tier, in the nightly check | G1; each tier as it lands | #2017 |
| D5 | Small import modules and PDF as modules (**done**) | — | #2018 |
| D6 | Media as a module (**done**) | D5 | #2019 |
| D6b | The web engine and WebRTC as modules (**done**) | D6 | #2020 |
| D7 | Quick3D and physics as modules (**done**) | D6 | #2021 |
| D1b | A smaller export surface | — | #2022 |
| D8 | The `ljos` command on the shared layout | D7 | #2023 |
| G21 | A program on the shared runtime without a Rust compiler | G5 | #2024 |
| D9 | The shared layout on macOS | D5 | #2025 |
| D9b | The shared layout on Windows | D5 | #2026 |
| D10 | Modules in an Android package | D5 | #2027 |
| D11 | A shared framework for an iOS app and its extensions | D9 | #2028 |
| D12 | A C table for modules built elsewhere | D5, the plugin sandbox | #2029 |
| W1 | Modules as wasm chunks on the web | D5 | #2030 |

The D steps and W1 are note 15's, with its D6 and D9 each in two. (Step D11 is not the decision D11 of
ARCHITECTURE.md.) Related work with issues of its own: #1450 (an unshaken program and an update's
picture readers), #1892 (a script a module's `qmldir` lists), #1456 (the memory of `ljos` itself, which D8
changes), #1545 and #1543 (the ESP32-S3 board), #1752 (a live layer on a device).
