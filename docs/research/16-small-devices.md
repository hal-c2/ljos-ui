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

Neither measurement exists yet: the host gate is step E8 and the board's log step E9, and their
scenarios in `features/tooling/small-devices.feature` are `@backlog`. Nothing in CI holds this
budget today. The number will be measured two ways:

- **On the host, in CI (E8).** A counting allocator tags each allocation with whose it is (runtime
  or app) and keeps each side's high-water mark while the smartwatch loads, takes a touch and runs a
  minute. Statics come from the section sizes of the built program (`.data`, `.bss`). The loop's
  stack is reserved, not guessed: the run happens on a thread whose stack is the size the board
  gives its loop, so a run that needs more overflows and fails, and that size is counted whole.
  The gate adds the runtime's heap high-water mark, its statics and the reserved stack, fails when
  the sum is over 256 KB, and names the part that went over.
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
