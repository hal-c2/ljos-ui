# Sources:
#   docs/research/17-size-tiers.md (the tiers, what each has, the report and the steps)
#   docs/research/15-runtime-modules.md (modules a file's import loads)
#   docs/research/16-small-devices.md (what a device runs)
# A program's size tier is Ljós's own: Qt has nothing to compare it with. The sizes themselves are
# measured by `mise run bench:size`, never by a scenario.

@ljos-only @headless
Feature: One app, built for a microcontroller, a window or everything
  An application's files stay the same whatever it is built for. Its
  author picks one of five tiers by name: `device` (no operating
  system), `panel` (Linux with no window system), `compact` (a small
  program in a window), `app` (the whole toolkit, less what the program
  does not reach) and `full` (what `app` has, changed by the person
  using it). With no choice it is `app`. Each tier has what the one
  before it has. What a file uses that its tier lacks is an error where
  it is written, before anything is built, and one report says what the
  program weighs and which line brought each part in.

  Rule: What a tier lacks is refused where it is written

    Scenario: A type outside the tier names the tier that has it
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          ListView { model: 3 }
        }
        """
      When the author runs "ljos check --tier device ."
      Then the command exits with status 1
      And the command's output mentions "Main.ljos:3"
      And the command's output mentions "ListView is not in the "device" tier: it is there from "compact" on"

    Scenario: A property outside the tier is refused as a type is
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          state: "on"
        }
        """
      When the author runs "ljos check --tier device ."
      Then the command exits with status 1
      And the command's output mentions "Rectangle.state is not in the "device" tier"

    Scenario: A binding that runs as a script is refused in a tier with no script engine
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          width: "a-b".split("-").reduce((sum, part) => sum + part.length, 0)
        }
        """
      When the author runs "ljos check --tier compact ."
      Then the command exits with status 1
      And the command's output mentions "the "compact" tier has no JavaScript engine"

    Scenario Outline: A file of the smallest tier is right in every tier
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 40; height: 20; fill: "steelblue"
          Accessible.role: Accessible.Button
          Accessible.name: "Dim"
          Tap { onTapped: parent.opacity = 0.5 }
        }
        """
      When the author runs "ljos check --tier <tier> ."
      Then the command exits with status 0

      Examples:
        | tier    |
        | device  |
        | panel   |
        | compact |
        | app     |
        | full    |

    Scenario: A tier that does not exist is refused with those that do
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos check --tier tiny ."
      Then the command exits with status 2
      And the command's output mentions "device, panel, compact, app, full"

  Rule: The tier is one setting of the application

    Background:
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          ListView { model: 3 }
        }
        """
      And the text file "Cargo.toml":
        """
        [package]
        name = "counter"
        version = "0.1.0"
        edition = "2024"

        [package.metadata.ljos]
        tier = "device"
        """

    Scenario: The application's manifest says its tier
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output mentions "ListView is not in the "device" tier"

    Scenario: The command line overrides the manifest
      When the author runs "ljos check --tier app ."
      Then the command exits with status 0

  @backlog
  Rule: An author starts and builds an app with ljos alone

    Scenario: A new application checks as it is written
      When the author runs "ljos new counter"
      Then the command exits with status 0
      And the file "counter/Main.ljos" mentions "import Ljos.Ui"
      And the file "counter/Cargo.toml" mentions "[package.metadata.ljos]"
      When the author runs "ljos check counter"
      Then the command exits with status 0

    Scenario: A new application never overwrites a directory with files in it
      Given the file "counter/Main.ljos":
        """ljos
        import Ljos.Ui
        Item { objectName: "mine" }
        """
      When the author runs "ljos new counter"
      Then the command exits with status 1
      And the file "counter/Main.ljos" mentions "mine"

    Scenario: A dry bundle says what it would build, and for which tier
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "tier app"

    Scenario: A program on the shared runtime is laid out without compiling Rust
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos bundle . --dry --dylib"
      Then the command exits with status 0
      And the command's output does not mention "cargo"

  @backlog
  Rule: A report says what each part costs and what brought it in

    Scenario: A part of the program is named with the line that needs it
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Image { source: "photo.jpg" }
        }
        """
      When the author runs "ljos check --costs ."
      Then the command exits with status 0
      And the command's output mentions "JPEG pictures"
      And the command's output mentions "Main.ljos:3"

    Scenario: The report says what keeps the program out of the next smaller tier
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          Button { text: "Save" }
        }
        """
      When the author runs "ljos check --costs ."
      Then the command exits with status 0
      And the command's output mentions "Main.ljos:2: Ljos.Controls is not in the "compact" tier"

    Scenario: The report says accessibility is there and why
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos check --costs --tier compact ."
      Then the command exits with status 0
      And the command's output mentions "accessibility"

  @backlog
  Rule: The toolkit's own controls run without the script engine

    Scenario: A program with a button needs no script engine
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          Button { text: "Save" }
        }
        """
      When the author runs "ljos check --reaches ."
      Then the command exits with status 0
      And the command's output mentions "runs without the JS engine"

  @backlog
  Rule: A full program loads each heavy part when a file imports it

    Scenario Outline: A file that imports a part loads its module and no other
      Given a program built with "--dylib"
      And the file "Main.qml":
        """qml
        import QtQuick
        import <import>
        Item {}
        """
      When the program loads "Main.qml"
      Then the program's loaded modules are "<import>"

      Examples:
        | import               |
        | QtQml.XmlListModel   |
        | QtQuick.LocalStorage |
        | QtMultimedia         |
        | QtQuick3D            |
