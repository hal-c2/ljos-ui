# Sources:
#   docs/ARCHITECTURE.md goal 2 (typed scripts) and goal 3 (check, lint and test without a running application)
#   docs/research/17-size-tiers.md section 6 (what an author does)
#
# `ljos new`: a directory with an application that runs, with `ljos` alone
# (docs/research/17-size-tiers.md section 6). What it writes is in
# crates/ljos_cli/src/new/.
@ljos-only @headless
Feature: ljos new
  An author with nothing but `ljos` installed starts an application by
  naming it. The directory they get runs, passes its test and builds into
  a program as it is, so the first thing they do is change it.

  Rule: What it writes works with no other setup

    Scenario: A new application checks as it is written
      When the author runs "ljos new counter"
      Then the command exits with status 0
      And the file "counter/Main.ljos" mentions "import Ljos.Ui"
      And the file "counter/Cargo.toml" mentions "[package.metadata.ljos]"
      And the file "counter/.gitignore" mentions "/target"
      When the author runs "ljos check counter"
      Then the command exits with status 0
      And the command's output mentions "0 errors, 0 warnings"

    Scenario: Its files are laid out as the formatter lays them out
      Given the author has run "ljos new counter"
      When the author runs "ljos fmt --check counter"
      Then the command exits with status 0

    Scenario: Its test passes
      Given the author has run "ljos new counter"
      When the author runs "ljos test counter"
      Then the command exits with status 0
      And the command's output mentions "# pass 1"

    Scenario: Its design has no findings
      Given the author has run "ljos new counter"
      When the author runs "ljos audit counter/Main.ljos"
      Then the command exits with status 0
      And the command's output mentions "0 error(s), 0 warning(s), 0 hint(s)"

    Scenario: It runs, and is named as its directory is
      Given the author has run "ljos new counter"
      When the author starts "ljos run counter --headless --mcp=inspect"
      And the agent calls the tool "app_screenshot"
      Then the answer has a PNG picture 320 by 240 pixels
      And the file "counter/Main.ljos" mentions "title: "counter""

    Scenario: It can be built into a program
      Given the author has run "ljos new counter"
      When the author runs "ljos bundle counter --dry"
      Then the command exits with status 0
      And the command's output mentions "tier app"
      And the command's output mentions "counter/target/bundle/counter"

    Scenario: The author is told what to do next
      When the author runs "ljos new counter"
      Then the command's output mentions "cd counter"
      And the command's output mentions "ljos run --watch"
      And the command's output mentions "ljos test"
      And the command's output mentions "ljos bundle"

  Rule: A name is a directory, and never one with something in it

    Scenario: A new application never overwrites a directory with files in it
      Given the file "counter/Main.ljos":
        """ljos
        import Ljos.Ui
        Item { objectName: "mine" }
        """
      When the author runs "ljos new counter"
      Then the command exits with status 1
      And the command's output mentions "has files in it"
      And the file "counter/Main.ljos" mentions "mine"
      And the project has no "counter/Cargo.toml"

    Scenario: The directory may be in another
      When the author runs "ljos new apps/counter"
      Then the command exits with status 0
      And the file "apps/counter/Main.ljos" mentions "title: "counter""

    Scenario: A name no package can have still names the window
      When the author runs "ljos new 3d.tool"
      Then the command exits with status 0
      And the file "3d.tool/Main.ljos" mentions "title: "3d.tool""
      And the file "3d.tool/Cargo.toml" mentions "name = "app-3d-tool""

  Rule: The tier it is started for is one that can be built

    Scenario: The tier is written where the bundle reads it
      When the author runs "ljos new counter --tier app"
      Then the command exits with status 0
      And the file "counter/Cargo.toml" mentions "tier = "app""

    Scenario: One for a panel checks, passes its test and can be built
      When the author runs "ljos new gauge --tier panel"
      Then the command exits with status 0
      And the command's output mentions "ljos run --tier panel"
      And the file "gauge/Cargo.toml" mentions "tier = "panel""
      When the author runs "ljos check gauge"
      Then the command exits with status 0
      And the command's output mentions "0 errors, 0 warnings"
      When the author runs "ljos fmt --check gauge"
      Then the command exits with status 0
      When the author runs "ljos audit gauge/Main.ljos"
      Then the command exits with status 0
      And the command's output mentions "0 error(s), 0 warning(s), 0 hint(s)"
      When the author runs "ljos test gauge"
      Then the command exits with status 0
      And the command's output mentions "# pass 1"
      When the author runs "ljos bundle gauge --dry"
      Then the command exits with status 0
      And the command's output mentions "ljos_example_packed_panel"

    Scenario: A tier there is no program for yet is refused before anything is written
      When the author runs "ljos new counter --tier device"
      Then the command exits with status 1
      And the command's output mentions "does not start tier device yet"
      And the project has no "counter"

    Scenario: A tier nobody knows is answered with the five there are
      When the author runs "ljos new counter --tier tiny"
      Then the command exits with status 2
      And the command's output mentions "device, panel, compact, app, full"
      And the project has no "counter"

  Rule: In the application's directory the commands need no words

    Scenario: The directory's Main runs
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item { Component.onCompleted: App.quit() }
        """
      When the author runs "ljos run --headless"
      Then the command exits with status 0

    Scenario: A directory with no Main says what it looked for
      Given the file "Other.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos run --headless"
      Then the command exits with status 1
      And the command's output mentions "has no Main.ljos or Main.qml"

    Scenario: The directory is what is checked
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos check"
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors"
