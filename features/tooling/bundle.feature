# Sources:
#   docs/ARCHITECTURE.md principle 5 (the parser is the app's choice)
#   docs/BENCHMARKS.md, "Cross-compiling for a small board"
#   docs/research/15-runtime-modules.md (the set --dylib lays out, steps D1 and D2)
#   https://doc.qt.io/qt-6/qml-qtquick-application.html (arguments)

@ljos-only @headless
Feature: A directory of QML built into a small program of its own
  `mise run bundle DIR` builds the QML of DIR into one program: its QML
  compiled into a pack the program carries, no parser, and only the parts
  of the toolkit its QML reaches or it asks for. It is built for size and
  stripped, for this machine or for another one (`--target`), so that it
  is one file to copy to a device, or into a guest, and run. The program takes the options a
  shipped application needs, which directories its scripts may read and
  write, and passes the rest of its command line to the application.
  `--dylib` lays it out instead as a program beside the shared runtime
  every program of a set loads. `--dry` says what would be built and
  builds nothing: what the QML reaches is read by the `ljos` that
  `LJOS_BIN` names, and without one the dry run says what would read it.

  Background:
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
          Component.onCompleted: {
              console.log("arguments " + Application.arguments.slice(1).join(" "))
              Qt.quit()
          }
      }
      """

  Rule: The application is told the command line after the program

    Scenario: What follows the program is the application's own
      When the packed application runs with the arguments "--store /mail --drafts /drafts"
      Then the packed application's errors mention "debug: arguments --store /mail --drafts /drafts"

    Scenario: With nothing after the program it is told nothing
      When the packed application runs
      Then the packed application's errors mention "debug: arguments"
      And the packed application's errors do not mention "undefined"

  Rule: The build takes only what its QML reaches and what it is asked for

    Scenario: A dry run names the program, the size profile and the directory
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "-p ljos_example_packed_app"
      And the command's output mentions "--profile small"
      And the command's output mentions "LJOS_APP_DIR="
      And the command's output does not mention "--features"

    Scenario: Quick3D and the inspector are asked for by name
      When the author runs "mise-tasks/bundle . --dry --3d --inspector"
      Then the command exits with status 0
      And the command's output mentions "--features quick3d,inspector"

    Scenario: An opt-in module is built in by name
      When the author runs "mise-tasks/bundle . --dry --with folderlistmodel,woff"
      Then the command exits with status 0
      And the command's output mentions "--features folderlistmodel,woff"

    Scenario: Another machine's program is built for its target
      When the author runs "mise-tasks/bundle . --dry --target aarch64-unknown-linux-gnu"
      Then the command exits with status 0
      And the command's output mentions "--target aarch64-unknown-linux-gnu"

    Scenario: A root other than Main is named
      When the author runs "mise-tasks/bundle . --dry --root Main"
      Then the command exits with status 0
      And the command's output mentions "LJOS_APP_ROOT=Main"

    Scenario: A root in Ljós's dialect is its .ljos file
      Given the file "watch/Main.ljos":
        """qml
        import Ljos.Ui
        Item {}
        """
      When the author runs "mise-tasks/bundle watch --dry"
      Then the command exits with status 0
      And the command's output mentions "LJOS_APP_ROOT=Main"

    Scenario: A relative output path is where the author is
      Given the file "sub/README":
        """
        Where the author stands, below the application's directory.
        """
      When the author runs "mise-tasks/bundle .. --dry --out watch" in "sub"
      Then the command exits with status 0
      And the command's output mentions "into /"
      And the command's output mentions "/sub/watch"

    Scenario: A directory without its root file is refused before anything is built
      When the author runs "mise-tasks/bundle . --dry --root Missing"
      Then the command exits with status 1
      And the command's output mentions "Missing.ljos"
      And the command's output mentions "Missing.qml"

    # Not --dry, so CI keeps each refusal for its shards as it keeps a
    # program (features/README.md, "A set of programs that share the
    # runtime"): it is also the ledger's one build that fails, and its one
    # outline that builds. scripts/kept_programs_test.py holds it here.
    Scenario Outline: A bundle asked for <what> is refused before anything is built
      When the author runs "mise-tasks/bundle . <options> --out app"
      Then the command exits with status 1
      And the command's output mentions "<why>"
      And the project has no "app"

      Examples:
        | what                                | options        | why                                                |
        | a root it does not have             | --root Missing | has no Missing.ljos or Missing.qml                 |
        | a way to shake there is not         | --shake some   | --shake is types, modules or none                  |
        | the JS engine both with and without | --js --no-js   | --js keeps the JS engine and --no-js leaves it out |

  # The scenarios above run with LJOS_BIN naming the ljos under test. Here
  # none is named, and the cargo on PATH notes that it ran.
  Rule: A dry run starts no build

    Background:
      Given the file "bin/cargo":
        """sh
        #!/bin/sh
        echo "cargo $*" >> "$(dirname "$0")/../built.log"
        exit 1
        """
      And the author's environment has "PATH" set to "{project}/bin:{PATH}"
      And the author's environment has "CARGO_TARGET_DIR" set to "{project}/target"
      And the author's environment has no "LJOS_BIN"

    Scenario: With no ljos named, a dry run says which build would read the reach
      When the author runs "mise-tasks/bundle . --dry --target aarch64-unknown-linux-gnu --out app"
      Then the command exits with status 0
      And the command's output mentions "would build: cargo build -p ljos_cli --bin ljos"
      And the command's output mentions "small profile, aarch64-unknown-linux-gnu"
      And the command's output mentions "LJOS_BIN"
      And the project has no "built.log"

    Scenario: The size check's dry run builds nothing either
      When the author runs "mise-tasks/bench/size --check --dry"
      Then the command exits with status 0
      And the command's output mentions "would build: cargo build -p ljos_cli --bin ljos"
      And the command's output mentions "smartwatch-size.json"
      And the project has no "built.log"

  # Built on this machine or not, a set is laid out for a Linux target:
  # each scenario names one, so that it says the same on any machine.
  Rule: --dylib lays out a program and the shared runtime it loads

    Scenario: A set is the program, the runtime and Rust's standard library, built without LTO
      When the author runs "mise-tasks/bundle . --dry --dylib --target aarch64-unknown-linux-gnu --out app"
      Then the command exits with status 0
      And the command's output mentions "--profile dylib"
      And the command's output mentions "--features dylib"
      And the command's output mentions "RUSTFLAGS='-C prefer-dynamic'"
      And the command's output mentions "/app: bin/app, lib/libljos_dylib<hash>.so and lib/libstd<hash>.so"

    Scenario: A part asked for is built into the shared runtime
      When the author runs "mise-tasks/bundle . --dry --dylib --target aarch64-unknown-linux-gnu --with collation"
      Then the command exits with status 0
      And the command's output mentions "--features collation,dylib"

    Scenario Outline: A module asked for is a library of the set, which the runtime loads when a file imports it
      When the author runs "mise-tasks/bundle . --dry --dylib --target aarch64-unknown-linux-gnu --with <module> --out app"
      Then the command exits with status 0
      And the command's output mentions "-p ljos_<module>_module"
      And the command's output mentions "ljos_example_packed_app/<module>"
      And the command's output mentions "lib/ljos/libljos_<module>.so"
      And the command's output mentions "lib/ljos/modules.json"

      Examples:
        | module |
        | lottie |
        | media  |
        | xml    |

    Scenario: A profile named is the one a set is built with
      When the author runs "mise-tasks/bundle . --dry --dylib --target aarch64-unknown-linux-gnu --profile release"
      Then the command exits with status 0
      And the command's output mentions "--profile release"

    Scenario: A set for macOS or Windows is refused, and says which step lays it out
      When the author runs "mise-tasks/bundle . --dry --dylib --target aarch64-apple-darwin"
      Then the command exits with status 1
      And the command's output mentions "step D9 of docs/research/15-runtime-modules.md"
