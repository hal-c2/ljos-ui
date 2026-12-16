# Sources:
#   https://docs.espressif.com/projects/esp-idf/en/latest/esp32s3/api-guides/tools/qemu.html
#   https://github.com/espressif/esp-toolchain-docs/tree/main/qemu/esp32s3
#   https://github.com/espressif/qemu (hw/display/esp_rgb.c: the virtual RGB panel)
#   https://github.com/esp-rs/espflash (espflash save-image --merge)
#   https://github.com/esp-rs/espup
#   https://www.qemu.org/docs/master/system/monitor.html (screendump, quit)
#   docs/research/16-small-devices.md
# `mise-tasks/esp32/qemu` is Ljós's own: Qt has nothing to compare it with.
# Nothing is compiled or emulated here: "bin/cargo" stands in for the esp
# toolchain's cargo, "bin/espflash" for espflash and
# "bin/qemu-system-xtensa" for Espressif's QEMU, first on the PATH the
# author's commands see, so CI needs none of them. The stand-in cargo and
# espflash note in "built.log" what they were asked; the stand-in QEMU notes
# its machine there, writes the file "uart" to the UART file it was given,
# and answers the monitor's screendump with a 4 by 4 picture of the four
# bands, or a dark one when the file "dark" exists. The real run is the task
# itself, on a machine with espup's toolchain and Espressif's QEMU.

@ljos-only @headless
Feature: The no_std core boots on an emulated ESP32-S3 and draws on its virtual panel
  The board is not always at hand, and CI has none, so Espressif's QEMU is
  where the core that runs without an operating system is booted. `mise run
  esp32:qemu` builds examples/esp32s3-qemu for the ESP32-S3 on the esp
  toolchain: ljos_reactive and ljos_runtime without their `std` feature, a
  reactive graph changed by a job the runtime's scheduler runs in one frame,
  and a counting allocator around the device's heap. The task turns the
  program into a flash image, boots it in QEMU with no window, and checks
  what it prints over UART: that it booted, what the graph ended with, the
  frame, and the heap's high-water mark, the runtime's and the app's apart.
  The program then fills QEMU's virtual RGB panel with four RGB565 bands;
  the task takes a picture of the panel through QEMU's monitor and reads
  each band back. Anything missing fails the task and names it.

  Background:
    Given the file "bin/cargo":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      # A linked worktree's task hands cargo its main checkout's settings.
      while [ "$1" = --config ]; do shift 2; done
      [ "$1" = --version ] && { echo "cargo (stand-in)"; exit 0; }
      echo "cargo $* in $(basename "$(pwd)") on the toolchain $RUSTUP_TOOLCHAIN" >> "$root/built.log"
      """
    And the file "bin/espflash":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      # The ELF and the image are paths under the build's target.
      echo "espflash $1 $2 $3 $4 $5 $6" >> "$root/built.log"
      for image; do :; done
      echo "a flash image" > "$image"
      """
    And the file "bin/qemu-system-xtensa":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      uart=
      while [ $# -gt 0 ]; do
        case "$1" in
          -machine) echo "qemu -machine $2" >> "$root/built.log"; shift 2 ;;
          -serial) uart=${2#file:}; shift 2 ;;
          *) shift ;;
        esac
      done
      cat "$root/uart" > "$uart"
      # The monitor, on standard input.
      while read -r command file; do
        case "$command" in
          screendump)
            if [ -f "$root/dark" ]; then
              r='\000\000\000'; g=$r; b=$r; w=$r
            else
              r='\377\000\000'; g='\000\377\000'; b='\000\000\377'; w='\377\377\377'
            fi
            { printf 'P6\n4 4\n255\n'; for c in "$r" "$g" "$b" "$w"; do printf "$c$c$c$c"; done; } > "$file"
            ;;
          quit) exit 0 ;;
        esac
      done
      """
    And the file "uart":
      """
      ESP-ROM:esp32s3-20210327
      esp32s3-qemu: boot
      esp32s3-qemu: graph a=4 b=5 sum=9 effect-runs=2 seen=5,9
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B), live 1830 B in 21 allocations; esp-alloc used 2104 B of 65536 B
      esp32s3-qemu: panel 480x480 rgb565, 4 bands
      esp32s3-qemu: idle
      """
    And the author's environment has "PATH" set to "{project}/bin:{PATH}"
    # A failed run is kept for the author to read, here in the project
    # rather than in the checkout's build.
    And the author's environment has "CARGO_TARGET_DIR" set to "{project}/target"
    And the author's environment has no "LJOS_ESP_HOME"
    And the author's environment has no "LJOS_ESP_QEMU"
    And the author's environment has no "MISE_ORIGINAL_CWD"

  Scenario: The example is built on the esp toolchain, booted in QEMU, and checked over UART and on the panel
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 0
    And the command's output mentions "esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B)"
    And the command's output mentions "booted in QEMU, printed every line, and the panel shows its 4 bands"
    And the file "built.log" is:
      """
      cargo build --release in esp32s3-qemu on the toolchain esp
      espflash save-image --chip esp32s3 --merge --flash-size 4mb
      qemu -machine esp32s3
      """

  Scenario: The picture of the panel is kept where the author asks
    When the author runs "mise-tasks/esp32/qemu --screenshot shots/panel.ppm"
    Then the command exits with status 0
    And the command's output mentions "the panel's picture is in"
    And the command's output mentions "shots/panel.ppm"
    And the file "shots/panel.ppm" mentions "P6"

  Scenario: A line the program did not print fails the run and is named
    Given the file "uart":
      """
      esp32s3-qemu: boot
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B), live 1830 B in 21 allocations; esp-alloc used 2104 B of 65536 B
      esp32s3-qemu: panel 480x480 rgb565, 4 bands
      esp32s3-qemu: idle
      """
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "the program did not print:"
    And the command's output mentions "esp32s3-qemu: graph a=4 b=5 sum=9 effect-runs=2 seen=5,9"

  Scenario: A panel that shows nothing fails the run
    Given the file "dark":
      """
      the frame never reached the panel
      """
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "the panel's band 1 at 2,0 is 0 0 0, not red"

  Scenario: A panic fails the run even when every line was printed before it
    Given the file "uart":
      """
      esp32s3-qemu: boot
      esp32s3-qemu: graph a=4 b=5 sum=9 effect-runs=2 seen=5,9
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B), live 1830 B in 21 allocations; esp-alloc used 2104 B of 65536 B
      esp32s3-qemu: panel 480x480 rgb565, 4 bands
      esp32s3-qemu: idle
      ====================== PANIC ======================
      """
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "the program panicked"

  Scenario: A panic before the last line ends the run at once, not at the timeout
    # Ten minutes to wait: only a run that stops at the panic is done in time.
    Given the author's environment has "LJOS_ESP_QEMU_TIMEOUT" set to "600"
    And the file "uart":
      """
      esp32s3-qemu: boot
      ====================== PANIC ======================
      panicked at alloc: memory allocation of 188416 bytes failed
      """
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "the program panicked"
    And the command's output mentions "memory allocation of 188416 bytes failed"

  Scenario: An emulator that is not there is named before anything is built
    Given the author's environment has "LJOS_ESP_QEMU" set to "{project}/no-such-qemu"
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "is not a program; it names Espressif's qemu-system-xtensa"
    And the project has no "built.log"
