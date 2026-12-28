# 16. Small devices: the runtime in 256 KB

Status: plan and first measurements (2026-12-12). Steps land as their own PRs; each adds its numbers here.

The goal is to run `examples/smartwatch` on a microcontroller with no operating system, made from the
same parts that run it on a desktop. There is no separate build for small devices: the parts gain
features that a desktop keeps on and a device turns off, the way the tree-shaking plan
([14](14-tree-shaking.md)) turns off what a program's QML does not reach. What lies between a device
and a desktop, and how an author picks a point, is [note 17](17-size-tiers.md).

The first board is an ESP32-S3R8 with a 2.1" round 480×480 IPS panel and capacitive touch: two
Xtensa LX7 cores at 240 MHz, 512 KB of on-chip SRAM, 8 MB of PSRAM, 16 MB of flash, and a button.
Code runs from flash, so program size is a flash budget (16 MB, shared with the compiled files and the fonts),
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
on 2026-12-16 (`b61a09b0a`, `--shake types`) at 33,182,312 bytes and moved the budget there;
on 2026-12-26 (`dc3b40ccd`) it was 33,175,304 bytes (docs/BENCHMARKS.md, "What a program
weighs"). Step E2's PR measures this table again with the same command, and refreshes the budget if
`main` has shrunk further.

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
| E10 | the whole `examples/smartwatch` compiled ahead of time with no JS engine, on the emulated ESP32-S3 and at the board's seam, held to the desktop's picture | `small-devices.feature`'s face, `esp32:qemu --program smartwatch` |

## Booting in QEMU

The board is not always at hand, and CI has none, so the no_std core is first booted in Espressif's
fork of QEMU (`-machine esp32s3`). `mise run esp32:qemu` builds `examples/esp32s3-qemu` for
`xtensa-esp32s3-none-elf` on the esp toolchain (espup), turns it into an 8 MB flash image with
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
A device's `ready` is a flag per source beside the queue, never refused, since an interrupt that
fires once for its input has nowhere to keep news the mailbox turned away.
Damage is eight fixed line ranges, merged when a ninth arrives, so it never allocates.
`ljos_bare::testing` has the host fakes (`Bench`): a virtual clock, a display that records what it
was sent, scripted touch and buttons, and a wait that jumps the clock to the next alarm or input and
records each wake's cause.

`crates/ljos_bare/tests/host.rs` holds the behaviour against the fakes: an idle program wakes only
for its one timer or for input, and with nothing scheduled an hour passes in one sleep; a touch and
a button change what the next frame shows; a frame sends only the lines that changed; a full mailbox
hands the message back rather than grows, and still takes a device's news. `examples/esp32s3-qemu` runs on it (above), so
`esp32:qemu` checks the same loop on the chip that the host checks on the fakes.

### The memory gate

`mise run check:memory` builds and runs `crates/ljos_bare/gate`, a workspace of its own so that the
engine, the runtime and the host are built without `std` (the gate's binary has std for printing and
the system allocator, as a test has). Its program, `Main.ljos`, is typed throughout and the gate
links no JS engine: a 480×480 face around the smartwatch's own clock
(`examples/smartwatch/WallClock.ljos`), whose second hand moves each second the clock reads, a mark
where the panel is touched and a bar that a button press lengthens. The gate's build compiles both
files into Rust, the files as constants the engine reads in place and their bindings and handlers
as functions, as a device's build does. The rest of
the watch joins when it runs without JS: it still has expressions only the JS engine runs (`ljos
check --stats examples/smartwatch` counts them), the `@backlog` scenarios in
`features/tooling/small-devices.feature`. The gate scripts ten and a half seconds of fake
time, a tap with a slide and a press, runs `ljos_bare`'s loop over the fakes, and fails when the
program did not do what was scripted (ten ticks, one press, fifteen frames, no wake without a
cause), when the runtime's heap high-water mark is over 256 KB, or when it moved more than 1 KiB
from the number pinned in the gate. What is runtime and what is app follows one rule
(`ljos_runtime::counting_alloc`): the app is charged for its objects and what they hold; the runtime
for the program it loaded and the machinery that runs it, the engine, what it keeps of the loaded files and the
loader's cache, compiled code's tables and site caches, timers, the painter and every effect or
watch, the host and its band buffer. The program's start, input and clock run in App scopes, and the
runtime's work inside them marks itself as the runtime's (`RuntimeWork`), so none of it escapes the
budget. An object an effect makes (a repeater's delegate) counts as the runtime's, which errs high.
On a host with threads a scope is that of the thread that opened it: any other thread is the
runtime's unless it opens an App scope of its own. The gate has one thread.

One run on 2026-12-27 (x86_64-unknown-linux-gnu, rustc 1.98.1, debug profile):

| What | Bytes |
|---|---|
| Runtime heap high-water mark (pinned) | 47,752 (18 % of 262,144) |
| App heap high-water mark | 30,184 |
| Live at idle: runtime / app | 47,520 / 29,364, in 469 allocations |

The runtime's mark was 92,974 bytes, in 1,171 allocations, while every type a module registered was
described at once: the face held the methods and properties of the item models, the proxies and the
locale's enums, none of which it uses, and paid for each method they were given. A type is now
described at its first use (ARCHITECTURE.md §5.5).

It was 123,118 bytes while the engine decoded the program's files onto the heap and
its lists grew by doubling (Heap, below), and 125,134 before that.

Before the runtime's own work inside the program's App scopes was charged to the runtime, the
125,134-byte run counted 116,997 bytes of runtime and 34,453 of app: the loader's cache, compiled code's tables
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
  `WallClock.ljos`, compiled ahead of time. The whole of `examples/smartwatch` now runs too (E10).
- **Baked glyphs (#1484, landed).** `ljos_glyphs` becomes the renderer's `GlyphMasks`, so text costs its
  subset's bitmaps and no font engine.
- **The board (E9).** Its panel over the RGB interface, touch on I2C and the knob implement the
  same seams; its `Timer` arms SysTimer's alarm and its `Wait` masks interrupts before it checks and
  `waiti`s, where the QEMU example arms no alarm and waits with interrupts left off. It builds
  (below); what is left is running it on the board.

## E9: the board adapter

`examples/esp32s3-board` runs `ljos_bare` on the Elecrow CrowPanel 2.1" rotary display
(ESP32-S3R8: 512 KB SRAM, 8 MB octal PSRAM; an ST7701S 480×480 panel on the RGB interface, a
CST826 touch controller and a PCF8574 expander on I2C, an EC28 encoder with a push switch). Like
`esp32s3-qemu` it is outside the workspace, on the esp toolchain and esp-hal 1.3, and its program
is the memory gate's: `crates/ljos_bare/gate` is now a no_std library (the `Main.ljos` program,
generic over the counting allocator) with the gate's binary behind its `bench` feature, so the
board's heap numbers are the gate's on the chip. The smartwatch takes its place at one marked line.
Nothing in `ljos_bare` or a runtime crate names the board: what the board needed and other boards
will too went into `ljos_bare::input` (a quadrature decoder, button levels to press and release
events, a touch contact to down, move and up, and the sampling window below), tested on the host
in `crates/ljos_bare/tests/input.rs`.

How each seam is met:

- **Display.** The frame lives in PSRAM, 460,800 bytes of RGB565, and LCD_CAM's DPI output
  streams it to the panel through a ring of DMA descriptors whose last links to its first, so a
  refresh costs the CPU nothing. `flush` copies a band into the frame and writes back just those
  lines from the data cache (a row is 960 bytes, so a band starts and ends on 64-byte cache
  lines). No second frame and no bounce buffers: a band written while it is being scanned shows
  half new for one refresh.
- **Touch and the knob's press.** Both are read through the expander, and the expander's interrupt
  output reaches only a pull-up on this board (schematic U3 pin 14 to R18), not a GPIO. So they
  are sampled, but only while someone is there: a SYSTIMER alarm samples every 20 ms from boot,
  from each knob detent, and while a finger is down or the knob held, and for 10 s after; then
  nothing is armed and the core sleeps until the program's own deadline. On an idle device a
  touch is noticed after the knob turns. Each sample reads the touch report whatever the
  controller's interrupt line reads, since a pulse on it can fall between two samples. A sample
  whose reads fail is no sign of use, so a bus that stops answering is retried for the 10 s and
  then left until the next detent. A sample that finds nothing is counted as a wake with nothing
  to do, so the cost shows in the loop's numbers.
- **The knob's turns.** GPIO interrupts on both encoder lines feed the quadrature decoder; only
  a whole detent puts a message in the mailbox, so half a detent wakes nothing. The detents are
  where both lines read high or both low, not wherever the lines read at boot, so a knob turned
  while the board starts counts from the next detent. A detent one way and one back sum to no
  turn but still start sampling.
- **Timer.** SYSTIMER's counter is the clock (the host's and the engine's); alarm 0 is the
  program's deadline, set in legs the comparator can hold.
- **Wait.** `rsil` masks interrupts to level 5, `ready` is asked, and `waiti 0` unmasks and sleeps
  in one instruction, so an interrupt that lands after the question still ends the sleep.
- **Heap.** Two regions: 160 KiB of internal SRAM, and the PSRAM the frame leaves (some 7.6 MB).
  An allocation of 16 KiB or more is tried in PSRAM first, anything smaller goes to SRAM, and
  either falls back to the other. The gate's program fits in SRAM alone; the smartwatch needs
  megabytes (E10). esp-alloc notes that atomics in PSRAM do not work on the S3, and an allocator
  cannot tell which allocations hold one, so a type holding an atomic must stay under 16 KiB and
  SRAM must not fill: once it does, small allocations spill into PSRAM too. QEMU's PSRAM keeps
  atomics, so whether the watch stays clear of that is for the board to show.
- **What it says.** Over USB-Serial-JTAG: what it found at boot, then once a minute, on a turn it
  ran anyway, the heap's high-water mark by owner, the stack it never used (painted at boot), and
  the loop's wakes by cause, frames, bands and lines.

`mise run check:esp32` builds both ESP32-S3 examples on the esp toolchain, runs the board's host
tests (its touch report, expander port and alarm legs), and prints what each image takes; a
machine without the toolchain is told what is missing in one line. CI does not run it yet: that
needs a job that installs the toolchain with espup.

### Measured (on the desktop, 2026-12-19)

`mise run check:esp32`, esp toolchain rustc 1.100.0-nightly (860c29730 2026-11-16), release
(`opt-level = "s"`, fat LTO):

| Image | Flash | of it: .text / .rodata / copied to RAM | Internal SRAM statics | of it: code / .data / .bss | Left for the stack |
|---|---:|---|---:|---|---:|
| `esp32s3-qemu` (reactive core, no engine, 64 KiB heap) | 115,697 B | 91,597 / 15,564 / 8,536 | 75,160 B | 6,868 / 1,668 / 66,624 | 266,600 B |
| `esp32s3-board` (the gate's program on `ljos_engine`, 160 KiB heap) | 1,646,013 B | 1,369,613 / 250,240 / 26,160 | 192,792 B | 11,988 / 14,172 / 166,632 | 148,960 B |

The board's flash is a tenth of its 16 MB. Of the 1,305,941 bytes of code an earlier build had, by crate:
`ljos_engine` 656,534, `core` 147,964, `alloc` 87,075, `hashbrown` 85,172, `ljos_ir` 52,965,
`ljos_reactive` 38,770, `ljos_i18n` 32,589, `esp_hal` 25,530, `postcard` 20,523. Some 30 KB
of it is postcard *serialization* (`ljos_ir::aot::content_key` and what it reaches), which a
device that only loads a compiled pack should not need; that is the first place to cut. The
`.bss` is mostly the heap (163,840) and the DMA descriptors (1,380), with 1,412 B of other statics; the PSRAM frame is not in it.

The heap the program reaches is the gate's, since it is the same program and allocator:
`mise run check:memory` on the host gives a runtime high-water mark of 125,134 B (budget
262,144) and 26,952 B for the app, 152,086 B together, under the 160 KiB the board gives its heap. The board's own
figures (heap by owner, the stack left unpainted, wakes by cause) come over USB-Serial-JTAG once
it is flashed, which this step does not do.

## E10: the whole smartwatch on the chip

`examples/smartwatch/device` builds `examples/smartwatch` (the watch on ljos.dev) for a device: its
build script is a call to `ljos::build::Device`, which compiles every file the watch reaches ahead of
time, TypeScript included, and bakes its glyphs; the program links no parser, no font engine and no
QuickJS. `tests/picture.rs` draws it on the host through the same
`ljos_bare_ui` path the chip takes and holds it to the desktop's picture
(`features/tooling/small-devices/smartwatch-0941.png`); `small-devices.feature`'s face scenario is
that test. `mise run esp32:qemu --program smartwatch` boots it on the emulated ESP32-S3 at 454×454,
the round panel of the watch on the site, and compares QEMU's panel with the same picture
(`LJOS_ESP_WATCH_PICTURE` names another). On the board it sits at the program's seam, centred on
the 480×480 panel.

![QEMU's panel above, the desktop below: awake at 09:41, always-on at 20 s and at 62 s](16-small-devices/qemu-vs-desktop.png)

QEMU's panel against the desktop at three moments of the same start time, pixels that differ by more
than RGB565's banding:

| moment | differs | why |
|---|---:|---|
| awake, 09:41 | 0.90 % | the second hand: the desktop's picture is taken 1.5 s in, QEMU's first frame at :00 |
| always-on, 20 s (asleep after the `idle` timer's 15 s) | 0.04 % | anti-aliased edges |
| always-on, 62 s (the minute's tick, the burn-in shift moved) | 0.05 % | anti-aliased edges |

Two things looked like the device's fault and were not:

- **The content key on Xtensa.** blake3 1.8.9 hashes an input longer than one 1 KiB chunk wrongly when the esp
  Xtensa toolchain builds it at `opt-level = "s"`, so `ljos_ir::aot::content_key` of `logic/dial.ts`
  on the chip did not match the build's and the engine refused the file. On `xtensa` the key is now
  fed in 1 KiB pieces, which gives the same hash (a host test holds the two equal). The refusal now
  says why compiled code missed a script (none registered, none made from this file as it loaded,
  a different count of expressions, the script left out), which is how this was found.
- **QEMU's picture.** `screendump` pads each line of its PPM to a multiple of four bytes and the header
  does not say so: a 454-pixel line is 1,364 bytes, not 1,362. Read where the header puts them, the
  lines slide by two thirds of a pixel each line down and their colours rotate, which looks like a
  sheared, discoloured watch. The 480-pixel bands are 1,440 bytes, a multiple of four, which is why the
  bands never showed it. `esp32:qemu` now writes each picture again without the padding.

**Speed.** QEMU runs the chip's code some 200 times slower than the host runs the same program: load
and the first frame take 6.7 to 7.9 s in QEMU and 37 ms on the host (load 20.7 ms). A tick on the host
advances the scene in 0.2 to 0.4 ms, finds the damage in 0.2 to 0.3 ms and draws all 29 bands in 15 to
18 ms; in QEMU the awake watch's one-second tick cannot keep up, so its frames follow each other with
no wait between, and the task counts frames drawn back to back as one. After 15 s the watch sleeps
and ticks once a minute, so `--shots <dir> --count 3` with `LJOS_ESP_QEMU_TIMEOUT=90` takes the three
moments above; more frames take a minute each. QEMU's speed says nothing of the chip's.

**Memory.** The runtime the memory gate measures is unchanged (`check:memory`: 125,134 B of
262,144). The watch itself is far bigger than the gate's program: on the host 9.07 MB live after
load in some 53,000 allocations (high-water 9.47 MB); in QEMU a high-water mark of 6.93 MB after some
96,000 allocations made, 3.17 MB of it charged to the runtime and 3.76 MB to the app, with esp-alloc
using 7.23 MB of 8.55 MB. So the QEMU example and the board give the heap the PSRAM the frame leaves
(E9's Heap).

**What fills the heap** (E11, #1544). DHAT ran on a debug host build of the device crate's test
`time_moves_the_hands_and_nothing_else_wakes_the_watch` (`valgrind --tool=dhat` on the test binary,
`--exact --test-threads=1`). Its peak is 10,156,824 B in 52,892 blocks, close to E10's 9.07 MB in some
53,000. By what allocated it:

- **The reactive graph, 3.54 MB** (35 %, 13,600 blocks). Of that, 2.0 MB is node pages: nine pages
  of 1,024 slots at 216 B each, made whole because this is the standard library. A further 279 KB is
  the scope table.
- **The engine's object records, 2.88 MB** (28 %, 18,200 blocks). These include:
  - the object table: 508 KB;
  - the node-to-property map: 262 KB;
  - the binding closures: 583 KB in 3,500 blocks;
  - the types' static metadata: 343 KB;
  - the per-node writes: 314 KB;
  - the field reads: 193 KB;
  - the AOT tier's programs: 210 KB.
- **The decoded IR, 1.14 MB** (11 %, 4,000 blocks). These are postcard's sequences, copied out of
  the program's bytes.
- **The render tree and the bare UI, 1.28 MB.** The render tree's node table alone is 492 KB. The
  glow's layers are 24 KB, and the scene's attach is 80 KB.
- **The test's own two frame buffers, 0.83 MB.** A device does not have these.
- **The rest:** the Repeater's delegates take 9 KB and glyph layout 12 KB. The glyphs themselves
  are baked into flash (below).

So the watch's heap is its live model: objects, nodes and bindings. It is not pictures and not
text.

**What a device keeps** (decision). A device should keep the live model and nothing more. Today
it also keeps two parts of the peak, which it is not to keep:

- **The room four tables leave by doubling.** The objects, render nodes and scopes tables and the
  node-to-property map make up 1.54 MB, and each can have up to twice what it holds. Without the
  standard library the graph's node pages already grow as they fill, which is part of why QEMU's
  peak, 6.93 MB, is below the host's.
- **The decoded IR, 1.14 MB.** The device decodes both packs into compiled files, and the engine
  its screen holds keeps them for as long as the screen runs: a copy of bytes already in flash.

#1585 removes both: without the standard library those tables no longer double, and the files are
read where they lie in flash (Heap, below). `esp32:qemu` holds the watch to its heap's high-water and
live allocations, so either part growing back fails the run.

**Flash** (2026-12-22, esp toolchain, release). With the watch, QEMU's app image is 4,136,832 B,
341,824 B more than when its files were an embedded pack: the constants that replaced the pack are
larger than its packed bytes (.rodata 1,638,488 B, from 1,254,084 B), and the code that decoded it is
smaller (.text 2,432,821 B, from 2,484,209 B). That is 8,064 B over the factory partition of a 4 MB
flash, so the QEMU image is made for 8 MB, where it takes 49.70 % of the partition. The board's image is
4,110,325 B (.text 2,420,233, .rodata 1,643,040, 47,052 copied to RAM), a quarter of its 16 MB,
with 213,844 B of internal SRAM statics and 127,912 B left for the stack. The constants stay out of
that SRAM: QEMU's image keeps 168 B more in it than it did with the pack. The baked glyphs are some
700 KB of the flash (below).

`ljos::build::Device` (2026-12-28, #2010) keeps of `Ljos.Design` only the files the watch reaches,
where the build script before it kept them all: QEMU's app image is 4,226,960 B, from 4,411,056 B
the same day (the runtime had grown since the 22nd), and the heap's high-water is 4,970,725 B, from
4,975,261 B. The board's image is 4,212,045 B (.text 2,664,201, .rodata 1,498,312, 49,532 copied to
RAM), with 216,324 B of SRAM statics and 125,432 B left for the stack.

**Heap** (E11, 2026-12-22, QEMU, release). Without std the runtime's tables no longer double: the
engine's objects, contexts and node keys, its signal connections and their by-object index, the
graph's scopes and the render tree's nodes are `ljos_runtime::slots` tables, pages of 1,024 that grow
by a bounded step. A secondary table (the by-object index) gives a page back to the allocator as soon
as its last value goes; a primary table keeps the page that emptied last, so one value made and
dropped over and over makes no page each time, and gives it back when another page empties. With std
they stay slotmaps, so the host is no slower. Stripping the IR is a build's choice: the watch's build
makes its code with `ljos_compiler::aot::generate_stripped`, and any other build for an engine
without JavaScript must choose it too (`generate` keeps the file whole). Stripped, the IR the
program embeds leaves out its scripts' text and the translation catalogue list
(`CompiledFile::translations`); the values the file translates stay where it uses them
(`Literal::Translatable`), and so does the module's text, as the engine reads it at load. The file
keeps a digest of what was dropped (`CompiledFile::stripped`, IR version 23), so its content key,
which the compiled code is keyed to, still changes with a script's body. On the main the change
was first made on, the watch's high-water in QEMU fell from 7,119,114 B to 6,677,116 B (runtime
3,345,771 to 2,686,871 B; app 3,773,343 to 3,990,245 B, a shift of charge, traced below), with
esp-alloc using 6,978,972 B (7,421,724) and the panel pixel for pixel what it was. On top of #1597's
drawing (8b3094bae) the watch's high-water is 6,866,928 B (runtime 2,963,831 B, app 3,903,097 B),
with 53,011 allocations live of 96,230 made and esp-alloc using 7,170,892 B of 8,552,448 B.
`check:memory`'s runtime fell to 123,118 B. `esp32:qemu` now holds a program that
`bench/baseline/esp32-heap.json` names to its high-water and live allocations, 2 % more allowed.
Until then the heap's lines (`esp32:qemu`, the board's and `check:memory`'s) counted every allocation
made since boot as the allocations live; they now print the ones live and, after them, those made.

**What the app part's growth was.** Every allocation of the image was recorded with its call stack
over QEMU's gdb port, and the replay gives the UART's own numbers to within 4 B. The app held no more
objects than before. A page of a table is charged to whoever's object needed it, and while the watch
is made that is the app: the pages of `objects` (180,224 B), `node_keys` (49,152 B), the connections'
index (28,672 B) and the connections (14,336 B), 272,384 B in all, from `make_slot` and `reach` in
`ljos_runtime::slots`. The doubling tables before them were single blocks that kept the charge of
their first allocation, the runtime's. The scripts' text that left the IR took some 72,000 B off the
app's side at the same time. (The images traced are the two on #1597's drawing, whose app part grew
by 202,026 B.) The pages stay the app's, as they hold its objects.

**Files in place, and room as needed** (#1585, 2026-12-22, QEMU, release).

| | Before | After |
|---|---:|---:|
| High-water, B | 6,866,928 | 5,032,785 |
| runtime's part | 2,963,831 | 2,588,379 |
| app's part | 3,903,097 | 2,466,815 |
| Allocations live | 53,011 | 34,142 |
| esp-alloc's use, B | 7,170,892 | 5,233,572 |

The panel's picture is byte for byte what it was. Three things changed:

- **The compiled files are constants in flash.** 862,787 B in 15,138 blocks was the decoded IR. Which
  of it is read after load was measured on the host, with every read of the placed constants traced
  (valgrind's lackey, `examples/smartwatch/device`'s test that lets 62 s of the clock pass): of
  1,026,684 B, load touches 593,094 B, and the ticking face after it 1,599 B, all of them binding
  records and their parameters. The names the constants point to are not in those numbers, the
  scripts' text is. The face makes no object after load. One that does, a delegate or a `Loader`'s
  item, reads its file's component tree, assignments and handlers again, so a device that had freed
  them could make none. Freeing them would not lower the high-water mark either, which load sets.
  So the build writes each file as Rust `static`s (`ljos_compiler::aot::place`) and the engine reads
  them where they lie (`MapSource::from_placed`, `ljos_engine`'s feature `in-place`). An expression's
  tier-1 program, kept for when its compiled code gives up, is now made the first time it is run:
  130,100 B before, 4,828 B after.
- **A table's page is 16 KiB at most**, not 1,024 slots of any size. The render tree's one page was
  475,136 B whatever the face drew; its pages now take 274,688 B.
- **Lists that grow do so by a quarter, not by doubling**, and those whose length is known are made to
  it (`ljos_runtime::room`): an object's nodes by property (373,632 B before, 43,256 B after, for
  which the objects' own pages went from 202,752 to 239,616 B), what a binding wrote over (195,472 to
  61,728 B), the fields each object's readers read, the scopes' node lists and the paths of shapes.

What is left is the live model: node pages 1,683,200 B, binding closures 435,312 B, render nodes
274,688 B, objects 239,616 B. The largest lists that still double are the graph's own queues, 4,096 B
and less. The hash tables, which grow by powers of two, hold some 168 KB, the largest of them a type's
members by name (`MetaObject::lookup`, 75,100 B in 154).

## E11: what the device drew differently from the desktop

`ljos_bare_ui` now draws what it used to leave out: shape gradients and `fillItem`, `Grid` and
`Flow`, a `Drag`'s axes, limits and snapping, a glow around text, and the rest of `MultiEffect`
(blur, brightness, contrast, saturation, colorization and a mask). It also has a `Rectangle`'s
`gradient`, the rest of an item's `layer` (`sourceRect`, `textureSize`, `wrapMode`,
`textureMirroring`, `live`, and `mipmap`, `format`, `samples`, `effect` and `samplerName`, kept
and unused as on the desktop), the `populate`, `add` and `move` transitions of `Row`, `Column`,
`Grid` and `Flow`, a `Flow`'s `Positioner` and a glow inside a sampled layer brought up to date
before the layer's picture is taken (#1592). Each one has a scenario in
`features/tooling/small-devices.feature` held to the desktop's picture by the step
`Then a device draws the window as the desktop does`. That step compiles the scenario's files once,
runs them on the device's engine without JavaScript on the same virtual time and input, draws them
with T in 32-line bands, and lays both pictures over black and blurs each by its 3 by 3
neighbourhood before it compares them. It fails when a handler needs JavaScript or when, after the
blur, more than 1 % of the pixels (or the share the step names) differ by more than ΔE 10. So a pass
says the two look alike, not that their pixels are identical.

**Memory.**

- **The glow is A8.** A shadow or glow is now a coverage picture of one byte a pixel, tinted when it
  is drawn (`DrawOp::Coverage`, which only T draws), not an RGBA picture. The clock hands' glow in
  `tests/effect.rs` is 81×120 px: 9,720 bytes, where it took 38,880.
- **The other effects need a picture.** Blur, brightness, contrast, saturation, colorization and a
  mask cannot be drawn from the live nodes. An effect that has any of them draws its source once into
  an RGBA picture of the area the source paints plus the blur's reach (4 bytes a pixel, its colours to 565
  precision), and shows that picture in place of the source. The picture is made again only when what
  the source paints changes. An effect with only a shadow still draws the live source and pays only
  for the A8 glow.
- **A layer is a picture only when something samples it.** An item whose layer is enabled costs
  nothing until a `ShapePath.fillItem` samples it. Then the scene keeps one RGBA picture of the
  item's box, w × h × 4 bytes (1,600 for the 20×20 tile in `tests/fill.rs`), and a hidden copy of
  its nodes that says when to draw it again. A layer cut to a `sourceRect`, taken at a
  `textureSize` or mirrored keeps a second picture beside it, of the size it is given, made again
  only when the first is or those properties change. A layer that is not `live` keeps its first
  picture and its copy is not compared again. The picture and its copy go when the last path that
  fills with it fills with something else or is destroyed, though the layer stays enabled, and
  come back when one asks again. A `textureSize` past what the picture budget below holds leaves the reader its fill colour. A
  `MultiEffect`'s `maskSource` is not one of these pictures: the effect draws the mask's coverage
  itself, one byte a pixel, at the mask's own size.
- **A Row, Column or Grid remembers only when it has transitions.** One with `populate`, `add`
  or `move` keeps where it put each child, an entry a child in a map of the engine's, and one
  more for each child a transition is moving; one without keeps nothing and places its children
  at once. A Flow always keeps where it put each child, as the desktop's does, so one given a
  `move` later moves what it had placed. A child that leaves for another parent takes nothing of
  its old one along: the run moving it ends where it is (unless its new parent began one of its
  own), as Qt's ends, and its `Positioner` keeps what it was last told until another Flow places
  it, as Qt's does.

The smartwatch's glowing hands now hold a quarter of the memory they held. The watch uses no other
part of this.

**One cap for every picture.** Layer pictures, `MultiEffect` pictures, the A8 glow and the masks an
effect settles all draw from one budget, `PictureBudget` in `ljos_bare_ui`, which a `Screen` (or the
board's program) sets with `Screen::set_picture_budget`. Its default, `DEFAULT_PICTURE_BYTES`, is
768 KiB. On the watch's board PSRAM is 8,388,608 B; the 480×480 RGB565 frame takes 460,800 of it
and a 16-line band 15,360, and E10 measured the watch's high-water mark at 6.93 MB with no picture
beyond the glow. That leaves about 0.98 MB; the budget keeps a fifth of it back for headroom, which
the heap's own fragmentation needs.

- Each size is computed with checked arithmetic and each buffer grows with `try_reserve_exact`, so a
  picture too big for the heap is refused the same way as one past the budget: never an abort. That
  covers the work buffers too (the band an effect's source is drawn in, the blur's line and
  kernels), and a blur's reach is capped in the picture's own pixels, so an effect box shrunk to
  almost nothing cannot ask for a mask past counting.
- A refused layer leaves the `ShapePath` its plain fill colour; a refused effect draws its source
  live, without the effect; a refused glow draws no glow. The engine warns once, under
  `ljos.device.pictures`, naming the item, the picture's size in pixels and bytes, the limit and what
  others hold. It asks again only when the picture's size or the budget changes, or when a frame
  frees what the frame before held: then once, in that frame. So a refusal costs nothing per frame.
- An owner is credited only with memory its new picture draws over or lets go: a shadow kept to be
  reused, a layer's old picture that nothing else holds, and only when that memory is exactly the
  new picture's size, so memory kept larger is never counted smaller. A picture let go while
  something still draws it (the last frame, a reader that has not painted again, an effect's
  display list) stays counted for every owner until nothing holds it, so what is held never passes
  the budget, even between pictures and across a budget change.
- A budget that changes keeps each layer picture that still fits, a frozen (`live: false`) one too,
  and refuses one that does not; effects let their pictures go. The next frame takes the order every
  frame does: effects first, since a layer's picture has theirs in it, made again from what their
  sources paint now, then the layers refused, taken again. So pictures kept come first, then the
  effects', then the layers'. One not drawn holds none. A lower budget lets the scene's work buffers
  go, and the budget forgets an item or effect that is gone at the end of each frame.

#1597's check of a texture's size against memory was a stand-in for this cap, and it now asks the
same `PictureBudget`: the copy a `sourceRect`, `textureSize` or mirror makes is asked of the layer's
`Room` before anything is allocated: the cut and mirrored copies through `Room::pixels`, the smooth
resize's buffers through `Room::admit`, as many bytes as `ImageHandle::resize_bytes` says it may ask
for, which `resized` then asks the heap for and never aborts on, with the picture they are made from
held beside them. One past the budget, or one whose size overflows, leaves the reader its fill
colour through the same refusal and its one warning, and there is no second check. So a device has
one number that bounds every picture it keeps, wherever the picture came from.

**What a device run cannot follow.** The device step replays the scenario's input on the device's
engine. A device has only a finger on its panel and time, so a scenario that takes a step the device
cannot follow (a key, a wheel, a click held with a modifier, more than one finger, setting a
property or calling a method from the step, accessibility actions, a host's menus, dialogs or
sensors, a file changed under a running app, the clock or time zone changed once loaded) makes the
device step fail and name the step, rather than compare a picture the device never got the input
for. The step also fails when the device's engine logs a refusal for want of JavaScript while it
runs, not only at load. Each replayed frame stops at the next timer's deadline as the desktop's
stepping does, so a timer fires at the same virtual moment on both.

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
