# Sources:
#   https://doc.rust-lang.org/rustc/platform-support/riscv32-unknown-none-elf.html
#   https://doc.rust-lang.org/reference/names/preludes.html#the-no_std-attribute
#   https://doc.rust-lang.org/cargo/reference/features.html
#   https://rust-lang.github.io/rustup/cross-compilation.html
#   docs/ARCHITECTURE.md (goal 1, principle 9)
# `mise-tasks/check/nostd` is Ljós's own: Qt has nothing to compare it with.
# Nothing is compiled here: "bin/cargo" stands in for cargo and "bin/rustup"
# for rustup (first on the PATH the author's commands see), and "bin/rustc"
# answers with the Rust the checkout's mise.toml pins. The stand-in cargo
# notes in "built.log" what it was asked to build, and fails as rustc does
# on a crate that asks for std when the file "std" exists; the stand-in
# rustup lists the targets "installed" names. The real build is the task
# itself, which tasks:smoke runs.

@ljos-only @headless
Feature: The IR, the reactive graph, the runtime, localisation, the engine, the renderer and baked glyphs build with no standard library
  A device with no operating system (a microcontroller) runs the same
  code a desktop does, not a build of its own: the compiled form of a
  file (ljos_ir), the reactive graph under every binding (ljos_reactive),
  the runtime core that schedules frames, timers, lanes and supervised
  children (ljos_runtime), the catalogues, plural rules, numbers and
  dates of localisation (ljos_i18n), the engine that holds the scene,
  its bindings, compiled handlers, timers and input (ljos_engine, without
  QuickJS), the render tree with the painter that draws it into 16-bit
  tiles (ljos_render, without its GPU and reference backends), the
  glyphs baked at build time with the layout of plain text over them
  (ljos_glyphs) and the host that sleeps until a device's interrupts
  wake it and flushes its frames in bands (ljos_bare), with the items it
  lays out and draws there (ljos_bare_ui), need an allocator and nothing
  else.
  `mise run check:nostd` builds them, without their default `std` feature,
  for a bare-metal target, which has `core` and `alloc` and no `std`, and
  lints them there. Anything that asks for the standard library again, in
  them or in what they depend on, fails the task. It then lints, for
  this machine, the program `ljos bundle --tier panel` builds from the
  same parts, which no build of everything at once has. That program is
  one for Linux: elsewhere there is only the line that says so to lint.

  Background:
    Given the file "bin/cargo":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      # A linked worktree's task hands cargo its main checkout's settings
      # first, before even --version.
      while [ "$1" = --config ]; do shift 2; done
      [ "$1" = --version ] && { echo "cargo (stand-in)"; exit 0; }
      echo "cargo $*" >> "$root/built.log"
      if [ -f "$root/std" ]; then
        echo "error[E0463]: can't find crate for \`std\`" >&2
        exit 101
      fi
      """
    And the file "bin/rustup":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      cat "$root/installed"
      """
    And the file "bin/rustc":
      """sh
      #!/bin/sh
      # The task asks from its checkout, whose mise.toml pins the Rust.
      [ "$*" = --version ] || { echo "rustc (stand-in) answers only --version, not: $*" >&2; exit 1; }
      pin=$(sed -n 's/^rust *= *{.*version *= *"\([^"]*\)".*/\1/p' mise.toml 2>/dev/null)
      # On stdout, so the task's "not mise.toml's" names the cause.
      [ -n "$pin" ] || { echo "rustc (stand-in) found no Rust pin in $(pwd)/mise.toml"; exit 1; }
      echo "rustc $pin (stand-in)"
      """
    And the file "installed":
      """
      x86_64-unknown-linux-gnu
      riscv32imac-unknown-none-elf
      """
    And the author's environment has "PATH" set to "{project}/bin:{PATH}"
    # A target of the scenario's own: one that checkouts share is swept of
    # old builds first, and the sweep asks this cargo where they are.
    And the author's environment has "CARGO_TARGET_DIR" set to "{project}/target"
    # A linked worktree's task adds the checkout's name to what clippy is given,
    # unless this is set already.
    And the author's environment has "RUSTC_WORKSPACE_WRAPPER" set to ""

  Scenario: The IR, the reactive graph, the runtime, localisation, the engine, the renderer and baked glyphs are built and linted without std for a bare-metal target
    When the author runs "mise-tasks/check/nostd"
    Then the command exits with status 0
    And the file "built.log" is:
      """
      cargo build -p ljos_ir -p ljos_reactive -p ljos_runtime -p ljos_i18n -p ljos_engine -p ljos_render -p ljos_glyphs -p ljos_bare -p ljos_bare_ui --no-default-features --target riscv32imac-unknown-none-elf
      cargo clippy -p ljos_ir -p ljos_reactive -p ljos_runtime -p ljos_i18n -p ljos_engine -p ljos_render -p ljos_glyphs -p ljos_bare -p ljos_bare_ui --no-default-features --target riscv32imac-unknown-none-elf -- -D warnings
      cargo clippy -p ljos_example_packed_panel --features in-place -- -D warnings
      """

  Scenario: Anything that asks for the standard library again fails the task
    Given the file "std":
      """
      serde's default features
      """
    When the author runs "mise-tasks/check/nostd"
    Then the command exits with status 101
    And the command's output mentions "error[E0463]"
    And the file "built.log" mentions "cargo build -p ljos_ir -p ljos_reactive -p ljos_runtime -p ljos_i18n -p ljos_engine -p ljos_render -p ljos_glyphs -p ljos_bare -p ljos_bare_ui --no-default-features"

  Scenario: A Rust without the bare-metal target says how to add it
    Given the file "installed":
      """
      x86_64-unknown-linux-gnu
      """
    When the author runs "mise-tasks/check/nostd"
    Then the command exits with status 1
    And the command's output mentions "rustup target add riscv32imac-unknown-none-elf"
    And the project has no "built.log"
