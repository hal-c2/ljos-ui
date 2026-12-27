# Sources:
#   https://doc.rust-lang.org/rustc/platform-support/apple-ios.html
#   https://doc.rust-lang.org/cargo/commands/cargo-check.html
#   https://docs.rs/cc/latest/cc/#external-configuration-via-environment-variables (CC_<target>)
#   https://rust-lang.github.io/rustup/cross-compilation.html
#   docs/ARCHITECTURE.md (targets: desktop, Android, iOS, the web)
#   https://github.com/hal-c2/ljos-ui/issues/971
# `mise-tasks/check/ios` is Ljós's own: Qt has nothing to compare it with.
# Nothing is compiled: "bin/cargo" stands in for cargo and "bin/rustup" for
# rustup (first on the PATH the author's commands see), and "bin/uname" says
# the machine is Linux, so the scenarios describe a machine that is not a
# Mac whichever runs them, a Mac too. "bin/rustc" answers with the Rust the
# checkout's mise.toml pins, which the task asks for before anything is
# checked, so the scenarios do not depend on the machine's own rustc
# (CI's runner has another). The stand-in cargo
# notes in "built.log" what it was asked to check, which C compiler the
# target was given, whether SDKROOT names a folder and what rustc runs
# through, and fails for the target "failing" names; the stand-in rustup lists the targets "installed"
# names.

@ljos-only @headless
Feature: Checking that Ljós still builds for iOS, from any machine
  `mise run check:ios` runs `cargo check` for the iPhone and for the iPhone
  simulator on an Apple chip, the shell and the styles by default. No
  machine but a Mac has Apple's C compiler or its SDK, and `cargo check`
  links nothing, so off a Mac the C the toolkit carries (QuickJS) is handed
  to a compiler that makes nothing, with an empty folder for the SDK: what
  is checked is the Rust, every line of it that only iOS compiles. A target that fails does not stop the other
  from being checked, and the task fails naming each one that failed.

  Background:
    Given the file "bin/cargo":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      # A linked worktree's task hands cargo its main checkout's settings
      # first, before even --version.
      while [ "$1" = --config ]; do shift 2; done
      [ "$1" = --version ] && { echo "cargo (stand-in)"; exit 0; }
      target=$(printf '%s\n' "$*" | sed -n 's/.*--target \([^ ]*\).*/\1/p')
      eval "cc=\${CC_$(printf '%s' "$target" | tr - _):-}"
      echo "cargo $*" >> "$root/built.log"
      echo "  C compiled by: ${cc:+$(basename "$cc")}" >> "$root/built.log"
      sdk=""
      if [ -n "${SDKROOT:-}" ] && [ "$SDKROOT" != / ] && [ -d "$SDKROOT" ]; then
        sdk="a folder"
      fi
      echo "  SDK: $sdk" >> "$root/built.log"
      echo "  rustc through: ${RUSTC_WRAPPER:-nothing}" >> "$root/built.log"
      if [ -f "$root/failing" ] && [ "$(cat "$root/failing")" = "$target" ]; then
        echo "error[E0425]: cannot find function in this scope" >&2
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
    And the file "bin/uname":
      """sh
      #!/bin/sh
      case "$*" in
        -s) echo Linux ;;
        *) echo "uname (stand-in) answers only -s, not: $*" >&2; exit 1 ;;
      esac
      """
    And the file "installed":
      """
      x86_64-unknown-linux-gnu
      aarch64-apple-ios
      aarch64-apple-ios-sim
      """
    And the author's environment has "PATH" set to "{project}/bin:{PATH}"
    # A target of the scenario's own: one that checkouts share is swept of
    # old builds first, and the sweep asks this cargo where they are.
    And the author's environment has "CARGO_TARGET_DIR" set to "{project}/target"

  # `true`, a program that makes nothing, is the C compiler off a Mac, and
  # an empty folder its SDK, so nothing asks for Xcode's `xcrun`.
  Scenario: The shell and the styles are checked for the iPhone and its simulator
    When the author runs "mise-tasks/check/ios"
    Then the command exits with status 0
    And the file "built.log" is:
      """
      cargo check --target aarch64-apple-ios -p ljos_shell -p ljos_styles
        C compiled by: true
        SDK: a folder
        rustc through: nothing
      cargo check --target aarch64-apple-ios-sim -p ljos_shell -p ljos_styles
        C compiled by: true
        SDK: a folder
        rustc through: nothing
      """

  Scenario: Other packages are checked when named
    When the author runs "mise-tasks/check/ios -p ljos_js"
    Then the command exits with status 0
    And the file "built.log" is:
      """
      cargo check --target aarch64-apple-ios -p ljos_js
        C compiled by: true
        SDK: a folder
        rustc through: nothing
      cargo check --target aarch64-apple-ios-sim -p ljos_js
        C compiled by: true
        SDK: a folder
        rustc through: nothing
      """

  # sccache, wrapping rustc, is put in front of the C compiler too, and it
  # cannot run one that makes nothing.
  Scenario: A compile cache the author's cargo runs through is left out off a Mac
    Given the author's environment has "RUSTC_WRAPPER" set to "sccache"
    When the author runs "mise-tasks/check/ios --target aarch64-apple-ios"
    Then the command exits with status 0
    And the file "built.log" is:
      """
      cargo check --target aarch64-apple-ios -p ljos_shell -p ljos_styles
        C compiled by: true
        SDK: a folder
        rustc through: nothing
      """

  Scenario: One target is checked when named
    When the author runs "mise-tasks/check/ios --target aarch64-apple-ios-sim"
    Then the command exits with status 0
    And the file "built.log" is:
      """
      cargo check --target aarch64-apple-ios-sim -p ljos_shell -p ljos_styles
        C compiled by: true
        SDK: a folder
        rustc through: nothing
      """

  Scenario: A target that no longer checks fails the task, and the other is still checked
    Given the file "failing":
      """
      aarch64-apple-ios
      """
    When the author runs "mise-tasks/check/ios"
    Then the command exits with status 1
    And the command's output mentions "cannot find function in this scope"
    And the command's output mentions "iOS does not check for aarch64-apple-ios ("
    And the file "built.log" mentions "cargo check --target aarch64-apple-ios-sim"

  Scenario: A Rust without the iOS targets says how to add them
    Given the file "installed":
      """
      x86_64-unknown-linux-gnu
      """
    When the author runs "mise-tasks/check/ios"
    Then the command exits with status 1
    And the command's output mentions "rustup target add aarch64-apple-ios"
    And the project has no "built.log"
