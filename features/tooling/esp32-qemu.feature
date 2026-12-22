# Sources:
#   https://docs.espressif.com/projects/esp-idf/en/latest/esp32s3/api-guides/tools/qemu.html
#   https://github.com/espressif/esp-toolchain-docs/tree/main/qemu/esp32s3
#   https://github.com/espressif/qemu (hw/display/esp_rgb.c: the virtual RGB panel)
#   https://github.com/esp-rs/espflash (espflash save-image --merge)
#   https://github.com/esp-rs/espup
#   https://www.qemu.org/docs/master/system/monitor.html (screendump, quit)
#   https://docs.espressif.com/projects/esp-idf/en/latest/esp32s3/api-guides/tools/qemu.html#psram (-m, ssi_psram is_octal)
#   https://docs.esp-rs.org/esp-hal/ (esp_hal::psram, esp_hal::timer::systimer, OneShotTimer)
#   https://docs.rs/esp-alloc (HeapRegion, MemoryCapability::External)
#   https://www.espressif.com/sites/default/files/documentation/esp32-s3_technical_reference_manual_en.pdf (SYSTIMER alarms; WAITI)
#   docs/research/16-small-devices.md
# `mise-tasks/esp32/qemu` is Ljós's own: Qt has nothing to compare it with.
# Nothing is compiled or emulated here: "bin/cargo" stands in for the esp
# toolchain's cargo, and leaves a stand-in ELF where the build's would
# be, "bin/espflash" for espflash and
# "bin/qemu-system-xtensa" for Espressif's QEMU, first on the PATH the
# author's commands see, so CI needs none of them. The stand-in cargo and
# espflash note in "built.log" what they were asked, espflash with the
# target its ELF came from; the stand-in QEMU notes
# its machine and PSRAM there, writes the file "uart" to the UART file it
# was given, and answers the monitor's screendump with a 4 by 4 picture of
# the four bands, or a dark one when the file "dark" exists, or one 5 wide
# with each line padded to 16 bytes, as QEMU pads them, when the file
# "padded" exists, or one whose size line gives a single number when the
# file "one-sided" exists, or one cut short after two lines when the file
# "short" exists; with "padded" and the file "torn", the second picture's
# last line has no padding; with the file "once" it answers only the first
# screendump. Each picture has a black mark in its left column, a
# row lower each time, as the example's mark moves down a step a second;
# with the file "still" it stays put. The real run is the task itself, on
# a machine with espup's toolchain and Espressif's QEMU.

