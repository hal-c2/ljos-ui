# Sources:
#   docs/ARCHITECTURE.md (section 7.3: the shell's own loop and its host)
#   docs/research/17-size-tiers.md (section 3: what could still be left out)
#   https://wayland.app/protocols/xdg-decoration-unstable-v1
# `mise run bundle` and what a program is built to open its windows with are Ljós's own: Qt picks its
# window system from plugins beside the program.

@ljos-only @headless
Feature: A Linux program carries the window systems and the title bar its author wants
  A program for Linux opens its windows on Wayland and on X11, and draws
  a title bar with the window's title where the Wayland compositor draws
  none. Both are built in unless the author leaves them out: which
  desktop a program is started on is not known when it is built, so
  nothing its QML says can decide it.

  `--no-x11` is for a program that only ever runs on Wayland: started on
  a desktop that has X11 alone, it says what it was built without and
  ends. `--no-title-bar` is for a program whose compositor draws the
  title bars, or that has none: where the compositor draws none, its
  windows get a plain frame without a title, which still moves, resizes
  and closes them.

  Background:
    # The author runs the task without mise, from the scenario's directory;
    # the `mise run` this suite runs under must not say they were elsewhere.
    Given the author's environment has no "MISE_ORIGINAL_CWD"
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
        width: 10
      }
      """

  Rule: Both are built in unless the author says otherwise

    # Without the JS engine the program's defaults are off, and each part it keeps is named.
    Scenario: A program opens on X11 and on Wayland, and draws a title bar
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --no-js"
      Then the command exits with status 0
      And the command's output mentions "--no-default-features"
      And the command's output mentions "--features gl,x11,title-bar "
      And the command's output does not mention "--no-x11"
      And the command's output does not mention "--no-title-bar"

    Scenario: A program the processor draws keeps both
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --no-js --no-gpu"
      Then the command exits with status 0
      And the command's output mentions "--features x11,title-bar "

  Rule: The author leaves out what the program will not meet

    Scenario: A program for Wayland alone
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --js --no-x11"
      Then the command exits with status 0
      And the command's output mentions "opens its windows on Wayland alone (--no-x11): on a desktop with X11 alone it does not start, and says why"
      And the command's output mentions "--no-default-features"
      And the command's output mentions "--features js,gl,title-bar "

    Scenario: A program that leaves the title bar to the compositor
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --js --no-title-bar"
      Then the command exits with status 0
      And the command's output mentions "leaves title bars to the compositor (--no-title-bar): where it draws none, a window has a plain frame without its title, which still moves, resizes and closes it"
      And the command's output mentions "--no-default-features"
      And the command's output mentions "--features js,gl,x11 "

    Scenario: A program without either
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --js --no-x11 --no-title-bar"
      Then the command exits with status 0
      And the command's output mentions "--features js,gl "

    Scenario Outline: A part is left out and asked for at once: <part>
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --no-<part> --with <part>"
      Then the command exits with status 1
      And the command's output mentions "--no-<part> leaves out what --with <part> asks for: one or the other"

      Examples:
        | part      |
        | x11       |
        | title-bar |

    Scenario Outline: Only a Linux program has them to leave out: <option>
      When the author runs "mise-tasks/bundle . --dry --target aarch64-linux-android <option>"
      Then the command exits with status 1
      And the command's output mentions "<option> is for Linux: a program for aarch64-linux-android has neither X11 nor a title bar of its own"

      Examples:
        | option         |
        | --no-x11       |
        | --no-title-bar |
