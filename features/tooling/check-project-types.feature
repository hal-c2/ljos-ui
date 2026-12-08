# Sources:
#   docs/ARCHITECTURE.md sections 5.5 (the type description feeds the compiler) and 12.1 (development)
# `ljos check` and `ljostypes.json` are Ljós's own: Qt has nothing to compare them with.

@ljos-only @headless
Feature: Checking a project whose types are described by its ljostypes.json
  An application that registers types from Rust describes them in
  `ljostypes.json`, and `ljos run` and `ljos migrate` read that file.
  `ljos check` knows the same types: it reads the file named by `--types`,
  else `ljostypes.json` in the directory it checks (each project's own,
  for a tree), and looks no further, as `ljos run` finds it. The file's
  types are checked as the build checks them, so a program that uses them
  checks clean, and a name none of them has is still a mistake. A file
  that is absent is nothing to say; one that was found or named and cannot
  be read stops the check.

  Background:
    Given the file "ljostypes.json":
      """json
      {"format": 2, "modules": [{"uri": "App.Gauges", "versions": ["1.0"], "types": [
        {"name": "Gauge", "since": "1.0", "base": "Item", "baseModule": "QtQuick",
         "creatable": true, "defaultProperty": null, "attached": null,
         "properties": [{"name": "value", "type": "real", "kind": "value", "readonly": false,
           "final": true, "required": false, "constant": false, "group": false,
           "notify": "valueChanged"}],
         "signals": [{"name": "tapped", "parameters": []}],
         "methods": []}]}]}
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      import App.Gauges

      Item {
          Gauge { value: 3; onTapped: value = 0 }
      }
      """

  Rule: The project's ljostypes.json is read

    Scenario: A program that uses the types it describes checks clean
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors"
      And the command's output does not mention "unknown-type"

    Scenario: A name the type does not declare is still a mistake
      Given the file "Main.qml":
        """qml
        import QtQuick
        import App.Gauges

        Item {
            Gauge { valu: 3 }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "valu"
      And the command's output does not mention "unknown-type"

    Scenario: Each project of a tree reads its own
      Given the file "apps/meters/gauge/ljostypes.json":
        """json
        {"format": 2, "modules": [{"uri": "App.Gauges", "versions": ["1.0"], "types": [
          {"name": "Gauge", "since": "1.0", "base": "Item", "baseModule": "QtQuick",
           "creatable": true, "defaultProperty": null, "attached": null,
           "properties": [], "signals": [], "methods": []}]}]}
        """
      And the file "apps/meters/gauge/Main.qml":
        """qml
        import QtQuick
        import App.Gauges

        Gauge { }
        """
      And the file "apps/meters/plain/Main.qml":
        """qml
        import QtQuick
        import App.Gauges

        Gauge { }
        """
      When the author runs "ljos check --tree apps"
      Then the command exits with status 1
      And the command's output mentions "plain/Main.qml"
      And the command's output does not mention "gauge/Main.qml"

    Scenario: The directory checked is the only one looked in
      Given the file "ui/Main.qml":
        """qml
        import QtQuick
        import App.Gauges

        Gauge { }
        """
      When the author runs "ljos check ui"
      Then the command exits with status 1
      And the command's output mentions "Gauge"

  Rule: A file named with --types is read instead

    Scenario: The file named is the one the types are read from
      Given the file "ui/Main.qml":
        """qml
        import QtQuick
        import App.Gauges

        Gauge { }
        """
      When the author runs "ljos check --types ljostypes.json ui"
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors"

    Scenario: The project's own file is not read beside it
      Given the file "types/own.json":
        """json
        {"format": 2, "modules": [{"uri": "App.Gauges", "versions": ["1.0"], "types": [
          {"name": "Dial", "since": "1.0", "base": "Item", "baseModule": "QtQuick",
           "creatable": true, "defaultProperty": null, "attached": null,
           "properties": [], "signals": [], "methods": []}]}]}
        """
      When the author runs "ljos check --types types/own.json ."
      Then the command exits with status 1
      And the command's output mentions "Gauge"

    Scenario: A file named must be there
      When the author runs "ljos check --types absent.json ."
      Then the command exits with status 1
      And the command's output mentions "absent.json"

  Rule: A file that was found and cannot be read stops the check

    Scenario Outline: The check names the file and what is wrong with it
      Given the file "ljostypes.json":
        """json
        <text>
        """
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output mentions "ljostypes.json"
      And the command's output mentions "<says>"

      Examples:
        | text                         | says                               |
        | not json                     | expected                           |
        | {"format": 1, "modules": []} | type dump format 1 where 2 is read |