@ljos-only @headless
Feature: The no_std core boots on an emulated ESP32-S3 and draws on its virtual panel
  The board is not always at hand, and CI has none, so Espressif's QEMU is
  where the core that runs without an operating system is booted. `mise run
  esp32:qemu` builds examples/esp32s3-qemu for the ESP32-S3 on the esp
  toolchain: ljos_reactive and ljos_runtime without their `std` feature, a
  reactive graph changed by a job the runtime's scheduler runs in one frame,
  and a counting allocator around the device's heap: internal SRAM, and
  the board's 8 MB of octal PSRAM, which QEMU is given too. The task turns
  the program into a flash image (`--build-only` stops there and boots
  nothing, and `--no-build` boots the program built before and builds
  nothing, so a build can take a build slot of its own and a boot, which
  only waits on the emulator, need not), boots it in QEMU with no window, and
  checks what it prints over UART: that it booted, both heaps' sizes, what
  the graph ended with, the frame, and the heap's high-water mark, the
  runtime's and the app's apart. The program then fills QEMU's virtual RGB
  panel with four RGB565 bands and a black mark that moves down a step
  each second, on a SYSTIMER alarm that wakes the core from `waiti`; after
  each frame it sends, it says `shown <n> at <ms>` and how often the core
  woke since the frame before. The task takes a picture of the panel
  through QEMU's monitor and reads each band back. With `--shots` it keeps
  the program running and takes a picture at each of the first frames, so
  what the program does over time can be seen, and fails when the pictures
  do not change or the core woke more than the alarm asked between them;
  the pictures that passed are handed over together in a directory of the
  run's own, which it names, so no later run replaces them.
  With `--program smartwatch` the example runs examples/smartwatch
  instead, compiled ahead of time with no JavaScript engine, on a panel
  of the watch's own 454 by 454, and the task compares the panel with the
  desktop's picture of the same watch in CIELAB: at most 3 % of its
  pixels may differ by more than ΔE 10. A program the heap budget
  (bench/baseline/esp32-heap.json) names is held to it: the heap's
  high-water and the allocations live once it is loaded may each grow 2 %
  past what the budget says, as `bench:size` holds the minimal app's size.
  Anything missing fails the task and names it.

  Background:
    Given the file "bin/cargo":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      # A linked worktree's task hands cargo its main checkout's settings.
      while [ "$1" = --config ]; do shift 2; done
      [ "$1" = --version ] && { echo "cargo (stand-in)"; exit 0; }
      echo "cargo $* in $(basename "$(pwd)") on the toolchain $RUSTUP_TOOLCHAIN" >> "$root/built.log"
      mkdir -p "$CARGO_TARGET_DIR/xtensa-esp32s3-none-elf/release"
      echo "an ELF" > "$CARGO_TARGET_DIR/xtensa-esp32s3-none-elf/release/$(basename "$(pwd)")"
      """
    And the file "bin/espflash":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      # The ELF and the image are paths under the build's target.
      echo "espflash $1 $2 $3 $4 $5 $6 from $(basename "$(dirname "$(dirname "$(dirname "$7")")")")" >> "$root/built.log"
      for image; do :; done
      echo "a flash image" > "$image"
      """
    And the file "bin/qemu-system-xtensa":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")/.." && pwd -P)
      asked=qemu
      while [ $# -gt 0 ]; do case "$1" in
          -machine | -m | -global) asked="$asked $1 $2"; shift 2 ;;
          -serial) uart=${2#file:}; shift 2 ;; *) shift ;;
        esac; done
      echo "$asked" >> "$root/built.log"; cat "$root/uart" > "$uart"
      dumps=0 answered=0
      while read -r command file; do
        case "$command" in quit) exit 0 ;; screendump) ;; *) continue ;; esac
        [ -f "$root/once" ] && [ "$answered" = 1 ] && continue; answered=1
        [ -f "$root/still" ] || dumps=$((dumps + 1))
        set -- '\377\000\000' '\000\377\000' '\000\000\377' '\377\377\377'
        [ -f "$root/dark" ] && set -- '\000\000\000' '\000\000\000' '\000\000\000' '\000\000\000'
        width=4; pad=; [ -f "$root/padded" ] && { width=5; pad='\000'; }
        size="$width 4"; [ -f "$root/one-sided" ] && size=4
        { printf 'P6\n%s\n255\n' "$size"; row=0
          for c; do
            if [ "$row" -eq $((dumps % 4)) ]; then printf '\000\000\000'; else printf "$c"; fi
            printf "$c$c$c"; [ -z "$pad" ] || printf "$c"
            [ -z "$pad" ] || { [ -f "$root/torn" ] && [ "$row$dumps" = 32 ]; } || printf "$pad"
            row=$((row + 1)); [ -f "$root/short" ] && [ "$row" -ge 2 ] && break
          done; } > "$file"
      done
      """
    And the file "uart":
      """
      ESP-ROM:esp32s3-20210327
      esp32s3-qemu: boot
      esp32s3-qemu: heap internal 160 KiB, psram 8192 KiB
      esp32s3-qemu: graph a=4 b=5 sum=9 effect-runs=2 seen=5,9
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B), live 1830 B in 21 allocations (34 made); esp-alloc used 2104 B of 65536 B
      esp32s3-qemu: shown 1 at 412, wakes 0
      esp32s3-qemu: panel 480x480 rgb565, 4 bands
      esp32s3-qemu: idle
      esp32s3-qemu: shown 2 at 1413, wakes 1
      esp32s3-qemu: shown 3 at 2412, wakes 1
      esp32s3-qemu: shown 4 at 3412, wakes 1
      """
    And the author's environment has "PATH" set to "{project}/bin:{PATH}"
    # A failed run is kept for the author to read, here in the project
    # rather than in the checkout's build.
    And the author's environment has "CARGO_TARGET_DIR" set to "{project}/target"
    And the author's environment has no "LJOS_ESP_HOME"
    And the author's environment has no "LJOS_ESP_QEMU"
    And the author's environment has no "LJOS_ESP_HEAP_BUDGET"

  Scenario: The example is built on the esp toolchain, booted in QEMU, and checked over UART and on the panel
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 0
    And the command's output mentions "esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B)"
    And the command's output mentions "booted in QEMU, printed every line, and the panel shows its 4 bands"
    And the file "built.log" is:
      """
      cargo build --release in esp32s3-qemu on the toolchain esp
      espflash save-image --chip esp32s3 --merge --flash-size 8mb from target-bands
      qemu -machine esp32s3 -m 8M -global driver=ssi_psram,property=is_octal,value=true
      """

  Scenario: The picture of the panel is kept where the author asks
    When the author runs "mise-tasks/esp32/qemu --screenshot shots/panel.ppm"
    Then the command exits with status 0
    And the command's output mentions "the panel's picture is in"
    And the command's output mentions "shots/panel.ppm"
    And the file "shots/panel.ppm" mentions "P6"

  # QEMU's picture does not say its lines are padded: a line read where the
  # header puts it starts a byte or two early each line down, and its
  # colours turn with it.
  Scenario: A picture whose lines QEMU padded is read line by line, and kept without the padding
    Given the file "padded":
      """
      the panel's lines are not a multiple of four bytes
      """
    When the author runs "mise-tasks/esp32/qemu --screenshot shots/panel.ppm"
    Then the command exits with status 0
    And the command's output mentions "the panel shows its 4 bands"
    And the file "shots/panel.ppm" mentions "P6"

  # A size line of one number would be read as both sides, and the
  # picture compared at a size it does not have.
  Scenario: A picture whose size line is not a width and a height fails the run and says so
    Given the file "one-sided":
      """
      the panel's picture says only 4
      """
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "size line is \"4\", not a width and a height"

  Scenario: Pictures are taken as the program's frames are shown, and they change over time
    When the author runs "mise-tasks/esp32/qemu --shots shots --count 3"
    Then the command exits with status 0
    And the command's output mentions "3 pictures in"
    And the command's output mentions "/shots/run-"
    And the command's output mentions "shown at 412, 1413, 2412 ms"
    And the command's output mentions "each differs from the one before"
    And the command's output mentions "the core woke 2 times for 2 frames"
    And the project's files under "shots" ending in ".ppm" are:
      """
      run-*/shown-1.ppm
      run-*/shown-2.ppm
      run-*/shown-3.ppm
      """

  # A set handed over under a name a later run, or one running beside it,
  # writes too is not the set that was checked once that run is done.
  Scenario: Each run keeps the pictures it checked in a directory of its own, and a later run leaves them be
    When the author runs "mise-tasks/esp32/qemu --shots shots --count 3"
    And the author runs "mise-tasks/esp32/qemu --shots shots --count 2"
    Then the command exits with status 0
    And the project's files under "shots" ending in ".ppm" are:
      """
      run-*/shown-1.ppm
      run-*/shown-1.ppm
      run-*/shown-2.ppm
      run-*/shown-2.ppm
      run-*/shown-3.ppm
      """

  Scenario: The panel's picture kept where the author asks does not replace a picture the run checked
    When the author runs "mise-tasks/esp32/qemu --shots shots --count 2 --screenshot shots/shown-2.ppm"
    Then the command exits with status 0
    And the command's output mentions "the panel's picture is in"
    And the project's files under "shots" ending in ".ppm" are:
      """
      run-*/shown-1.ppm
      run-*/shown-2.ppm
      shown-2.ppm
      """

  Scenario: Four pictures are taken when the author names no count
    When the author runs "mise-tasks/esp32/qemu --shots shots"
    Then the command exits with status 0
    And the command's output mentions "4 pictures in"
    And the project's files under "shots" ending in ".ppm" are:
      """
      run-*/shown-1.ppm
      run-*/shown-2.ppm
      run-*/shown-3.ppm
      run-*/shown-4.ppm
      """

  Scenario: Pictures that do not change fail the run
    Given the file "still":
      """
      the timer never woke the program
      """
    When the author runs "mise-tasks/esp32/qemu --shots shots --count 2"
    Then the command exits with status 1
    And the command's output mentions "shown-2.ppm is the same picture as shown-1.ppm"

  Scenario: A program that wakes more than its timer asks fails the run
    Given the file "uart":
      """
      esp32s3-qemu: boot
      esp32s3-qemu: heap internal 160 KiB, psram 8192 KiB
      esp32s3-qemu: graph a=4 b=5 sum=9 effect-runs=2 seen=5,9
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B), live 1830 B in 21 allocations (34 made); esp-alloc used 2104 B of 65536 B
      esp32s3-qemu: shown 1 at 412, wakes 0
      esp32s3-qemu: panel 480x480 rgb565, 4 bands
      esp32s3-qemu: idle
      esp32s3-qemu: shown 2 at 1412, wakes 1000
      """
    When the author runs "mise-tasks/esp32/qemu --shots shots --count 2"
    Then the command exits with status 1
    And the command's output mentions "the core woke 1000 times between shown 1 and shown 2"

  Scenario: A program that shows fewer frames than asked for fails the run and says how many
    Given the author's environment has "LJOS_ESP_QEMU_TIMEOUT" set to "1"
    When the author runs "mise-tasks/esp32/qemu --shots shots --count 6"
    Then the command exits with status 1
    And the command's output mentions "showed 4 of the 6 frames asked for"

  Scenario: A line the program did not print fails the run and is named
    Given the file "uart":
      """
      esp32s3-qemu: boot
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B), live 1830 B in 21 allocations (34 made); esp-alloc used 2104 B of 65536 B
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

  # The watch is told from the bands by its panel line. The desktop's
  # picture of it is here a 4 by 4 one the stand-in's still panel matches
  # pixel for pixel: the mark at the top left, then the four bands.
  Scenario: The smartwatch is built with its feature, and its panel is the desktop's watch
    Given the file "still":
      """
      the watch's second hand is between ticks
      """
    And the file "uart":
      """
      esp32s3-qemu: boot
      esp32s3-qemu: heap internal 160 KiB, psram 8192 KiB
      esp32s3-qemu: graph a=4 b=5 sum=9 effect-runs=2 seen=5,9
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B), live 1830 B in 21 allocations (34 made); esp-alloc used 2104 B of 65536 B
      esp32s3-qemu: shown 1 at 412, wakes 0
      esp32s3-qemu: panel 454x454 rgb565, smartwatch
      esp32s3-qemu: idle
      """
    And a 4 by 4 image file "face.png" of tiles "#000000, #ff0000, #ff0000, #ff0000 / #00ff00, #00ff00, #00ff00, #00ff00 / #0000ff, #0000ff, #0000ff, #0000ff / #ffffff, #ffffff, #ffffff, #ffffff"
    And the author's environment has "LJOS_ESP_WATCH_PICTURE" set to "{project}/face.png"
    When the author runs "mise-tasks/esp32/qemu --program smartwatch"
    Then the command exits with status 0
    And the command's output mentions "the panel shows the desktop's watch (0.00 % of its pixels differ by more than ΔE 10)"
    # The repository's budget names the watch, so a run of it is always
    # held: the stand-in's heap is far under it.
    And the command's output mentions "under the budget for smartwatch"
    And the file "built.log" mentions "cargo build --release --features smartwatch in esp32s3-qemu on the toolchain esp"
    # Both programs make the same ELF: a build of its own keeps a run of
    # one from flashing the other's.
    And the file "built.log" mentions "espflash save-image --chip esp32s3 --merge --flash-size 8mb from target-smartwatch"

  Scenario: A watch that is not the desktop's fails the run and says how much differs
    Given the file "dark":
      """
      the frame never reached the panel
      """
    And the file "uart":
      """
      esp32s3-qemu: boot
      esp32s3-qemu: heap internal 160 KiB, psram 8192 KiB
      esp32s3-qemu: graph a=4 b=5 sum=9 effect-runs=2 seen=5,9
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B), live 1830 B in 21 allocations (34 made); esp-alloc used 2104 B of 65536 B
      esp32s3-qemu: shown 1 at 412, wakes 0
      esp32s3-qemu: panel 454x454 rgb565, smartwatch
      esp32s3-qemu: idle
      """
    And a 4 by 4 image file "face.png" of tiles "#000000, #ff0000, #ff0000, #ff0000 / #00ff00, #00ff00, #00ff00, #00ff00 / #0000ff, #0000ff, #0000ff, #0000ff / #ffffff, #ffffff, #ffffff, #ffffff"
    And the author's environment has "LJOS_ESP_WATCH_PICTURE" set to "{project}/face.png"
    When the author runs "mise-tasks/esp32/qemu --program smartwatch"
    Then the command exits with status 1
    And the command's output mentions "15 of the panel's pixels (93.75 %) differ by more than ΔE 10 from the desktop's watch; 3 % may"

  # A picture cut short would be compared over the part there is, and a
  # panel QEMU drew a part of pass for the whole.
  Scenario: A watch's picture cut short fails the run and says how much of it there is
    Given the file "short":
      """
      QEMU wrote two of the panel's four lines
      """
    And the file "still":
      """
      the watch's second hand is between ticks
      """
    And the file "uart":
      """
      esp32s3-qemu: boot
      esp32s3-qemu: heap internal 160 KiB, psram 8192 KiB
      esp32s3-qemu: graph a=4 b=5 sum=9 effect-runs=2 seen=5,9
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B), live 1830 B in 21 allocations (34 made); esp-alloc used 2104 B of 65536 B
      esp32s3-qemu: shown 1 at 412, wakes 0
      esp32s3-qemu: panel 454x454 rgb565, smartwatch
      esp32s3-qemu: idle
      """
    And a 4 by 4 image file "face.png" of tiles "#000000, #ff0000, #ff0000, #ff0000 / #00ff00, #00ff00, #00ff00, #00ff00 / #0000ff, #0000ff, #0000ff, #0000ff / #ffffff, #ffffff, #ffffff, #ffffff"
    And the author's environment has "LJOS_ESP_WATCH_PICTURE" set to "{project}/face.png"
    When the author runs "mise-tasks/esp32/qemu --program smartwatch"
    Then the command exits with status 1
    And the command's output mentions "the panel's picture holds 24 bytes after its header, where its 4x4 pixels take 48"

  Scenario: A picture of the bands cut short is not kept as the panel
    Given the file "short":
      """
      QEMU wrote two of the panel's four lines
      """
    When the author runs "mise-tasks/esp32/qemu --screenshot shots/panel.ppm"
    Then the command exits with status 1
    And the command's output mentions "the panel's picture holds 24 bytes after its header, where its 4x4 pixels take 48"
    And the project has no "shots/panel.ppm"

  # Each picture is read by its own header, and its lines are where QEMU
  # puts them or the run fails: a pitch worked out from whatever length
  # there is reads a picture a byte or two short as a whole one, its lines
  # a byte off each line down.
  Scenario: A later picture cut short inside its padding fails the run and says how much of it there is
    Given the file "padded":
      """
      the panel's lines are not a multiple of four bytes
      """
    And the file "torn":
      """
      the second picture's last line lost its padding
      """
    When the author runs "mise-tasks/esp32/qemu --shots shots --count 2"
    Then the command exits with status 1
    And the command's output mentions "shown-2.ppm holds 63 bytes after its header, where its 5x4 pixels take 60, or 64 with each line padded to a multiple of four bytes as QEMU writes them"
    And the project's directory "shots" holds no file

  # The pictures go to the author's directory once they passed: one this
  # run's QEMU did not write is not one an earlier run left there.
  Scenario: A picture an earlier run left is not taken for one this run did not write
    Given the file "once":
      """
      QEMU answers the first screendump only
      """
    And the file "shots/shown-2.ppm":
      """
      P6
      4 4
      255
      an earlier run's picture
      """
    When the author runs "mise-tasks/esp32/qemu --shots shots --count 2"
    Then the command exits with status 1
    And the command's output mentions "QEMU wrote no picture of the panel for shown 2"
    And the file "shots/shown-2.ppm" mentions "an earlier run's picture"

  # GNU date's %N is a literal N on macOS and the BSDs.
  Scenario: The run is timed where date has no nanoseconds
    Given the file "bin/date":
      """sh
      #!/bin/sh
      echo 1765000000N
      """
    When the author runs "mise-tasks/esp32/qemu --shots shots --count 2"
    Then the command exits with status 0
    And the command's output mentions "2 pictures in"

  Scenario Outline: A count or a timeout that is not a plain whole number is named before anything is built
    Given the author's environment has "LJOS_ESP_QEMU_TIMEOUT" set to "<timeout>"
    When the author runs "mise-tasks/esp32/qemu --shots shots --count <count>"
    Then the command exits with status 1
    And the command's output mentions "<named>"
    And the project has no "built.log"

    # bash reads 010 as 8 and stops at 08; test reads both as decimal.
    Examples:
      | timeout | count | named                                                                                     |
      | 60      | 0     | --count 0 is not a whole number of pictures above 0, written without leading zeros        |
      | 60      | 08    | --count 08 is not a whole number of pictures above 0, written without leading zeros       |
      | 60      | 010   | --count 010 is not a whole number of pictures above 0, written without leading zeros      |
      | 010     | 2     | LJOS_ESP_QEMU_TIMEOUT=010 is not a whole number of seconds, written without leading zeros |
      | 1x      | 2     | LJOS_ESP_QEMU_TIMEOUT=1x is not a whole number of seconds, written without leading zeros  |

  Scenario: The program is built in one run and booted in another, which builds nothing
    When the author runs "mise-tasks/esp32/qemu --program smartwatch --build-only"
    Then the command exits with status 0
    And the command's output mentions "built the image of --program smartwatch at "
    And the command's output mentions "mise run esp32:qemu --program smartwatch --no-build boots it"
    And the file "built.log" is:
      """
      cargo build --release --features smartwatch in esp32s3-qemu on the toolchain esp
      """
    Given the file "uart":
      """
      esp32s3-qemu: boot
      esp32s3-qemu: heap internal 160 KiB, psram 8192 KiB
      esp32s3-qemu: graph a=4 b=5 sum=9 effect-runs=2 seen=5,9
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B), live 1830 B in 21 allocations (34 made); esp-alloc used 2104 B of 65536 B
      esp32s3-qemu: shown 1 at 412, wakes 0
      esp32s3-qemu: panel 454x454 rgb565, smartwatch
      esp32s3-qemu: idle
      """
    And the file "still":
      """
      the watch's second hand is between ticks
      """
    And a 4 by 4 image file "face.png" of tiles "#000000, #ff0000, #ff0000, #ff0000 / #00ff00, #00ff00, #00ff00, #00ff00 / #0000ff, #0000ff, #0000ff, #0000ff / #ffffff, #ffffff, #ffffff, #ffffff"
    And the author's environment has "LJOS_ESP_WATCH_PICTURE" set to "{project}/face.png"
    When the author runs "mise-tasks/esp32/qemu --program smartwatch --no-build"
    Then the command exits with status 0
    And the command's output mentions "the panel shows the desktop's watch"
    And the file "built.log" is:
      """
      cargo build --release --features smartwatch in esp32s3-qemu on the toolchain esp
      espflash save-image --chip esp32s3 --merge --flash-size 8mb from target-smartwatch
      qemu -machine esp32s3 -m 8M -global driver=ssi_psram,property=is_octal,value=true
      """

  Scenario: A boot that builds nothing names the build it needs when there is none
    When the author runs "mise-tasks/esp32/qemu --no-build"
    Then the command exits with status 1
    And the command's output mentions "--no-build: there is no image of --program bands at "
    And the command's output mentions "build it first, with mise run esp32:qemu --program bands --build-only (or mise run check:esp32)"
    And the project has no "built.log"

  Scenario: A build that boots nothing has no panel to picture
    When the author runs "mise-tasks/esp32/qemu --build-only --screenshot panel.ppm"
    Then the command exits with status 1
    And the command's output mentions "--build-only boots nothing, so there is no panel for --screenshot or --shots to picture"
    And the project has no "built.log"

  # A table that grows by doubling, or a program's IR kept whole when the
  # device runs only part of it, is a heap a board's PSRAM may not hold:
  # both show in the heap's line after load, so that line is held to a
  # budget and a change that brings either back fails the run.
  Scenario: A program's heap within its budget passes, and the run says what it was held to
    Given the file "budget.json":
      """
      {
        "growth_percent": 2,
        "programs": { "bands": { "high_water_bytes": 1800, "live_allocations": 21 } }
      }
      """
    And the author's environment has "LJOS_ESP_HEAP_BUDGET" set to "{project}/budget.json"
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 0
    And the command's output mentions "the heap's high-water, 1830 B, and its 21 live allocations are within the budget for bands (1800 B and 21 allocations, 2 % more allowed)"

  Scenario: A heap whose high-water grew past its budget fails the run and says by how much
    Given the file "budget.json":
      """
      {
        "growth_percent": 2,
        "programs": { "bands": { "high_water_bytes": 1700, "live_allocations": 21 } }
      }
      """
    And the author's environment has "LJOS_ESP_HEAP_BUDGET" set to "{project}/budget.json"
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "the heap's high-water, 1830 B, is 7.65 % past the budget for bands, 1700 B, where 2 % may be"

  Scenario: More allocations live after load than the budget allows fail the run and say by how much
    Given the file "budget.json":
      """
      {
        "growth_percent": 2,
        "programs": { "bands": { "high_water_bytes": 1830, "live_allocations": 20 } }
      }
      """
    And the author's environment has "LJOS_ESP_HEAP_BUDGET" set to "{project}/budget.json"
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "21 allocations are live after load, 5.00 % past the budget for bands, 20, where 2 % may be"

  # A budget that shrank out of sight lets a change take back what an
  # earlier one saved, 2 % at a time.
  Scenario: A heap well under its budget passes and asks for the budget to be lowered
    Given the file "budget.json":
      """
      {
        "growth_percent": 2,
        "programs": { "bands": { "high_water_bytes": 4000, "live_allocations": 21 } }
      }
      """
    And the author's environment has "LJOS_ESP_HEAP_BUDGET" set to "{project}/budget.json"
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 0
    And the command's output mentions "the heap's high-water, 1830 B, is 54.25 % under the budget for bands, 4000 B: lower the budget to it"

  Scenario: A heap line that does not say its high-water and live allocations fails a run the budget holds
    Given the file "budget.json":
      """
      {
        "growth_percent": 2,
        "programs": { "bands": { "high_water_bytes": 1800, "live_allocations": 21 } }
      }
      """
    And the author's environment has "LJOS_ESP_HEAP_BUDGET" set to "{project}/budget.json"
    And the file "uart":
      """
      esp32s3-qemu: boot
      esp32s3-qemu: heap internal 160 KiB, psram 8192 KiB
      esp32s3-qemu: graph a=4 b=5 sum=9 effect-runs=2 seen=5,9
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water a lot
      esp32s3-qemu: shown 1 at 412, wakes 0
      esp32s3-qemu: panel 480x480 rgb565, 4 bands
      esp32s3-qemu: idle
      """
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "the heap's line does not say \"heap high-water <n> B ... live <n> B in <n> allocations\", which the budget for bands holds"

  Scenario: A budget that cannot be read fails the run and names it
    Given the file "budget.json":
      """
      { "programs": { "bands": { "high_water_bytes": "a lot" } } }
      """
    And the author's environment has "LJOS_ESP_HEAP_BUDGET" set to "{project}/budget.json"
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "budget.json does not give bands a whole high_water_bytes, live_allocations and growth_percent"

  # Only a program the budget leaves out is not held to it, and the run
  # says so; a budget that names a program in a shape the task cannot read
  # is a mistake, never a program left out, so it fails the run.
  Scenario: A program the budget does not name runs unchecked, and the run says so
    Given the file "budget.json":
      """
      {
        "growth_percent": 2,
        "programs": { "smartwatch": { "high_water_bytes": 1800, "live_allocations": 21 } }
      }
      """
    And the author's environment has "LJOS_ESP_HEAP_BUDGET" set to "{project}/budget.json"
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 0
    And the command's output mentions "the heap was not checked: "
    And the command's output mentions "/budget.json names no budget for bands"

  # A machine without python3 runs a program the committed budget does not
  # mention as it ran before there was a budget. A budget the author names
  # is read whatever it holds, and that takes python3.
  Scenario: A program the committed budget does not mention runs where there is no python3, and says its heap was not checked
    Given the directory "tools" has a link to each program on the runner's PATH but "python3"
    And the author's environment has "PATH" set to "{project}/bin:{project}/tools"
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 0
    And the command's output mentions "esp32-heap.json names no budget for bands"
    And the command's output mentions "booted in QEMU, printed every line, and the panel shows its 4 bands"

  Scenario: A budget the author names needs python3, and a run without it says so before anything is built
    Given the file "budget.json":
      """
      {
        "growth_percent": 2,
        "programs": { "bands": { "high_water_bytes": 1830, "live_allocations": 21 } }
      }
      """
    And the author's environment has "LJOS_ESP_HEAP_BUDGET" set to "{project}/budget.json"
    And the directory "tools" has a link to each program on the runner's PATH but "python3"
    And the author's environment has "PATH" set to "{project}/bin:{project}/tools"
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "needs python3 to read the heap budget for bands"
    And the project has no "built.log"

  Scenario: A build that boots nothing needs no python3, though the committed budget names its program
    Given the directory "tools" has a link to each program on the runner's PATH but "python3"
    And the author's environment has "PATH" set to "{project}/bin:{project}/tools"
    When the author runs "mise-tasks/esp32/qemu --program smartwatch --build-only"
    Then the command exits with status 0
    And the command's output mentions "built the image of --program smartwatch at "

  Scenario Outline: A budget in a shape the task cannot read fails the run and says what is wrong
    Given the file "budget.json":
      """
      <budget>
      """
    And the author's environment has "LJOS_ESP_HEAP_BUDGET" set to "{project}/budget.json"
    When the author runs "mise-tasks/esp32/qemu"
    Then the command exits with status 1
    And the command's output mentions "<said>"

    Examples:
      | budget                                                 | said                                                                                 |
      | [1830, 21]                                             | budget.json is not an object of growth_percent and programs                          |
      | { "growth_percent": 2 }                                | budget.json has no programs object, which gives each program its budget by name      |
      | { "growth_percent": 2, "programs": ["bands"] }         | budget.json has no programs object, which gives each program its budget by name      |
      | { "growth_percent": 2, "programs": { "bands": null } } | budget.json gives bands null, not an object of high_water_bytes and live_allocations |
      | { "growth_percent": 2, "programs": { "bands": 1830 } } | budget.json gives bands 1830, not an object of high_water_bytes and live_allocations |

  Scenario: A program the example does not have is named before anything is built
    When the author runs "mise-tasks/esp32/qemu --program clock"
    Then the command exits with status 1
    And the command's output mentions "--program clock is neither bands nor smartwatch"
    And the project has no "built.log"

  Scenario: A panic fails the run even when every line was printed before it
    Given the file "uart":
      """
      esp32s3-qemu: boot
      esp32s3-qemu: graph a=4 b=5 sum=9 effect-runs=2 seen=5,9
      esp32s3-qemu: frame jobs=1 done=1 failed=0 elapsed=212us
      esp32s3-qemu: heap high-water 1830 B (runtime 1210 B, app 620 B), live 1830 B in 21 allocations (34 made); esp-alloc used 2104 B of 65536 B
      esp32s3-qemu: shown 1 at 412, wakes 0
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
