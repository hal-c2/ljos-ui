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

  Rule: A type imported by name is read wherever an annotation names it

    Scenario: A function's annotations read a type imported by name
      Given the file "rows.ts":
        """ts
        export type Row = { size: string }
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import { type Row } from "./rows.ts"
        Item {
          function takes(row: Row): void { console.log(row.nope) }
          function gives(): Row { return { size: 1 } }
          function holds(): void { const row: Row = { size: 2 }; console.log(row) }
          function lists(rows: Row[]): string[] { return rows.map((row: Row) => row.nope) }
          function maybe(row: Row | undefined): number { return row?.size ?? 0 }
          onWidthChanged: { const row: Row = { size: 3 }; console.log(row) }
          Timer { onTriggered: { const row: Row = { size: 4 }; console.log(row) } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:3:52: error: `nope` has no type: `{ size: string }` has no member of that name [ts-no-any]
        Main.ljos:4:36: error: `size` is a string; this gives it a number [ts-assign-type]
        Main.ljos:5:47: error: `row.size` is a string; this gives it a number [ts-assign-type]
        Main.ljos:6:77: error: `nope` has no type: `{ size: string }` has no member of that name [ts-no-any]
        Main.ljos:7:50: error: this function returns a number; this gives it a string or a number [ts-assign-type]
        Main.ljos:8:40: error: `row.size` is a string; this gives it a number [ts-assign-type]
        Main.ljos:9:45: error: `row.size` is a string; this gives it a number [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    Scenario: A type imported by name is an argument, a bound and a part of another type
      Given the file "rows.ts":
        """ts
        export type Row = { size: string }
        export type Pair<T> = { first: T; second: T }
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import { type Row, type Pair as Two } from "./rows.ts"
        Item {
          function pair(two: Two<number>): string { return two.first }
          function rows(two: Two<Row>): number { return two.first.size }
          function few(two: Two): void { console.log(two) }
          function map(by: Map<string, Row>): void { by.set("a", { size: 1 }) }
          function made(): void { new Map<string, Row>().set("a", { size: 2 }) }
          function bound<T extends Row>(row: T): number { return row.size }
          function named(): void {
            type Held = { row: Row }
            const held: Held = { row: { size: 3 } }
            console.log(held, { size: 4 } satisfies Row)
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:3:45: error: this function returns a string; this gives it a number [ts-assign-type]
        Main.ljos:4:42: error: this function returns a number; this gives it a string [ts-assign-type]
        Main.ljos:5:21: error: `Two` takes 1 type argument, and is given 0 [ts-assign-type]
        Main.ljos:6:60: error: `value.size` is a string; this gives it a number [ts-assign-type]
        Main.ljos:7:61: error: `value.size` is a string; this gives it a number [ts-assign-type]
        Main.ljos:8:51: error: this function returns a number; this gives it a string [ts-assign-type]
        Main.ljos:11:33: error: `held.row.size` is a string; this gives it a number [ts-assign-type]
        Main.ljos:12:25: error: `size` is a string; this gives it a number [ts-assign-type]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    Scenario: An annotation that names what the module does not export as a type is an error
      Given the file "rows.ts":
        """ts
        export type Row = { size: string }
        export const row: Row = { size: "a" }
        type Own = { size: string }
        export const own: Own = { size: "b" }
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import { type Rows, type Own, row } from "./rows.ts"
        Item {
          function wrong(rows: Rows): void { console.log(rows) }
          function kept(own: Own): void { console.log(own) }
          function value(held: row): void { console.log(held) }
          function read(held: typeof row): void { console.log(held.nope) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:3:24: error: `Rows` is not a type rows.ts exports: it exports the types `Row` [unknown-type]
        Main.ljos:4:22: error: `Own` is not a type rows.ts exports: export it there (`export type Own`) [unknown-type]
        Main.ljos:5:24: error: `row` is not a type rows.ts exports: it exports the types `Row` [unknown-type]
        Main.ljos:6:60: error: `nope` has no type: `{ size: string }` has no member of that name [ts-no-any]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: A type of the script's own hides an imported one, and an imported one hides the library's
      Given the file "rows.ts":
        """ts
        export type Row = { size: string }
        export type Request = { path: string }
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import { type Row, type Request } from "./rows.ts"
        Item {
          function own<Row>(row: Row): Row { return row }
          function inner(): number {
            type Row = { size: number }
            const row: Row = { size: 1 }
            return row.size
          }
          function sent(request: Request): string { return request.path }
          function page(request: Request): string { return request.url }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:10:60: error: `url` has no type: `{ path: string }` has no member of that name [ts-no-any]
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

  # `ljos migrate` writes one only for a type whose name is a global's (migrate-global-names.feature).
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
