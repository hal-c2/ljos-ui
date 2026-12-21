# Sources:
#   docs/ARCHITECTURE.md goal 7 (targets) and goal 1 (malleable software: the compiler is the app's choice)
#   docs/research/14-tree-shaking.md (what a program carries is what its files reach)
#   docs/research/16-small-devices.md (what the runtime and the smartwatch link today, and the budget)
#   https://www.espressif.com/sites/default/files/documentation/esp32-s3_datasheet_en.pdf (512 KB SRAM, light sleep)
#   https://docs.rust-embedded.org/book/intro/no-std.html
#   https://docs.esp-rs.org/esp-hal/ (the hardware layer the board's program is written on)
# A microcontroller target is Ljós's own: Qt has nothing to compare it with.
# The runtime's memory is what Ljós's own parts take: the engine, its tables, the renderer's lines
# and the event loop's stacks. What the app's objects, strings and pictures take is the app's, and
# it is reported beside the runtime's, not inside it.

@ljos-only @headless
Feature: A program runs on a small device in the runtime's 256 KB
  The same parts that run an app on a desktop run it on a
  microcontroller with half a megabyte of memory and no operating
  system. A program whose scripts are all typed is compiled ahead of
  time, so it carries no JavaScript engine; the core needs no standard
  library, only an allocator; and the runtime itself keeps within
  256 KB, so the rest of the device's memory is the app's.

  Rule: A program whose scripts all compile ahead of time carries no JavaScript engine

    # The watch's clock alone: every binding and handler of it compiles
    # ahead of time, so it keeps time with no JavaScript engine. 18 November
    # 2026 is a Wednesday; 0 is January.
    Scenario: The smartwatch's clock built without the JavaScript engine keeps time
      Given the file "WallClock.ljos" of the example "smartwatch"
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        WallClock { objectName: "clock" }
        """
      And the system clock reads "2026-11-18T09:41:07Z"
      And the time zone is UTC+01:00
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      Then the program carries no JavaScript engine
      And the property "hours" of "clock" is 10
      And the property "minutes" of "clock" is 41
      And the property "seconds" of "clock" is 0
      And the property "weekday" of "clock" is 3
      And the property "day" of "clock" is 18
      And the property "month" of "clock" is 10
      When the property "precise" of "clock" is set to true
      Then the property "seconds" of "clock" is 7
      When 60 seconds pass
      Then the property "minutes" of "clock" is 42
      And the property "seconds" of "clock" is 7
      And the program carries no JavaScript engine

    Scenario: The smartwatch built without the JavaScript engine runs and keeps time
      Given the files of the example "smartwatch"
      And the system clock reads "2026-11-18T09:41:07Z"
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      Then the program carries no JavaScript engine
      And the property "minutes" of "watch" is 41

    # The face the desktop draws with the JavaScript engine (`ljos render
    # examples/smartwatch --now 2026-11-18T09:41:00Z`, 1.5 s on its clock),
    # which the device's build of the watch is held to as well, on QEMU's
    # panel (esp32-qemu.feature) and in its own crate's test.
    Scenario: The smartwatch built without the JavaScript engine shows the desktop's face
      Given the files of the example "smartwatch"
      And the system clock reads "2026-11-18T09:41:00Z"
      And the time zone is UTC+00:00
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      And the window is 454 by 454 pixels
      And 1500 milliseconds pass
      Then the program carries no JavaScript engine
      And the top left of the window looks like the picture "tooling/small-devices/smartwatch-0941.png": at most 3 % of its pixels differ by more than ΔE 10

    @backlog
    Scenario: A handler only the JavaScript engine can run is refused where it is written
      Given the file "Main.ljos":
        """qml
        import Ljos.Core
        Item {
          property var bag: ({})
          Component.onCompleted: eval("bag.x = 1")
        }
        """
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      Then loading fails with "Main.ljos:4:26: this handler needs the JavaScript engine, which this program was built without"

  @backlog
  Rule: The runtime of a small device keeps within 256 KB

    Scenario: The smartwatch's runtime stays under its budget while it is used
      Given the files of the example "smartwatch"
      And the system clock reads "2026-11-18T09:41:07Z"
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      And memory is counted with the runtime's allocations apart from the app's
      When "Main.ljos" is loaded
      And the user presses the pointer at 227, 227
      And the user releases the pointer at 227, 227
      And 61 seconds pass
      Then the runtime's high-water mark is at most 262144 bytes
      And the app's high-water mark is reported

    Scenario: The memory gate says which part went over
      When the author runs "mise run check:memory --budget 1024"
      Then the command exits with status 1
      And the command's output mentions "is not under the runtime's budget of 1024 bytes"

  @backlog
  Rule: The core builds with no standard library

    Scenario: The core checks for a microcontroller target
      When the author runs "mise run check:nostd"
      Then the command exits with status 0

    Scenario: The board's program checks for the ESP32-S3
      When the author runs "mise run check:esp32"
      Then the command exits with status 0

  @backlog
  Rule: The smartwatch runs on the board

    Background:
      Given the example "smartwatch" is flashed to the board

    Scenario: The watch draws its dial when the board starts
      When the board starts
      Then the board's log mentions "dial drawn"
      And the board's log mentions "runtime high-water mark"

    Scenario: The watch answers a touch and the button
      When the board starts
      And the board's screen is touched at 240,240
      And the board's button is pressed
      Then the board's log mentions "touch 240,240"
      And the board's log mentions "button pressed"

    Scenario: The board sleeps while nothing changes
      When the board starts
      And 5 seconds pass with no input
      Then the board's log mentions "light sleep"
