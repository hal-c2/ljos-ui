# Sources:
#   docs/ARCHITECTURE.md sections 5.5 (the type description feeds the compiler) and 12.1 (development)
#   https://github.com/hal-c2/ljos-ui/issues/1645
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
  be read stops the check. `ljos check --port` reads it the same way, and
  the import path: what the program has of its own is not Ljós's to lack.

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

  Rule: A module Ljós does not have hides nothing of the types described

    Scenario Outline: A module that stands in is imported beside the program's own
      Given the file "Main.qml":
        """qml
        import QtQuick
        import <first>
        import <second>

        Item {
            <name> { value: 3; onTapped: value = 0 }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors"
      And the command's output does not mention "unknown-property"
      And the command's output does not mention "unknown-signal"

      Examples:
        | first               | second               | name        |
        | App.Gauges          | QtWebEngine          | Gauge       |
        | QtWebEngine         | App.Gauges           | Gauge       |
        | App.Gauges 1.0      | QtWebEngine 1.10     | Gauge       |
        | App.Gauges          | QtWebEngine as Web   | Gauge       |
        | App.Gauges as Meter | QtWebEngine          | Meter.Gauge |
        | App.Gauges as Both  | QtWebEngine as Both  | Both.Gauge  |
        | App.Gauges          | QtQuick3D.Helpers    | Gauge       |
        | App.Gauges          | QtQuick3D.AssetUtils | Gauge       |

    Scenario: What a type that stands in is given is said once, at its import
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtWebEngine

        Item {
            WebEngineView { audioMuted: true; onLoadingChanged: console.log("loading") }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors, 1 warnings"
      And the command's output mentions "[stand-in]"

    Scenario: A name no type of the file has is still a mistake
      Given the file "Main.qml":
        """qml
        import QtQuick
        import App.Gauges
        import QtWebEngine

        Item {
            Gauge { valu: 3 }
            Item { widht: 3 }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output mentions "`valu` is not a property of `Gauge`"
      And the command's output mentions "`widht` is not a property of `Item`"

    Scenario: A component made of a type described is known by it
      Given the file "Dial.qml":
        """qml
        import QtQuick
        import App.Gauges
        import QtWebEngine

        Gauge { property int turns }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            Dial { value: 3; turns: 1; onTapped: value = 0 }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output does not mention "unknown-property"
      And the command's output does not mention "unknown-signal"

    Scenario: The program's own table describes a type of such a module
      Given the file "own.json":
        """json
        {"format": 2, "modules": [{"uri": "QtWebEngine", "versions": ["1.0"], "types": [
          {"name": "WebEngineView", "since": "1.0", "base": "Item", "baseModule": "QtQuick",
           "creatable": true, "defaultProperty": null, "attached": null,
           "properties": [{"name": "zoomed", "type": "real", "kind": "value", "readonly": false,
             "final": true, "required": false, "constant": false, "group": false,
             "notify": "zoomedChanged"}],
           "signals": [], "methods": []}]}]}
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtWebEngine

        WebEngineView { zoomed: 2 }
        """
      When the author runs "ljos check --types own.json ."
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors, 0 warnings"

  Rule: A type described is not one of Qt's of the same name

    Scenario: A file means the type of the module it imports
      Given the file "ljostypes.json":
        """json
        {"format": 2, "modules": [{"uri": "App.Gauges", "versions": ["1.0"], "types": [
          {"name": "Text", "since": "1.0", "base": "Item", "baseModule": "QtQuick",
           "creatable": true, "defaultProperty": null, "attached": null,
           "properties": [{"name": "level", "type": "real", "kind": "value", "readonly": false,
             "final": true, "required": false, "constant": false, "group": false,
             "notify": "levelChanged"}],
           "signals": [], "methods": []}]}]}
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import App.Gauges

        Text { level: 3 }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors, 0 warnings"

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

  Rule: `ljos check --port` leaves out what the program registers itself

    # A module Ljós does not build has its types stand in as an empty Item, for any name nothing
    # else the file imports has: a program's own type beside one was listed as QtQuick's.
    # https://github.com/hal-c2/ljos-ui/issues/1656
    Scenario: A type ljostypes.json describes is not missing
      Given the file "Main.qml":
        """qml
        import QtQuick
        import App.Gauges
        import QtWebEngine

        Item {
            Gauge { value: 3; onTapped: value = 0 }
        }
        """
      When the author runs "ljos check --port --deny-missing ."
      Then the command exits with status 0
      And the command's output does not mention "Gauge"

    Scenario: A type of a module Ljós does not build is missing from that module
      Given the file "Main.qml":
        """qml
        import QtQuick
        import App.Gauges
        import QtWebEngine

        Item {
            Gauge { value: 3 }
            WebEngineView { }
        }
        """
      When the author runs "ljos check --port --json ."
      Then the command exits with status 0
      And the command's output mentions ""module": "QtWebEngine""
      And the command's output mentions ""type": "WebEngineView""
      And the command's output does not mention "Gauge"

    # A build that denies what Ljós lacks fails on it, though no table lists the module's types.
    Scenario: A type of a module Ljós does not build fails a check that denies missing ones
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtWebEngine

        Item {
            WebEngineView { }
        }
        """
      When the author runs "ljos check --port --deny-missing ."
      Then the command exits with status 1
      And the command's output mentions "WebEngineView"
      And the command's output mentions "QtWebEngine"
      And the command's output mentions "1 types or members Ljós lacks"

    # Nothing says which of the two modules has the type, so nothing says Ljós lacks it.
    Scenario: A name that may be of either of two modules is unknown, not missing
      Given the file "apps/Main.qml":
        """qml
        import QtQuick
        import App.Gauges
        import QtWebEngine

        Item {
            Gauge { value: 3; onTapped: value = 0 }
        }
        """
      When the author runs "ljos check --port --deny-missing apps"
      Then the command exits with status 0
      And the command's output mentions "Gauge"
      And the command's output mentions "cannot place 1"

    Scenario: The file named with --types is read for the report too
      Given the file "ui/Main.qml":
        """qml
        import QtQuick
        import App.Gauges

        Gauge { }
        """
      When the author runs "ljos check --port --types ljostypes.json ui"
      Then the command exits with status 0
      And the command's output does not mention "Gauge"

    Scenario: A module on the import path is the program's too
      Given the file "shared/Parts/qmldir":
        """
        module Parts
        Badge 1.0 Badge.qml
        """
      And the file "shared/Parts/Badge.qml":
        """qml
        import QtQuick
        Rectangle { width: 40; height: 20 }
        """
      And the file "ui/Main.qml":
        """qml
        import QtQuick
        import Parts

        Item {
            Badge { radius: 3 }
        }
        """
      When the author runs "ljos check --port ui -I shared"
      Then the command exits with status 0
      And the command's output mentions "1 files"
      And the command's output does not mention "Badge"

    # A module Ljós does not build has no table to say what it has, and without a table of Qt's
    # types neither has QtQuick: the name was given to the module that is not built.
    # https://github.com/hal-c2/ljos-ui/issues/1733
    Scenario: A type Ljós lacks is not given to a module Ljós does not build
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtWebEngine

        Item {
            BorderImageMesh { }
        }
        """
      When the author runs "ljos check --port --json ."
      Then the command exits with status 0
      And the command's output mentions ""type": "BorderImageMesh""
      And the command's output does not mention ""module": "QtWebEngine""

    Scenario: A type Ljós lacks is missing from the one Qt module that can have it
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
            BorderImageMesh { }
        }
        """
      When the author runs "ljos check --port --deny-missing ."
      Then the command exits with status 1
      And the command's output mentions "BorderImageMesh"
      And the command's output mentions "1 types or members Ljós lacks"

    Scenario: A type Ljós builds in another module is not missing from the one it is imported from
      Given the file "Main.qml":
        """qml
        import QtQuick3D.AssetUtils as Assets

        Assets.RuntimeLoader { source: "chair.glb" }
        """
      When the author runs "ljos check --port --deny-missing ."
      Then the command exits with status 0
      And the command's output mentions "QtQuick3D.AssetUtils"
      And the command's output mentions "Ljós has 2, lacks 0, cannot place 0"

    Scenario: A member Ljós lacks is reported where a component of the import path is given it
      Given the file "shared/Parts/qmldir":
        """
        module Parts
        Badge 1.0 Badge.qml
        """
      And the file "shared/Parts/Badge.qml":
        """qml
        import QtQuick
        Area { property string title; drag.smoothed: true }
        """
      And the file "shared/Parts/Area.qml":
        """qml
        import QtQuick
        MouseArea { hoverEnabled: true }
        """
      And the file "ui/Main.qml":
        """qml
        import QtQuick
        import Parts

        Item {
            Badge { title: "New"; scrollGestureEnabled: false }
        }
        """
      When the author runs "ljos check --port --deny-missing ui -I shared"
      Then the command exits with status 1
      And the command's output mentions "1 files"
      And the command's output mentions "MouseArea.scrollGestureEnabled"
      And the command's output mentions "1 types or members Ljós lacks"
      And the command's output does not mention "title"

    # What a component declares is the program's, whatever Qt's type has of the same name.
    Scenario: A member a component declares itself is not missing
      Given the file "Badge.qml":
        """qml
        import QtQuick
        MouseArea { property bool scrollGestureEnabled: false }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Badge {
            id: badge
            scrollGestureEnabled: true
            onScrollGestureEnabledChanged: badge.scrollGestureEnabled = false
        }
        """
      When the author runs "ljos check --port --deny-missing ."
      Then the command exits with status 0
      And the command's output does not mention "crollGestureEnabled"

    # `ScrollBar.vertical` is a value the attached type holds, not a type `vertical` of a
    # module imported as `ScrollBar`.
    Scenario: A member of what an attached property holds is a use of the type that attaches it
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        ScrollView {
            ScrollBar.vertical.policy: ScrollBar.AlwaysOn
            Rectangle { Drag.hotSpot.x: 3 }
        }
        """
      When the author runs "ljos check --port ."
      Then the command exits with status 0
      And the command's output mentions "Ljós has 6, lacks 0, cannot place 0"
      And the command's output does not mention "(unplaced)"
