# Sources:
#   docs/DIALECT.md (§4.23: `.ljos` and `.qml`; §4.24: a `.ljos` file is strict, and starts from a prelude; §5.1)
#   https://doc.qt.io/qt-6/qtqml-documents-structure.html (pragma ComponentBehavior)
#   https://doc.qt.io/qt-6/qtqml-cppintegration-exposecppattributes.html#exposing-properties (RESET)
#   https://doc.qt.io/qt-6/qtquick-positioning-anchors.html
# Qt has no `.ljos` file, no prelude and no strict mode: there is nothing to compare with.

@ljos-only @headless
Feature: A `.ljos` file is strict, and starts from a prelude
  A `.ljos` file sees `Ljos.Ui`, `Ljos.Core` and `Ljos.Layout` without
  importing them. It types every property, and the components it
  declares are bound to where they are declared unless it says
  otherwise. A `.qml` file is untouched by all of it.

  Rule: The prelude gives Ljos.Ui, Ljos.Core and Ljos.Layout

    Scenario: A `.ljos` file names a text, a timer and a column without importing them
      Given the file "Main.ljos":
        """ljos
        Column {
          objectName: "root"
          property int ticks: 0
          Text { text: t`Hello` }
          Timer { interval: 50; running: true; onTriggered: parent.ticks += 1 }
        }
        """
      When "Main.ljos" is loaded
      And 80 milliseconds pass
      Then the property "ticks" of "root" is 1

    # Not said yet: the ledger and the examples still write these imports, until migrate drops them.
    @backlog
    Scenario: An unqualified import of a prelude module is a warning, and a qualified one is not
      Given the file "Pad.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core as Core
        Item {
          property Core.Timer clock
        }
        """
      When the files are checked
      Then the check reports:
        """
        Pad.ljos:1:1: warning: `Ljos.Ui` is in every `.ljos` file's prelude; this import changes nothing [prelude-import]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A file beside it that has a prelude type's name wins, with a warning
      Given the file "Text.ljos":
        """ljos
        Item { property string text }
        """
      And the file "Card.ljos":
        """ljos
        Item {
          Text { text: t`Hello` }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Card.ljos:2:11: warning: `Text` is `Text.ljos` beside this file, which hides the prelude's `Text`; import it by name to say so [prelude-shadow]
        2 files, 0 errors, 1 warnings
        """

    Scenario: Importing the shadowing file by name says it is meant
      Given the file "Text.ljos":
        """ljos
        Item { property string text }
        """
      And the file "Card.ljos":
        """ljos
        import { Text } from "./Text.ljos"
        Item {
          Text { text: t`Hello` }
        }
        """
      When the files are checked
      Then the check reports:
        """
        2 files, 0 errors, 0 warnings
        """

    Scenario: A file beside it that has the name of one of JavaScript's globals is not what an expression reads
      Given the file "Map.ljos":
        """ljos
        Item { property int zoom: 3 }
        """
      And the file "Card.ljos":
        """ljos
        Item {
          property int size: new Map<string, number>().size
          Map { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Card.ljos:2:34: warning: `Map` is the global `Map` here, not the project's: rename the project's, or read it through the name of an import [global-shadow]
        2 files, 0 errors, 1 warnings
        """

    Scenario: `pragma Prelude: none` leaves the file only what it imports
      Given the file "Bare.ljos":
        """ljos
        pragma Prelude: none
        import Ljos.Ui
        Item {
          Timer { interval: 100 }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Bare.ljos:4:11: error: `Timer` is not a type of anything the file imports [unknown-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: Two imports that give one name are an error
      Given the file "Kit.ljos":
        """ljos
        export component Badge: Rectangle { }
        """
      And the file "Shop.ljos":
        """ljos
        export component Badge: Rectangle { }
        """
      And the file "Pick.ljos":
        """ljos
        import { Badge } from "./Kit.ljos"
        import { Badge } from "./Shop.ljos"
        Item {
          Badge { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Pick.ljos:2:18: error: `./Kit.ljos` and `./Shop.ljos` both give `Badge`; import one of them under another name (`import { Badge as ShopBadge }`) [import-clash]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

  # Strict typing, the Bound default and migrate are not built yet (DIALECT.md §4.24's status).
  Rule: A `.ljos` file types every property

    @backlog
    Scenario: A `var` property is an error whose fix names the type
      Given the file "Count.ljos":
        """ljos
        Item {
          property var n: 3
          property unknown row
        }
        """
      When the files are checked
      Then the check reports:
        """
        Count.ljos:2:12: error: a property of a `.ljos` file has a type; this one holds an `int` [ljos-untyped-property]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    @backlog
    Scenario: The same property in a `.qml` file is allowed, as Qt has it
      Given the file "Count.qml":
        """qml
        import QtQuick
        Item {
          property var n: 3
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

  Rule: A property that undefined resets takes undefined

    Scenario: A size and an anchor are given undefined by a binding and by a script
      Given the file "Badge.ljos":
        """ljos
        Item {
          id: root
          property bool loose: false
          Rectangle {
            width: root.loose ? undefined : 70
            anchors.right: root.loose ? undefined : parent.right
            function free() { width = undefined; anchors.right = undefined }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A property the file declares has no reset, and refuses undefined
      Given the file "Gap.ljos":
        """ljos
        Item {
          property real gap: 4
          function free() { gap = undefined }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gap.ljos:3:29: error: `gap` is a real; this gives it undefined [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

  Rule: Components are bound unless the file says Unbound

    @backlog
    Scenario: A delegate reads an id around it with no pragma
      Given the file "Main.ljos":
        """ljos
        Item {
          id: root
          objectName: "root"
          property int gap: 6
          property int seen: 0
          Repeater {
            model: 2
            delegate: Item { Component.onCompleted: root.seen += root.gap }
          }
        }
        """
      When "Main.ljos" is loaded
      Then the property "seen" of "root" is 12

    @backlog
    Scenario: Writing the default is a warning
      Given the file "Main.ljos":
        """ljos
        pragma ComponentBehavior: Bound
        Item { }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:1:1: warning: components are bound in every `.ljos` file; this pragma changes nothing [ljos-redundant-pragma]
        1 files, 0 errors, 1 warnings
        """

  Rule: Migrating to `.ljos` writes what strict asks for

    @backlog
    Scenario: Migrate drops the prelude's imports, types each var, and drops Bound
      Given the file "Pad.qml":
        """qml
        pragma ComponentBehavior: Bound
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          property var n: 3
          property var label: "a"
          property var row
          Button { text: label }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Pad.qml to ./Pad.ljos (5 edits; 1 property typed `unknown`)
        1 files, 1 lowered, 0 kept
        """
      And the file "Pad.ljos" is:
        """ljos
        import Ljos.Controls
        Item {
          property int n: 3
          property string label: "a"
          property unknown row
          Button { text: label }
        }
        """

    @backlog
    Scenario: Migrate types a var from every write, not its literal alone
      Given the file "Half.qml":
        """qml
        import Ljos.Ui
        Item {
          property var n: 0
          Component.onCompleted: n = n / 2
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Half.qml to ./Half.ljos (2 edits)
        1 files, 1 lowered, 0 kept
        """
      And the file "Half.ljos" is:
        """ljos
        Item {
          property real n: 0
          Component.onCompleted: n = n / 2
        }
        """

    @backlog
    Scenario: A component the file hands elsewhere is written Unbound
      Given the file "Shelf.qml":
        """qml
        import Ljos.Ui
        import Ljos.Core
        Item {
          property Component made: card
          Component { id: card; Item { } }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the file "Shelf.ljos" is:
        """ljos
        pragma ComponentBehavior: Unbound
        Item {
          property Component made: card
          Component { id: card; Item { } }
        }
        """

    @backlog
    Scenario: A delegate that reads its model's context gets required properties
      Given the file "Names.qml":
        """qml
        import Ljos.Ui
        import Ljos.Layout
        Column {
          Repeater {
            model: ["a", "b"]
            delegate: Text { text: `${index}: ${modelData}` }
          }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the file "Names.ljos" is:
        """ljos
        Column {
          Repeater {
            model: ["a", "b"]
            delegate: Text {
              required property int index
              required property string modelData
              text: `${index}: ${modelData}`
            }
          }
        }
        """
