# Sources:
#   https://doc.rust-lang.org/cargo/commands/cargo-fmt.html (--all is the workspace's members)
#   https://github.com/rust-lang/rustfmt (rustfmt --edition, --check)
#   https://doc.rust-lang.org/cargo/reference/workspaces.html (exclude, a nested [workspace])
# `mise-tasks/fmt` is Ljós's own: Qt has nothing to compare it with.
# Nothing is formatted here: "bin/cargo" stands in for cargo and
# "bin/rustfmt" for rustfmt, first on the PATH the author's commands see.
# Both note in "built.log" what they were asked, cargo up to "(the end)"
# and rustfmt with the
# directory of the first file it was handed; rustfmt says a file would
# change, and fails, when the file "unformatted" names that directory.

@ljos-only @headless
Feature: mise run fmt formats all the Rust of the repository
  `cargo fmt --all` formats the workspace's members. Some programs are
  in a workspace of their own: the ESP32 firmware, which builds on another
  toolchain, the smartwatch's device build and the memory gate, which
  must build without `std`, and the programs of a few gates and
  fixtures, and a package the workspace's `exclude` names, whose manifest
  need not say it is a workspace. `mise run fmt` formats those too, each file with its own
  workspace's edition, and `mise run fmt --check`, which `mise run check`
  runs, fails when one of them would change, so CI keeps them formatted
  as it keeps the workspace.

  Background:
    Given the file "bin/cargo":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      while [ "$1" = --config ]; do shift 2; done
      echo "cargo $* (the end)" >> "$root/built.log"
      """
    And the file "bin/rustfmt":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      asked="$1 $2"; shift 2
      [ "$1" = --check ] && { asked="$asked $1"; shift; }
      echo "rustfmt $asked in $(dirname "$1")" >> "$root/built.log"
      if [ -f "$root/unformatted" ] && [ "$(cat "$root/unformatted")" = "$(dirname "$1")" ]; then
        echo "Diff in $1:1:"
        exit 1
      fi
      """
    And the author's environment has "PATH" set to "{project}/bin:{PATH}"
    And the author's environment has no "MISE_ORIGINAL_CWD"

  Scenario: The check covers the workspace and every workspace of its own
    When the author runs "mise-tasks/fmt --check"
    Then the command exits with status 0
    And the file "built.log" mentions "cargo fmt --all --check (the end)"
    And the file "built.log" mentions "rustfmt --edition 2024 --check in examples/esp32s3-board/src"
    And the file "built.log" mentions "rustfmt --edition 2024 --check in examples/esp32s3-qemu/src"
    And the file "built.log" mentions "rustfmt --edition 2024 --check in examples/smartwatch/device"
    And the file "built.log" mentions "ljos_bare/gate"
    And the file "built.log" mentions "ljos_lottie_conformance/oracle/src"

  Scenario: A workspace of its own whose files would change fails the check and is named
    Given the file "unformatted":
      """
      examples/esp32s3-board/src
      """
    When the author runs "mise-tasks/fmt --check"
    Then the command exits with status 1
    And the command's output mentions "Diff in examples/esp32s3-board/src/"
    And the command's output mentions "rustfmt would change the files above, in a workspace of its own (mise run fmt formats them)"

  Scenario: Formatting writes, and checks nothing
    When the author runs "mise-tasks/fmt"
    Then the command exits with status 0
    And the file "built.log" mentions "cargo fmt --all (the end)"
    And the file "built.log" mentions "rustfmt --edition 2024 in examples/esp32s3-board/src"
