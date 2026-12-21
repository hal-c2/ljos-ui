# Sources:
#   https://github.com/esp-rs/espup
#   https://sourceware.org/binutils/docs/binutils/size.html (size -A)
#   https://www.espressif.com/sites/default/files/documentation/esp32-s3_technical_reference_manual_en.pdf
#     (System and Memory: where flash and internal SRAM are mapped)
#   https://doc.rust-lang.org/cargo/commands/cargo-test.html
#   docs/research/16-small-devices.md
# `mise-tasks/check/esp32` is Ljós's own: Qt has nothing to compare it with.
# Nothing is compiled: "bin/cargo" stands in for the esp toolchain's cargo
# and "bin/xtensa-esp32s3-elf-size" for its binutils' size, first on the
# PATH the author's commands see, so CI needs neither. The stand-in cargo
# notes in "built.log" what it was asked, where (an example's folder or the
# checkout) and on which toolchain; it answers no --version when the file
# "no-toolchain" exists, and fails the build of the example the file
# "failing" names. The stand-in size lists the same sections for any
# image, laid out as esp-hal's linker script lays it out: 200000 bytes of
# code and 40256 of constants in flash, 12024 of code and 2000 of data
# copied to internal SRAM, 30000 zeroed there, the 150000 left to the
# stack, the `*_dummy` sections that reserve address space and hold no
# bytes, and debug information that is not in the image. HOME is the
# project's own, so a developer's espup install (~/export-esp.sh, which the
# task sources) cannot put the real toolchain ahead of the stand-ins. The
# real run is the task itself, on a machine with espup's toolchain.

@ljos-only @headless
Feature: The ESP32-S3 firmware builds, and says what it takes of flash and RAM
  Ljós's core runs on an ESP32-S3 with no operating system, and two
  programs show it: examples/esp32s3-qemu, which Espressif's QEMU boots,
  and examples/esp32s3-board, the adapter for a real board (the Elecrow
  2.1" rotary display: its panel, touch, knob and timers behind
  `ljos_bare`'s seams). Neither is in the workspace, since they build on
  the esp toolchain for the Xtensa target, so `mise run check:esp32` is
  what keeps them building. It runs the board adapter's host tests (the
  touch controller's report, the expander's port, the alarm's legs), builds
  both images, and prints what each takes: flash for code and constants,
  RAM for code, data and zeroed data, and what is left for the stack. The
  images are built where `mise run esp32:qemu` builds the bands, so it
  boots this build rather than building its own again. A missing
  toolchain is named in one line before anything is built, and a
  build that fails fails the task.

  Background:
    Given the file "bin/cargo":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      # A linked worktree's task hands cargo its main checkout's settings.
      while [ "$1" = --config ]; do shift 2; done
      if [ "$1" = --version ]; then
        [ -f "$root/no-toolchain" ] && { echo "error: toolchain 'esp' is not installed" >&2; exit 1; }
        echo "cargo (stand-in)"
        exit 0
      fi
      case "$(pwd)" in
        */examples/*) where=$(basename "$(pwd)") ;;
        *) where="the checkout" ;;
      esac
      echo "cargo $* in $where on the toolchain $RUSTUP_TOOLCHAIN" >> "$root/built.log"
      if [ -f "$root/failing" ] && [ "$(cat "$root/failing")" = "$where" ]; then
        echo "error[E0425]: cannot find value \`FRAME\` in this scope" >&2
        exit 101
      fi
      """
    And the file "bin/xtensa-esp32s3-elf-size":
      """sh
      #!/bin/sh
      for elf; do :; done
      echo "$(basename "$elf")  :"
      echo "section              size         addr"
      echo ".rodata_desc          256   1006632992"
      echo ".rodata             40000   1006633248"
      echo ".rotext_dummy       65536   1107296288"
      echo ".text              200000   1107362848"
      echo ".vectors             1024   1077379072"
      echo ".rwtext             11000   1077380096"
      echo ".rwdata_dummy       12024   1070104576"
      echo ".data                2000   1070116600"
      echo ".bss                30000   1070118600"
      echo ".stack             150000   1070148600"
      echo ".debug_info        999999            0"
      echo "Total             1511839"
      """
    And the author's environment has "PATH" set to "{project}/bin:{PATH}"
    And the author's environment has "CARGO_TARGET_DIR" set to "{project}/target"
    And the author's environment has no "LJOS_ESP_HOME"
    And the author's environment has no "LJOS_ESP_SIZE"
    And the author's environment has no "MISE_ORIGINAL_CWD"
    And the author's environment has "HOME" set to "{project}/home"

  Scenario: The board's host tests run, both images build on the esp toolchain, and their sizes are printed
    When the author runs "mise-tasks/check/esp32"
    Then the command exits with status 0
    And the command's output mentions "esp32s3-qemu: flash 254280 B (.text 200000, .rodata 40256, 14024 copied to RAM), RAM 44024 B (code 12024, .data 2000, .bss 30000), stack 150000 B"
    And the command's output mentions "esp32s3-board: flash 254280 B"
    And the command's output mentions "both examples built on the esp toolchain, and the board's host tests passed"
    # esp32:qemu boots the bands from the same target, so it reuses this build.
    And the command's output mentions "esp32-qemu/target-bands/xtensa-esp32s3-none-elf/release; mise run esp32:qemu --no-build boots esp32s3-qemu's"
    And the file "built.log" is:
      """
      cargo test --manifest-path examples/esp32s3-board/Cargo.toml --lib --no-default-features in the checkout on the toolchain esp
      cargo build --release in esp32s3-qemu on the toolchain esp
      cargo build --release in esp32s3-board on the toolchain esp
      """

  Scenario: A build that fails fails the task, and no size is printed for it
    Given the file "failing":
      """
      esp32s3-board
      """
    When the author runs "mise-tasks/check/esp32"
    Then the command exits with status 101
    And the command's output mentions "cannot find value `FRAME` in this scope"
    And the command's output does not mention "esp32s3-board: flash"

  Scenario: No esp toolchain is named in one line before anything is built
    Given the file "no-toolchain":
      """
      espup was never run here
      """
    When the author runs "mise-tasks/check/esp32"
    Then the command exits with status 1
    And the command's output mentions "no esp toolchain answered cargo --version: install it with espup"
    And the project has no "built.log"

  Scenario: A size tool that is not there is named before anything is built
    Given the author's environment has "LJOS_ESP_SIZE" set to "{project}/no-such-size"
    When the author runs "mise-tasks/check/esp32"
    Then the command exits with status 1
    And the command's output mentions "is not a program; it names the esp toolchain's xtensa-esp32s3-elf-size"
    And the project has no "built.log"
