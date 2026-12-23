# Sources:
#   docs/ARCHITECTURE.md section 12.1 (development)
#   https://github.com/hal-c2/ljos-ui/issues/1291
#   https://github.com/hal-c2/ljos-ui/issues/1298
#   https://github.com/hal-c2/ljos-ui/issues/1645
# `ljos check` and `ljos audit` are Ljós's own: Qt has nothing to compare them with.

@ljos-only @headless
Feature: Checking and auditing a program whose modules are on its import path
  A program's shared components are often in a directory of their own,
  found on its import path. `ljos migrate` takes that path as `-I DIR`;
  `ljos check` and `ljos audit` take it too, so a type of a module there
  is known to them as it is to the program. What is below the import path
  is compiled with the project and not reported on itself. `ljos audit`
  takes several files, or a directory for every file below it, and
  audits a directory's files in one engine, in one report, failing when
  any of them has an error. It knows the program's own types as `ljos run`
  does: from the file `--types` names, else the project's `ljostypes.json`.

  Background:
    Given the file "shared/Parts/qmldir":
      """
      module Parts
      Badge 1.0 Badge.qml
      """
    And the file "shared/Parts/Badge.qml":
      """qml
      import QtQuick
      Rectangle { width: 40; height: 20; color: "steelblue" }
      """
    And the file "app/Main.qml":
      """qml
      import QtQuick
      import Parts

      Rectangle {
          width: 200
          height: 100
          color: "white"
          Badge { x: 10; y: 10 }
      }
      """

  Rule: `ljos check` reads the import path

    Scenario: A module on the import path is known to the check
      When the author runs "ljos check app -I shared --no-lint"
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors"

    Scenario: Without it the module's types are not known
      When the author runs "ljos check app --no-lint"
      Then the command exits with status 1
      And the command's output mentions "`Badge` is not a type of anything the file imports"

    Scenario: A mistake below the import path is not the project's
      Given the file "shared/Parts/Spare.qml":
        """qml
        import QtQuick
        Rectangle { width: 40; height: 20; color: "steelblue"
        """
      When the author runs "ljos check app -I shared --no-lint"
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors"
      And the command's output does not mention "Spare.qml"

    Scenario: The project's own types and the import path are read together
      Given the file "app/ljostypes.json":
        """json
        {"format": 2, "modules": [{"uri": "App.Gauges", "versions": ["1.0"], "types": [
          {"name": "Gauge", "since": "1.0", "base": "Item", "baseModule": "QtQuick",
           "creatable": true, "defaultProperty": null, "attached": null,
           "properties": [], "signals": [], "methods": []}]}]}
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import App.Gauges
        import Parts

        Rectangle {
            width: 200
            height: 100
            color: "white"
            Badge { x: 10; y: 10 }
            Gauge { x: 60; y: 10; width: 40; height: 20 }
        }
        """
      When the author runs "ljos check app -I shared --no-lint"
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors"

    Scenario: A module's type is not Qt's of the same name
      Given the file "shared/Parts/qmldir":
        """
        module Parts
        Badge 1.0 Badge.qml
        Text 1.0 Text.qml
        """
      And the file "shared/Parts/Text.qml":
        """qml
        import QtQuick
        Rectangle { property int level }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import Parts

        Rectangle {
            Text { level: 3 }
        }
        """
      When the author runs "ljos check app -I shared --no-lint"
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors, 0 warnings"

    # An error in a build with a table of Qt's types and a warning in one without, so the exit
    # status is not asked for here.
    Scenario: A misspelt member of Qt's type is reported beside a module's type of a name Qt has
      Given the file "shared/Parts/qmldir":
        """
        module Parts
        Badge 1.0 Badge.qml
        Text 1.0 Text.qml
        """
      And the file "shared/Parts/Text.qml":
        """qml
        import QtQuick
        Rectangle { property int level }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import Parts

        Rectangle {
            Text { level: 3 }
            Item { widht: 3 }
        }
        """
      When the author runs "ljos check app -I shared --no-lint"
      Then the command's output mentions "`widht` is not a property of `Item`"
      And the command's output does not mention "`level` is not a property"

  Rule: `ljos audit` reads the import path, and audits many files at once

    Scenario: A file whose module is on the import path is audited
      When the author runs "ljos audit app/Main.qml -I shared --matrix current --rules layout-offscreen"
      Then the command exits with status 0
      And the command's output mentions "0 error(s), 0 warning(s), 0 hint(s) at 1 point(s)"

    Scenario: A directory's files are audited in one report
      Given the file "app/Panel.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        Rectangle {
            width: 100
            height: 50
            color: "white"
            Button { x: 90; text: "Help" }
        }
        """
      When the author runs "ljos audit app -I shared --matrix current --rules layout-offscreen"
      Then the command exits with status 1
      And the command's output mentions "app/Main.qml:"
      And the command's output mentions "app/Panel.qml:"
      And the command's output does not mention "/app/Panel.qml:"
      And the command's output mentions "2 file(s): 1 error(s), 0 warning(s), 0 hint(s)"

    Scenario: Files named together are audited in one report
      Given the file "app/Panel.qml":
        """qml
        import QtQuick
        Rectangle { width: 100; height: 50; color: "white" }
        """
      When the author runs "ljos audit app/Main.qml app/Panel.qml -I shared --matrix current --rules layout-offscreen"
      Then the command exits with status 0
      And the command's output mentions "app/Main.qml:"
      And the command's output mentions "app/Panel.qml:"
      And the command's output does not mention "/app/Main.qml:"
      And the command's output mentions "2 file(s): 0 error(s), 0 warning(s), 0 hint(s)"

    Scenario: One file's heavy turn is not counted against the files after it
      Given the file "app/Heavy.qml":
        """qml
        import QtQuick
        Rectangle {
            width: 100
            height: 50
            property int total: 0
            Timer {
                interval: 10
                running: true
                onTriggered: {
                    let sum = 0
                    for (let i = 0; i < 5000000; i++) sum += i % 7
                    total = sum
                }
            }
        }
        """
      When the author runs "ljos audit app/Heavy.qml app/Main.qml -I shared --matrix current --rules health-turn-over-budget"
      Then the command exits with status 1
      And the command's output mentions "2 file(s): 1 error(s), 0 warning(s), 0 hint(s)"

    Scenario: One file's fault is not counted against the files after it
      Given the file "app/Broken.qml":
        """qml
        import QtQuick
        Rectangle {
            width: 100
            height: 50
            Component.onCompleted: { throw new Error("broken at start") }
        }
        """
      When the author runs "ljos audit app/Broken.qml app/Main.qml -I shared --matrix current --rules health-fault"
      Then the command exits with status 1
      And the command's output mentions "broken at start"
      And the command's output mentions "2 file(s): 1 error(s), 0 warning(s), 0 hint(s)"

    Scenario: Several files' reports in JSON are each under its file
      Given the file "app/Panel.qml":
        """qml
        import QtQuick
        Rectangle { width: 100; height: 50; color: "white" }
        """
      When the author runs "ljos audit app/Main.qml app/Panel.qml -I shared --matrix current --rules layout-offscreen --json"
      Then the command exits with status 0
      And the command's output mentions "{\"files\":[{\"file\":\"app/Main.qml\",\"report\":{"
      And the command's output mentions "{\"file\":\"app/Panel.qml\",\"report\":{"
      And the command's output does not mention "file(s):"

    Scenario: Each file of a directory is audited under its own theme
      Given the file "app/sub/Card.qml":
        """qml
        import QtQuick
        Rectangle { width: 100; height: 50; color: "white" }
        """
      And the file "app/sub/theme.json":
        """
        { this is not a theme
        """
      When the author runs "ljos audit app -I shared --matrix current --rules layout-offscreen"
      Then the command exits with status 1
      And the command's output mentions "sub/theme.json"

    Scenario: A directory of one file is said as a directory of several
      Given the file "solo/Main.qml":
        """qml
        import QtQuick
        Rectangle { width: 200; height: 100; color: "white" }
        """
      When the author runs "ljos audit solo --matrix current --rules layout-offscreen"
      Then the command exits with status 0
      And the command's output mentions "solo/Main.qml:"
      And the command's output mentions "1 file(s): 0 error(s), 0 warning(s), 0 hint(s)"

  Rule: The audit knows the program's own types as ljos run does

    Scenario: The project's ljostypes.json is read
      Given the file "meter/ljostypes.json":
        """json
        {"format": 2, "modules": [{"uri": "App.Gauges", "versions": ["1.0"], "types": [
          {"name": "Gauge", "since": "1.0", "base": "Item", "baseModule": "QtQuick",
           "creatable": true, "defaultProperty": null, "attached": null,
           "properties": [{"name": "value", "type": "real", "kind": "value", "readonly": false,
             "final": true, "required": false, "constant": false, "group": false,
             "notify": "valueChanged"}],
           "signals": [], "methods": []}]}]}
        """
      And the file "meter/Main.qml":
        """qml
        import QtQuick
        import App.Gauges

        Rectangle {
            width: 200
            height: 100
            color: "white"
            Gauge { x: 10; y: 10; width: 40; height: 20; value: 3 }
        }
        """
      When the author runs "ljos audit meter/Main.qml --matrix current --rules layout-offscreen"
      Then the command exits with status 0
      And the command's output mentions "Gauge stand in: no Rust code provides them"
      And the command's output mentions "0 error(s), 0 warning(s), 0 hint(s) at 1 point(s)"

    Scenario: --types names the file to read
      Given the file "types/gauges.json":
        """json
        {"format": 2, "modules": [{"uri": "App.Gauges", "versions": ["1.0"], "types": [
          {"name": "Gauge", "since": "1.0", "base": "Item", "baseModule": "QtQuick",
           "creatable": true, "defaultProperty": null, "attached": null,
           "properties": [{"name": "value", "type": "real", "kind": "value", "readonly": false,
             "final": true, "required": false, "constant": false, "group": false,
             "notify": "valueChanged"}],
           "signals": [], "methods": []}]}]}
        """
      And the file "plain/Main.qml":
        """qml
        import QtQuick
        import App.Gauges

        Rectangle {
            width: 200
            height: 100
            color: "white"
            Gauge { x: 10; y: 10; width: 40; height: 20; value: 3 }
        }
        """
      When the author runs "ljos audit plain/Main.qml --types types/gauges.json --matrix current --rules layout-offscreen"
      Then the command exits with status 0
      And the command's output mentions "Gauge stand in: no Rust code provides them"
      And the command's output mentions "0 error(s), 0 warning(s), 0 hint(s) at 1 point(s)"
