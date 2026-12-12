# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules; §4.21: compiled away; §4.25: imports and exports; §5.1)
#   https://tc39.es/ecma262/#sec-imports
#   https://tc39.es/ecma262/#sec-exports
#   https://doc.qt.io/qt-6/qtqml-syntax-imports.html
# Qt has no TC39 import in a QML document and no exported component: there is nothing to compare with.

@ljos-only @headless
Feature: A `.ljos` file imports and exports with TC39's module syntax
  Scripts, TypeScript types and other files' components come into a
  `.ljos` file through `import … from`, and a file exports the components
  it declares with `export component`. QML's object syntax and its module
  imports (`import Ljos.Controls`) are unchanged.

  Rule: Named imports bring a module's values and types

    Scenario: A named import gives a value and a type, unqualified
      Given the file "logic.lts":
        """ts
        export type Filter = "all" | "done"
        export const none: Filter = "all"
        export function count(f: Filter): number {
          return match (f) { when "all": 3; when "done": 1; }
        }
        """
      And the file "Main.ljos":
        """ljos
        import { type Filter, none, count } from "./logic.lts"
        Item {
          objectName: "root"
          property Filter working: none
          property int shown: count(working)
        }
        """
      When "Main.ljos" is loaded
      Then the property "shown" of "root" is 3

    Scenario: A namespace import keeps the qualified names
      Given the file "logic.ts":
        """ts
        export function twice(n: number): number { return n * 2 }
        """
      And the file "Main.ljos":
        """ljos
        import * as Logic from "./logic.ts"
        Item {
          objectName: "root"
          property int four: Logic.twice(2)
        }
        """
      When "Main.ljos" is loaded
      Then the property "four" of "root" is 4

    # Not said yet: the examples still import scripts QML's way, until migrate writes TC39's.
    @backlog
    Scenario: QML's script import is an error in a `.ljos` file, whose fix writes TC39's
      Given the file "logic.ts":
        """ts
        export const gap: number = 4
        """
      And the file "Main.ljos":
        """ljos
        import "logic.ts" as Logic
        Item { property int gap: Logic.gap }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:1:1: error: a `.ljos` file imports a script with TC39's form: `import * as Logic from "./logic.ts"` [ljos-qml-import]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: An imported name the file also declares is an error
      Given the file "logic.ts":
        """ts
        export const gap: number = 4
        """
      And the file "Main.ljos":
        """ljos
        import { gap } from "./logic.ts"
        Item { property int gap: 2 }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:1:18: error: `gap` is imported, and is also a property of the file [import-shadow]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A side-effect import is an error
      Given the file "setup.ts":
        """ts
        export const ready: boolean = true
        """
      And the file "Main.ljos":
        """ljos
        import "./setup.ts"
        Item { }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:1:9: error: an import of a `.ljos` file names what it brings [ljos-import-names]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

  Rule: A file exports components, and another imports them by name

    Scenario: A file of components exports two, keeps one, and has no root
      Given the file "Kit.ljos":
        """ljos
        /// A small round count.
        export component Badge: Rectangle {
          required property int count
          width: 10 * count
          height: 10
        }
        export component Chip: Row {
          Badge { count: 1 }
          Spacer { }
        }
        component Spacer: Item { width: 4; height: 4 }
        """
      And the file "Main.ljos":
        """ljos
        import { Badge, Chip } from "./Kit.ljos"
        Row {
          Badge { objectName: "badge"; count: 3 }
          Chip { objectName: "chip" }
        }
        """
      When "Main.ljos" is loaded
      Then the property "width" of "badge" is 30
      And the property "width" of "chip" is 14

    Scenario: A component the file does not export is no other file's
      Given the file "Kit.ljos":
        """ljos
        export component Badge: Rectangle { }
        component Spacer: Item { }
        """
      And the file "Main.ljos":
        """ljos
        Item {
          Kit.Spacer { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:2:11: error: `Kit.Spacer` is not exported by `Kit.ljos`, which exports `Badge` [unknown-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A directory import names the files' components
      Given the file "parts/Gauge.ljos":
        """ljos
        Item { width: 7 }
        """
      And the file "Main.ljos":
        """ljos
        import { Gauge } from "./parts/"
        Item {
          Gauge { objectName: "gauge" }
        }
        """
      When "Main.ljos" is loaded
      Then the property "width" of "gauge" is 7

    # Ljós's API has a `Pages` of its own (a StackLayout): the file's wins.
    Scenario: A property typed by a file imported by name holds that file's object
      Given the file "Pages.ljos":
        """ljos
        Item {
          property int count
        }
        """
      And the file "Main.ljos":
        """ljos
        import { Pages } from "./Pages.ljos"
        Item {
          objectName: "root"
          property Pages deck: Pages { count: 3 }
          property list<Pages> decks: [Pages { count: 4 }]
          property int seen: deck.count
          property int listed: decks.length
        }
        """
      When "Main.ljos" is loaded
      Then the property "seen" of "root" is 3
      And the property "listed" of "root" is 1
      And the log has no warnings

  # A reload session does not yet follow a TC39 import from the importer to the file it names.
  Rule: Saving a file reloads the files that import it

    @backlog
    Scenario: An export the importer still names keeps the old generation live
      Given the file "Kit.ljos":
        """ljos
        export component Badge: Rectangle { width: 5 }
        """
      And the file "Main.ljos":
        """ljos
        import { Badge } from "./Kit.ljos"
        Item { Badge { objectName: "badge" } }
        """
      When "Main.ljos" is loaded
      And the file "Kit.ljos" is changed to:
        """ljos
        export component Pill: Rectangle { width: 5 }
        """
      Then the application's errors mention "Main.ljos:1:10: Kit.ljos does not export Badge"
      And the property "width" of "badge" is 5

  # `ljos migrate` does not write TC39's imports yet.
  Rule: Migrating to `.ljos` writes TC39's imports

    @backlog
    Scenario: Migrate writes each script and path import in TC39's form
      Given the file "logic.ts":
        """ts
        export function twice(n: number): number { return n * 2 }
        """
      And the file "parts/Gauge.qml":
        """qml
        import Ljos.Ui
        Item { }
        """
      And the file "Main.qml":
        """qml
        import Ljos.Ui
        import "logic.ts" as Logic
        import "parts"
        Item {
          property int four: Logic.twice(2)
          Gauge { }
        }
        """
      When the author runs "ljos migrate --write Main.qml"
      Then the file "Main.ljos" is:
        """ljos
        import * as Logic from "./logic.ts"
        import { Gauge } from "./parts/"
        Item {
          property int four: Logic.twice(2)
          Gauge { }
        }
        """

    @backlog
    Scenario: A classic script that keeps state keeps its file `.qml`
      Given the file "count.js":
        """js
        var n = 0
        function next() { n += 1; return n }
        """
      And the file "Main.qml":
        """qml
        import Ljos.Ui
        import "count.js" as Count
        Item { property int first: Count.next() }
        """
      When the author runs "ljos migrate --write Main.qml"
      Then the command prints:
        """
        kept ./Main.qml:2:1: `count.js` keeps state of its own per importing object, which a module would share
        1 files, 0 lowered, 1 kept
        """

    @backlog
    Scenario: An inline component another file names is exported
      Given the file "Kit.qml":
        """qml
        import Ljos.Ui
        Item {
          component Badge: Rectangle { }
          component Spacer: Item { }
        }
        """
      And the file "Main.qml":
        """qml
        import Ljos.Ui
        Item { Kit.Badge { } }
        """
      When the author runs "ljos migrate --write ."
      Then the file "Kit.ljos" is:
        """ljos
        Item {
          export component Badge: Rectangle { }
          component Spacer: Item { }
        }
        """
      And the file "Main.ljos" is:
        """ljos
        import { Badge } from "./Kit.ljos"
        Item { Badge { } }
        """
