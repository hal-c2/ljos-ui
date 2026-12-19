# 16. Small devices: the runtime in 256 KB

Status: plan and first measurements (2026-12-12). Steps land as their own PRs; each adds its numbers here.

The goal is to run `examples/smartwatch` on a microcontroller with no operating system, made from the
same parts that run it on a desktop. There is no separate build for small devices: the parts gain
features that a desktop keeps on and a device turns off, the way the tree-shaking plan
([14](14-tree-shaking.md)) turns off what a program's QML does not reach.

The first board is an ESP32-S3R8 with a 2.1" round 480×480 IPS panel and capacitive touch: two
Xtensa LX7 cores at 240 MHz, 512 KB of on-chip SRAM, 8 MB of PSRAM, 16 MB of flash, and a button.
Code runs from flash, so program size is a flash budget (16 MB, shared with the pack and the fonts),
not a RAM one.

## The budget

**The runtime fits in 256 KB of RAM**: its heap, its statics and the stacks of its loop. That is
Ljós's own memory: the engine's tables, the reactive graph's bookkeeping, the renderer's line
buffers, the event loop. What the app's objects, strings, models and pictures take is the app's,
counted and reported beside the runtime's, not inside it. A frame buffer is the app's too: a
480×480 RGB565 frame is 450 KB and lives in PSRAM.

The host gate is step E8 (`mise run check:memory`, below) and holds the runtime's heap; the
board's log is step E9, and its scenarios in `features/tooling/small-devices.feature` are
`@backlog`. The number is measured two ways:

- **On the host (E8).** A counting allocator tags each allocation with whose it is (runtime or
  app) and keeps each side's high-water mark while a typed program loads, takes a touch and a press
  and runs ten seconds of the smartwatch's clock. The plan was to add the program's statics and a reserved loop
  stack to the heap; the gate holds the heap alone, because a host binary's statics and stack are
  the host's (std's, the test harness's) and not the device's. The device's own statics are in
  QEMU's table below, and its stacks are the board's (E9).
- **On the board (E9).** The same counting allocator wraps the device's heap; stack watermarks come
  from painting each stack and reading how much stayed unpainted. The board logs heap, statics and
  stacks over serial, and their sum against the budget.

## What the minimal app links today

Measured on `bench/hello` built by `mise run bench:size` (the small profile, stripped,
x86_64-unknown-linux-gnu, rustc 1.98.1) on 2026-12-09, in the worktree of branch
`fix/1186-symbol-glyphs`, not on `main`: 33,052,472 bytes stripped, 255 crates with symbols. The
budget in `bench/baseline/size.json` was then the same program measured on `main` on 2026-12-05,
37,710,008 bytes; tree-shaking steps landed between the two. Note 14's step S1 measured `main` again
on 2026-12-16 (`b61a09b0a`, `--shake types`) at 33,182,312 bytes and moved the budget there
(docs/BENCHMARKS.md, "What a program weighs"). Step E2's PR measures this table again with the same
command, and refreshes the budget if `main` has shrunk further.

The table below is not a breakdown of those 33 MB. `bench:size` attributes symbols (`nm`, code and
data, `tTrRdD`) to crates in the unstripped program; they total 25,690,366 bytes. The rows are the
parts that matter for a device, 18,910,211 bytes of those symbols. The other symbols are the unwind
tables (3,427,112), the standard library, and crates not grouped here; the rest of the stripped
file is sections that are not symbols (`.eh_frame`, `.rela.dyn`, `.gcc_except_table` and their kin).
Symbol bytes by part:

