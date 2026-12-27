# Sources:
#   https://doc.rust-lang.org/std/alloc/trait.GlobalAlloc.html
#   https://doc.rust-lang.org/cargo/reference/manifest.html#the-workspace-section
#   docs/ARCHITECTURE.md (goal 1, rule 6)
#   docs/research/16-small-devices.md (E8)
# `mise-tasks/check/memory` is Ljós's own: Qt has nothing to compare it with.
# Nothing is compiled here: "bin/cargo" stands in for cargo and "bin/rustc"
# answers with the Rust the checkout's mise.toml pins. The stand-in cargo
# notes in "built.log" what it was asked to run and answers as the gate
# does, with the runtime high-water mark the file "high-water" names. The
# gate itself, built without std and run for real, is what tasks:smoke runs,
# and CI's clippy job for a pull request that changes what it is built from;
# its counting is tested in crates/ljos_bare (tests/host.rs) and by the
# gate's own pin, which these scenarios cannot observe.

@ljos-only @headless
Feature: A program with no JS engine runs on the bare-metal host within the runtime's memory budget
  A watch-sized device gives the runtime a fixed share of its memory.
  `mise run check:memory` runs a typed program with no JS engine on the
  bare-metal host (ljos_bare), built without std as a device builds it,
  through its startup, its frames, each second of the smartwatch's clock,
  a touch and a button press, and counts what the runtime holds on the heap at its
  highest. Over the budget, or moved off the number the gate pins, the
  task fails, so a regression is seen the day it lands.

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
      high=$(cat "$root/high-water")
      for budget; do :; done
      echo "ljos_bare gate: runtime high-water $high B (budget $budget B)"
      # The mark must stay under the budget: reaching it fails.
      if [ "$high" -ge "$budget" ]; then
        echo "ljos_bare gate: $high B is not under the runtime's budget of $budget bytes" >&2
        exit 1
      fi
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
    And the file "high-water":
      """
      90000
      """
    And the author's environment has "PATH" set to "{project}/bin:{PATH}"
    # A target of the scenario's own: one that checkouts share is swept of
    # old builds first, and the sweep asks this cargo where they are.
    And the author's environment has "CARGO_TARGET_DIR" set to "{project}/target"

  Scenario: The gate runs on its own workspace with a device's budget for the runtime
    When the author runs "mise-tasks/check/memory"
    Then the command exits with status 0
    And the command's output mentions "runtime high-water 90000 B (budget 262144 B)"
    And the file "built.log" is:
      """
      cargo run --manifest-path crates/ljos_bare/gate/Cargo.toml -- --budget 262144
      """

  Scenario: A runtime over the budget fails the task and names the mark and the budget
    When the author runs "mise-tasks/check/memory --budget 1024"
    Then the command exits with status 1
    And the command's output mentions "90000 B is not under the runtime's budget of 1024 bytes"

  Scenario: A runtime that reaches its budget exactly fails the task, as one over it does
    When the author runs "mise-tasks/check/memory --budget 90000"
    Then the command exits with status 1
    And the command's output mentions "90000 B is not under the runtime's budget of 90000 bytes"

  Scenario: A budget that is not a number of bytes is refused before anything is built
    When the author runs "mise-tasks/check/memory --budget 256k"
    Then the command exits with status 1
    And the command's output mentions "--budget takes a number of bytes"
    And the project has no "built.log"