| part | bytes | on the device |
|---|---:|---|
| quick + controls (`ljos_quick`, `ljos_controls`) | 3,872,390 | the types the watch reaches |
| window and accessibility (winit, Wayland, X11, D-Bus, AccessKit, egui, `ljos_shell`) | 3,711,444 | none: the board has its own host |
| engine (`ljos_engine`) | 2,583,470 | yes, no_std + alloc |
| CPU raster (vello_cpu, vello_common, fearless_simd, tiny-skia) | 2,086,194 | a 16-bit line renderer instead, measured against vello_cpu |
| text (parley, fontique, harfrust, skrifa, read-fonts, ttf-parser, `ljos_text`) | 1,807,232 | glyphs rasterized at build time, subset |
| shaders (naga, pp-rs, `ljos_shader`) | 1,407,281 | none |
| GPU (wgpu, wgpu-core, wgpu-hal, ash, egui-wgpu) | 1,214,895 | none |
| script engine (QuickJS's C, `ljos_js`, rquickjs-core) | 760,838 | none: compiled ahead of time |
| images (zune-jpeg, png, tiff, image-webp, jpeg-decoder) | 475,673 | by reach |
| core (`ljos_ir`, `ljos_reactive`, `ljos_runtime`) | 364,300 | yes, no_std + alloc |
| SVG (usvg, resvg) | 273,278 | by reach |
| ICU | 135,215 | none: dates and numbers from build-time tables |
| async (async-io and kin) | 131,130 | none |
| JSON, URL (serde_json, url; no regex is linked) | 86,871 | by reach (#1250 removes the kept set's JSON) |

`cargo tree` for `examples/packed-app` with no features names 364 packages. The core's own closures
are small: `ljos_ir` 24 packages, `ljos_reactive` 9, `ljos_runtime` 9, `ljos_aot` 25. The engine
reaches 104, `ljos_render` 82, `ljos_text` 101, `ljos_platform` 113 and `ljos_quick` 198.

The minimal app links parts no shaken program needs: naga reaches it through `ljos_shader` from
`ljos_quick`, and `ljos_studio` through `ljos_controls`. Each is a step below.

## Steps

Each step lands as its own PR with `mise run bench:size` before and after.

| step | what | gate |
|---|---|---|
| E1 | this note, and `features/tooling/small-devices.feature` | `features:lint` |
| E2 | QuickJS behind a `js` feature, on by default; a program built without it refuses a handler only the engine can run, naming its file and line | the scenario of the first rule; bench:size with and without |
| E3 | `ljos_worker` and tokio behind a `worker` feature of `ljos_platform`; naga off for a program that compiles no shaders | bench:size |
| E4 | regex, serde_json, url and resvg by reach; the kept set in a binary form (#1250, on S9) | bench:size |
| E5 | `ljos_ir` and `ljos_reactive` no_std + alloc, `std` a default feature; `mise run check:nostd` on `riscv32imac-unknown-none-elf` | the scenario of the third rule |
| E6 | `ljos_runtime` and the engine's core no_std + alloc | `check:nostd` |
| E7 | a renderer for 16-bit targets that draws damaged lines into a caller's buffer | a picture test on the host |
| E8 | a general host for no_std targets: display, touch, button and timer seams, and a loop that sleeps when nothing is due | the host-side memory gate |
| E9 | the board: panel and touch bring-up, the smartwatch compiled ahead of time, flashed, its RAM logged | the scenarios of the last rule, `mise run check:esp32` |

## Booting in QEMU

The board is not always at hand, and CI has none, so the no_std core is first booted in Espressif's
fork of QEMU (`-machine esp32s3`). `mise run esp32:qemu` builds `examples/esp32s3-qemu` for
`xtensa-esp32s3-none-elf` on the esp toolchain (espup), turns it into a 4 MB flash image with
`espflash save-image --merge`, boots it with no window, and checks what it prints over UART:

1. a boot line;
2. a reactive graph (`ljos_reactive` without `std`): two properties, a binding that adds them, and
   an effect that records each sum it sees. A job on `ljos_runtime`'s scheduler changes both
   properties in one batch, in one frame timed by the chip's SysTimer, and the effect sees the first
   sum and the batch's, nothing in between;
3. the frame's report: jobs polled, done, failed, and its time;
4. the heap's high-water mark. `ljos_runtime::CountingAlloc` wraps the device's heap (esp-alloc)
   and charges each allocation to the runtime or the app, by the scope it was made in. It is the
   same allocator step E8's host gate uses, so the two numbers are counted the same way.

The program then fills QEMU's virtual RGB panel, a device of Espressif's QEMU that real chips do not
have, with four RGB565 bands at 480×480, through `ljos_bare`'s host (E8): the panel is its display,
sixteen lines at a time, and `waiti` its wait. The task takes the panel's picture with the monitor's
`screendump` (PPM: this QEMU is built without PNG) and reads each band back. `--screenshot <file>`
keeps the picture. `features/tooling/esp32-qemu.feature` checks the task with stand-ins for the
toolchain, espflash and QEMU, so CI runs it with none of them.

### Measured

Runs on 2026-12-19 (release profile with debug info, esp toolchain, Espressif's QEMU 9.2), before
and after the program moved onto `ljos_bare`'s host (E8):

| What | Before (bytes) | On the host (bytes) |
|---|---|---|
| App image in the factory partition | 153,024 (3.71 % of 4,128,768) | 157,120 (3.81 %) |
| Flash code (`.text`) / read-only data (`.rodata`) | 87,409 / 14,452 | 91,505 / 15,340 |
| Internal RAM code (`.rwtext` + `.vectors`) | 6,872 | 6,872 |
| Statics (`.data` + `.bss`, without the 64 KiB heap) | 2,664 | 2,748 |
| Heap high-water mark: runtime / app / total | 772 / 1,432 / 2,176 | 15,972 / 1,432 / 17,376 |
| Heap live at idle | 2,016 in 31 allocations | 17,376 in 32 allocations |

On the host the runtime's heap holds the band buffer, sixteen lines of 480 RGB565 pixels (15,360
bytes), where before the program wrote the panel's memory directly; the host itself allocates
nothing. Its first turn drew one frame of 30 bands, 480 lines.

The heap figures are the counting allocator's, so they compare with E8's host gate as they stand.
The frame's time (4,305 µs here, 8,134 µs on 2026-12-16) is QEMU's SysTimer, which follows the
host, not the chip: it says the frame ran, not how fast the chip runs it. The program reaches
`idle` and the panel holds its four bands about a second after QEMU starts.

### What QEMU does not emulate

QEMU's ESP32-S3 has the CPU, UART, interrupt matrix, SPI flash and its MMU, PSRAM, SysTimer, timer
groups, GDMA and the virtual panel. It has no I2C, no general-purpose SPI, no LEDC, no GPIO matrix
and no USB. So the board's own bring-up stays for the board (E9), each piece behind a seam the E8
host names:

- the ST7701S panel controller, set up over 3-wire SPI before its RGB interface carries pixels;
- the CST826 touch controller, on I2C;
- the PCF8574 I/O expander, on I2C, which drives the panel's reset and chip select;
- the rotary encoder and button, read through the GPIO matrix;
- the backlight, dimmed with LEDC.

The virtual panel takes a whole frame from memory the program writes, not lines over a bus, so it
checks that pixels reach a display and in which order their bits go, not the line renderer's
timing on the board.

## E7: the 16-bit renderer, measured

The plan asked whether a device draws with vello_cpu without std (`default-features = false`,
`features = ["libm", "u8_pipeline"]`) or with a smaller rasterizer of Ljós's own. Both drew the same
scene, the watch face of `ljos_render`'s tests (`tests/it/dial.rs`: a 480×480 round dial with filled
and stroked circles and arcs, rounded rectangles, a linear and a radial gradient, a card with a
shadow, three lines of text as baked alpha masks and an image blit), into 16-line RGB565 bands of the
frame, once whole and once where only the seconds dot moved (two rectangles, 545 pixels). The probe is
`bench/tile-probe` (its own workspace), built with rustc 1.98.1, `opt-level = "s"`, LTO, one codegen
unit and `panic = "abort"`:

- **Code** is `.text` + `.rodata` of the probe built for `riscv32imac-unknown-none-elf`, less the
  same probe built with neither renderer (the scene, compose and damage alone: 73,224 bytes).
- **Heap** is the high-water mark of a counting global allocator while a fresh renderer draws its
  first frame, less the baked glyph masks both hold (19,022 bytes; a device keeps them in flash).
- **Time** is the median of 21 warm frames on the host (x86_64, release, one thread pinned to one
  core), the middle of three runs on 2026-12-19 while other lanes were building: the ratios hold
  from run to run, the milliseconds less so.

| renderer | code | heap, whole frame | heap, damage | time, whole frame | time, damage |
|---|---:|---:|---:|---:|---:|
| T (`TileRenderer`) | 120,880 | 33,712 | 4,400 | 17.8 ms | 0.22 ms |
| vello_cpu 0.3.0, no std | 595,402 | 138,416 | 65,941 | 3.7 ms | 0.10 ms |

T is held to R by `tests/it/tile.rs`: on the face at one device pixel to the logical one, 5.7 in a
thousand pixels are more than one RGB565 step from R's and none is more than 49 of 255 off; at 1.5,
4.7 in a thousand and 45. Those pixels lie on glyph edges (T's masks are its own fills), on the
antialiased edges of curves, where the two rasterizers round coverage differently, and in the card
shadow's fringe (a closed-form blur against vello_cpu's approximation). A frame drawn with damage
writes only the damaged pixels, and a frame drawn in bands is the frame drawn whole.

**DECISION: devices draw with T**, `ljos_render`'s `TileRenderer` (ARCHITECTURE.md §7), not
vello_cpu. The heap is what decides it: vello_cpu holds 53 % of the 256 KB runtime budget to draw one
frame, before the engine holds anything, where T holds 13 %, one tile of at most 4,096 pixels (an
RGB colour buffer, a clip mask and a coverage accumulator) whatever the frame's size, and less for a
small damage. Its code, in flash, is a fifth of vello_cpu's. vello_cpu is the faster on the host,
4.8 times on the whole frame and 2.2 times on the damage, so T's whole frame is the number to bring
down before E9; a whole frame is drawn at start and on a change of screen, and after that a frame
is its damage, a fraction of a millisecond for either on the host.

The desktop pays for none of this: `mise run bench:size --check` measured the minimal app at
33,188,456 bytes stripped before the change and 33,189,608 after (+1,152), 11.99 % under its budget
both times.

## E8: the host for devices with no OS

`crates/ljos_bare` is the host: no_std + alloc, no board and no engine in it. Its seams are traits,
`Display` (takes a band of lines), `Touch`, `Buttons`, `Timer` (a monotonic clock and one alarm) and
`Wait` (sleep until an interrupt says something happened). A `Program` is what it runs: the host
gives it input and the time, asks it for its next deadline and the lines that changed, and has it
draw those lines a band at a time into one caller-owned buffer. The loop never polls: when nothing
is due and no input or message is waiting it arms the timer for the program's next deadline and
waits. Messages from other cores or interrupts come through a bounded `Mailbox`, shaped like
`UiHandle` (`send` hands the message back when it is full; the host drains it on its own turn).
Damage is eight fixed line ranges, merged when a ninth arrives, so it never allocates.
`ljos_bare::testing` has the host fakes (`Bench`): a virtual clock, a display that records what it
was sent, scripted touch and buttons, and a wait that jumps the clock to the next alarm or input and
records each wake's cause.

`crates/ljos_bare/tests/host.rs` holds the behaviour against the fakes: an idle program wakes only
for its one timer or for input, and with nothing scheduled an hour passes in one sleep; a touch and
a button change what the next frame shows; a frame sends only the lines that changed; a full mailbox
hands the message back rather than grows. `examples/esp32s3-qemu` runs on it (above), so
`esp32:qemu` checks the same loop on the chip that the host checks on the fakes.

### The memory gate

`mise run check:memory` builds and runs `crates/ljos_bare/gate`, a workspace of its own so that the
engine, the runtime and the host are built without `std` (the gate's binary has std for printing and
the system allocator, as a test has). Its program, `Main.ljos`, is typed throughout and the gate
links no JS engine: a 480×480 face around the smartwatch's own clock
(`examples/smartwatch/WallClock.ljos`), whose second hand moves each second the clock reads, a mark
where the panel is touched and a bar that a button press lengthens. The gate's build compiles both
files into the pack and their bindings and handlers into Rust, as an app's build does. The rest of
the watch joins when it runs without JS: it still has expressions only the JS engine runs (`ljos
check --stats examples/smartwatch` counts them), the `@backlog` scenarios in
`features/tooling/small-devices.feature`. The gate scripts ten and a half seconds of fake
time, a tap with a slide and a press, runs `ljos_bare`'s loop over the fakes, and fails when the
program did not do what was scripted (ten ticks, one press, fifteen frames, no wake without a
cause), when the runtime's heap high-water mark is over 256 KB, or when it moved more than 1 KiB
from the number pinned in the gate. What is runtime and what is app follows one rule
(`ljos_runtime::counting_alloc`): the app is charged for its objects and what they hold; the runtime
for the program it loaded and the machinery that runs it, the engine, the loaded pack and the
loader's cache, compiled code's tables and site caches, timers, the painter and every effect or
watch, the host and its band buffer. The program's start, input and clock run in App scopes, and the
runtime's work inside them marks itself as the runtime's (`RuntimeWork`), so none of it escapes the
budget. An object an effect makes (a repeater's delegate) counts as the runtime's, which errs high.

One run on 2026-12-19 (x86_64-unknown-linux-gnu, rustc 1.98.1, debug profile):

| What | Bytes |
|---|---|
| Runtime heap high-water mark (pinned) | 125,134 (48 % of 262,144) |
| App heap high-water mark | 26,952 |
| Live at idle: runtime / app | 124,902 / 26,228, in 1,705 allocations |

Before the runtime's own work inside the program's App scopes was charged to the runtime, the same
run counted 116,997 bytes of runtime and 34,453 of app: the loader's cache, compiled code's tables
and site caches, the painter's effect and the timers the program arms moved 8,137 bytes to the
runtime's side, and the app's mark fell by 7,501. On that earlier count, the face with a timer of
its own in place of the smartwatch's clock held 103,805 bytes of runtime and 24,490 of app: the clock's file loaded from the pack, the tables of its compiled code and the
three `Ljos.Core` types it names (`Object`, `Clock`, `Instant`) add 13,192 to the runtime's side,
and the clock object with its bindings 9,963 to the app's.

In those 10.5 s the host woke 16 times: 10 for the clock's timer, 5 for touch and button events and once
at the stretch's end, when the stand-in wait stops the run before a turn; none had nothing to do.
It drew 15 frames in 55 bands, and sent the display 779 lines of the 7,200 that 15 whole frames
would be. The numbers are the host's, with 64-bit pointers: an upper bound for the
chip, whose pointers are half the size. The runtime's live memory at idle is its high-water mark:
the engine's tables and the loaded program are made once and kept, and a frame allocates nothing
the runtime keeps.

`ljos_bare` built for `riscv32imac-unknown-none-elf` (release, opt-level `s`, one codegen unit, no
LTO, as a static library that instantiates a `Host<8>` over the seams as a device would) is 1,636
bytes of `.text` and 556 of `.rodata` in its own object, and the instantiated loop adds 1,514 and
315 in the library's: 3,150 and 871 in all, before a linker drops what nothing calls. `mise run
bench:size --check` weighs the minimal app at 31,792,264 bytes stripped both on `main`'s tree and on
this step's (4.19 % under the budget): the desktop does not link `ljos_bare` (`cargo tree -p ljos -i
ljos_bare` finds no path).

### What plugs in next

- **The tile renderer (#1480, landed).** The gate's `Program::draw` fills flat rectangles; with
  `ljos_render`'s `TileRenderer` it draws the scene into an `Rgb565Target` over the band's pixels,
  and the gate then measures a renderer's tables too.
- **The engine's clock without JS (#1483, landed).** The gate's face runs the smartwatch's own
  `WallClock.ljos`, compiled ahead of time; the whole of `examples/smartwatch` replaces the face
  when the expressions only JS runs are compiled.
- **Baked glyphs (#1484, landed).** `ljos_glyphs` becomes the renderer's `GlyphMasks`, so text costs its
  subset's bitmaps and no font engine.
- **The board (E9).** Its panel over the RGB interface, touch on I2C and the button implement the
  same seams; its `Timer` arms SysTimer's alarm and its `Wait` masks interrupts before it checks and
  `waiti`s, where the QEMU example arms no alarm and waits with interrupts left off.

## Decisions

- **The CI target for the no_std check is `riscv32imac-unknown-none-elf`.** It is a tier-2 target
  rustup installs with no extra toolchain, so a runner checks the no_std core without Espressif's
  Xtensa fork. The board's own program checks for `xtensa-esp32s3-none-elf` through `espup`, in
  `check:esp32`, where that toolchain is installed.
- **The host for small devices is a general crate**, not a board crate: it names seams (a display
  that takes lines, a touch source, buttons, a monotonic timer, a wake-up), and the ESP32-S3 board
  lives in an example that implements them. Nothing in a runtime crate names a board.
- **The device runs what was compiled ahead of time only.** Whether a typed tier-1 interpreter
  without QuickJS becomes the fallback for what AOT cannot compile yet is decided when E2 has
  measured what the watch still needs; until then, a handler AOT cannot compile is a build error for
  a program without the engine.
- **A device draws with T, Ljós's own tile renderer, not vello_cpu** (E7, measured above): a quarter
  of vello_cpu's heap for a frame and a fifth of its code.

## Baked glyphs

A device has no room for a shaper, a font file's tables or an outline rasterizer, but what it shows
is known when the program is built. `ljos glyphs <dir> -o <file>` (crate `ljos_glyphs_bake`) bakes
the characters a shaken build keeps of its fonts (`kept_characters`: its strings, its catalogues'
translations, what its formatting writes) at the text styles it reaches (the default and every
`font` group; a group with two constant branches bakes both). A style computed while the program
runs is an error naming its file and line (`--style` bakes one by hand and makes it a warning); a
family no font serves is a warning, and the bake sets it in the nearest. On the device `ljos_glyphs`
(no_std + alloc, depends on `thiserror` only, in `check:nostd`) reads the blob in place from flash
and lays plain text out: wrapping at spaces, after hyphens or anywhere, eliding with "…", alignment,
letter and word spacing, line height. A character the bake lacks shows the font's replacement glyph
and is counted (`Layout::missing`).

**Same layout as the full engine.** The bake keeps each font's unsnapped advances and kerning (the
engine decides where lines wrap by them) and each size's snapped advances, metrics and the right
edge of each glyph's outline as the engine measures it (the engine places glyphs and measures lines
by them, and breaks a line again shorter where its last glyph's ink would cross the width). The
layout is the engine's own greedy breaker over characters: the same break opportunities (UAX #14,
or break-all), the same fallback inside a word, the same hanging spaces. `ljos_glyphs_bake`'s conformance test
lays out a corpus of strings in every wrap, elide and alignment mode at seven styles and widths from
1 to 400 px, on both, and asserts glyph for glyph the same characters, positions in 1/64 px, line
ranges, line widths and heights. A picture test draws the same strings both ways and bounds the
difference: the bake rounds each glyph's pen and the baseline to a whole pixel, so the ink's centre
moves by at most √0.5 px and ink stays within 5 %.

**Measured** (riscv32imac, `opt-level = "s"`, panic abort, `crates/ljos_glyphs/examples/device.rs`):

| what | bytes |
|---|---|
| `.text` + `.rodata` of the layout and mask reading | 13,908 + 289 = 14,197 |
| heap high-water, "12:45" (5 characters, 1 line) | 672 (the layout keeps 116) |
| heap high-water, 110 characters wrapped to 4 lines | 5,796 (keeps 1,352) |
| heap high-water, 110 characters elided to 1 line | 5,364 (keeps 332) |

The bake is read where it lies, so it costs flash, not RAM. A4 against A8 on the test bake (the
bundled Liberation Sans, regular and bold, upright and slanted, 11 to 24 px): 54,999 B against
89,960 B; the pictures differ by a mean of 4.2 and at most 14 of 255. A4 is the default (`--a8`
keeps eight bits).

| face (test bake) | A4 masks B | A8 masks B |
|---|---|---|
| 11 px 400 | 2,394 | 4,549 |
| 12 px 400 | 2,887 | 5,414 |
| 14 px 400 | 3,626 | 6,883 |
| 24 px 400 | 9,554 | 18,296 |
| 16 px 400 italic | 5,578 | 10,635 |
| 20 px 700 | 7,342 | 14,048 |
| 18 px 700 italic | 7,158 | 13,675 |

The smartwatch reaches 24 styles and 104 characters: 700,078 B at A4 (1,327,755 at A8), of which
the 84 px thin and 92 px light clock faces are 104,786 and 125,622 B and the 58 to 66 px faces 55 to
71 KB each, while every face from 12 to 28 px is 2.9 to 14 KB.

**The mask a renderer takes.** `Layout::masks()` yields `ljos_glyphs::Mask { x, y: i32, width,
height: u16, coverage: Coverage, data: &[u8] }`: a rectangle of whole pixels from the layout's top
left and `height` rows of coverage, A8 a byte a pixel or A4 ⌈width/2⌉ bytes a row with the left pixel
in the high nibble (coverage = nibble × 17; `Mask::at` reads either). The tile renderer's seam takes
that and a colour and blends by coverage into its line buffer; nothing else of the bake reaches it.

**`ljos_text` is not split.** Its public types are `ljos_render`'s (`GlyphRun`, `PositionedGlyph`,
`Decorations`, `FontTables`) over peniko and kurbo, and its whole job is driving parley, fontique,
harfrust, skrifa and ICU segmentation; a no_std `ljos_text` behind a feature would hold nothing.
The seam is where `ljos_quick`'s `Text` asks for a layout: once `ljos_render`'s scene types build
without std (the tile renderer's step), a `Text` on a device asks `ljos_glyphs` there instead of
`TextEngine`. Until then the device path is the separate crate.

**Not baked yet.** Every face holds every character, though the large clock faces show only digits
(per-style character sets would take the watch's bake under 200 KB); ligatures are reported, not
baked; locale digits and month names come in only through catalogues; right-to-left and complex
scripts need the shaper; synthetic bold is a warning and drawn regular, a synthetic slant is
skewed at bake time.

The desktop minimal app links neither crate (its size report names no `ljos_glyphs`,
`ljos_glyphs_bake` or `ljos_compiler`; the `ljos` crate's `build` module is behind a feature it
leaves off), so `bench:size` is the same before and after: 31,785,992 B stripped, 4.21 % under its
budget.
