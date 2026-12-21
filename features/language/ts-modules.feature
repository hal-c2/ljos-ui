# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules)
#   https://www.typescriptlang.org/docs/handbook/2/modules.html
#   https://www.typescriptlang.org/tsconfig/#erasableSyntaxOnly
#   https://tc39.es/ecma262/2024/#sec-properties-of-the-promise-constructor (Promise's statics)
#   https://github.com/microsoft/TypeScript/tree/main/src/lib (lib.es2015.promise, es2020.promise, es2021.promise, es2024.promise)
# Qt imports only JavaScript: a `.ts` module is Ljós's own, so there is nothing to compare it with.

@ljos-only @headless
Feature: TypeScript modules imported by a QML file
  A file imports a TypeScript module as it imports a script, with
  `import "filter.ts" as Logic`, and reaches what the module exports
  through the name. The module's types are only for the checker: they
  are erased before it runs, and what is left runs as a script does. A
  module imports another with `import { x } from "./other.ts"`.

  Background:
    Given the file "filter.ts":
      """ts
      export interface Row { tag: string; count: number }
      export type Tag = "a" | "b"
      const rows: readonly Row[] = [{ tag: "a", count: 2 }, { tag: "b", count: 3 }]
      export function only(tag: Tag): number {
        let total: number = 0
        for (const row of rows) { if (row.tag === tag) { total = total + row.count } }
        return total
      }
      export const label: string = "rows"
      """

  Scenario: A handler of a file in Ljós's API calls a function the module exports
    Given the QML:
      """ljos
      import Ljos.Ui
      import "filter.ts" as Logic
      Item {
        objectName: "root"
        property real shown: 0
        property string title: Logic.label
        function choose() { shown = Logic.only("a") }
      }
      """
    When the method "choose" of "root" is called
    Then the property "shown" of "root" is 2
    And the property "title" of "root" is "rows"

  Scenario: A module imports what another module exports
    Given the file "sum.ts":
      """ts
      import { only } from "./filter.ts"
      import * as Filter from "./filter.ts"
      export function both(): number { return only("a") + Filter.only("b") }
      """
    And the QML:
      """ljos
      import Ljos.Ui
      import "sum.ts" as Sum
      Item {
        objectName: "root"
        property real total: Sum.both()
      }
      """
    Then the property "total" of "root" is 5

  Scenario: A file in Qt's QML imports a module too
    Given the QML:
      """qml
      import QtQuick
      import "filter.ts" as Logic
      Item {
        objectName: "root"
        property int shown: Logic.only("b")
      }
      """
    Then the property "shown" of "root" is 3

  Scenario: A type the module erases does not join the lines around it
    Given the file "steps.ts":
      """ts
      let count: number = 0
      function bump(): number { count = count + 1; return count }
      export const once = bump
      type Step = number
      (bump)()
      export function times(): number { return count }
      """
    And the QML:
      """ljos
      import Ljos.Ui
      import "steps.ts" as Steps
      Item {
        objectName: "root"
        property real shown: Steps.times()
      }
      """
    Then the property "shown" of "root" is 1

  Scenario: The checker types what a module exports
    Given the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "filter.ts" as Logic
      Item {
        property real shown: Logic.only("a")
        property string title: Logic.label
        function choose() { shown = Logic.only("b") }
      }
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """

  Scenario: A call of what a module exports is checked against its parameters
    Given the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "filter.ts" as Logic
      Item {
        property real shown: Logic.only("c")
        property string title: Logic.only("a")
        function choose() { shown = Logic.only("a", "b") }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pick.ljos:4:41: error: `tag` is `"a" | "b"`; this gives it `"c"` [ts-assign-type]
      Pick.ljos:5:32: error: `title` is a string; this gives it a number [ts-assign-type]
      Pick.ljos:6:37: error: this call takes 1 arguments, and is given 2 [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  Scenario: A name the module does not export is reported
    Given the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "filter.ts" as Logic
      Item {
        property real shown: Logic.total("a")
        property real many: Logic.rows.length
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pick.ljos:4:36: error: `total` is not exported by filter.ts: it exports `only` and `label` [unknown-member]
      Pick.ljos:5:35: error: `rows` is not exported by filter.ts: export it there (`export const rows`) [unknown-member]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: A module's own errors are reported at the module's lines
    Given the file "bad.ts":
      """ts
      export const limit: number = "10"
      export enum Side { Left, Right }
      export function half(n: number): string { return n / 2 }
      """
    And the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "bad.ts" as Bad
      Item {
        property real shown: Bad.limit
      }
      """
    When the files are checked
    Then the check reports:
      """
      bad.ts:1:20: error: `limit` is a number; this gives it a string [ts-assign-type]
      bad.ts:2:14: error: an `enum` is not only a type, and does not erase: write a union of strings (`type Mode = "a" | "b"`) [ts-forbidden]
      bad.ts:3:49: error: this function returns a string; this gives it a number [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  Scenario: A module a script imports is checked as one the file imports is
    Given the file "bad.ts":
      """ts
      export enum Side { Left, Right }
      export const limit: number = "10"
      """
    And the file "helper.js":
      """js
      .import "bad.ts" as Bad
      function limit() { return Bad.limit }
      """
    And the file "Pick.qml":
      """qml
      import QtQuick
      import "helper.js" as Helper
      Item {
        property var shown: Helper.limit()
      }
      """
    When the files are checked
    Then the check reports:
      """
      bad.ts:1:14: error: an `enum` is not only a type, and does not erase: write a union of strings (`type Mode = "a" | "b"`) [ts-forbidden]
      bad.ts:2:20: error: `limit` is a number; this gives it a string [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: A file that reaches a module with an error does not load, and says where in the module
    Given the file "bad.ts":
      """ts
      export const limit: number = "10"
      export enum Side { Left, Right }
      """
    And the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "bad.ts" as Bad
      Item {
        property real shown: Bad.limit
      }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Loader { objectName: "loader"; source: "Pick.ljos" }
      }
      """
    Then the property "status" of "loader" is 3
    And the log has a warning matching "Pick\.ljos: bad\.ts:1:20: `limit` is a number; this gives it a string"

  Scenario: A test file that reaches a module with an error is a failed test, at the module's line
    Given the file "bad.ts":
      """ts
      export const limit: number = "10"
      """
    And the file "tst_limit.qml":
      """qml
      import QtQuick
      import QtTest
      import "bad.ts" as Bad
      TestCase {
        name: "Limit"
        function test_it() { compare(Bad.limit, "10") }
      }
      """
    When the tests are run
    Then the test report is:
      """
      FAIL!  : tst_limit::compile() `limit` is a number; this gives it a string
         Loc: [bad.ts(1)]
      Totals: 0 passed, 1 failed, 0 skipped
      """

  Scenario: An edit that breaks a module is refused, at the module's line, and the file runs as it was
    Given the QML:
      """ljos
      import Ljos.Ui
      import "filter.ts" as Logic
      Item {
        objectName: "root"
        property real shown: Logic.only("a")
      }
      """
    When the file "filter.ts" is changed to:
      """ts
      export type Tag = "a" | "b"
      export enum Side { Left, Right }
      export function only(tag: Tag): number { return tag === "a" ? 7 : 0 }
      """
    And a reload happens
    Then the reload error is in "filter.ts" at line 2
    And the property "shown" of "root" is 2

  Scenario: What a module imports from another is checked at the module's lines
    Given the file "sum.ts":
      """ts
      import { only, type Row } from "./filter.ts"
      import * as Filter from "./filter.ts"
      export function both(): number { return only("a") + Filter.only(2) }
      export const first: Row = { tag: "a", count: "2" }
      """
    And the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "sum.ts" as Sum
      Item {
        property real total: Sum.both()
      }
      """
    When the files are checked
    Then the check reports:
      """
      sum.ts:3:71: error: `tag` is `"a" | "b"`; this gives it `2` [ts-assign-type]
      sum.ts:4:20: error: `first.count` is a number; this gives it a string [ts-assign-type]
      3 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: A property typed by the module holds what it is given
    Given the QML:
      """ljos
      import Ljos.Ui
      import "filter.ts" as Logic
      Item {
        objectName: "root"
        property Logic.Row picked: ({ tag: "b", count: 3 })
        property list<Logic.Row> kept: []
        property Logic.Tag tag: "a"
        property real shown: 0
        property real fired: 0
        signal chosen(row: Logic.Row)
        onChosen: row => { fired = row.count }
        function keep(row: Logic.Row): void { kept = [row]; tag = "b"; shown = row.count; chosen(row) }
        function choose() { keep(picked) }
      }
      """
    When the method "choose" of "root" is called
    Then the property "shown" of "root" is 3
    And the property "tag" of "root" is "b"
    And the property "fired" of "root" is 3

  Scenario: A list typed by the module and given nothing is an empty list
    Given the file "count.ts":
      """ts
      import type { Row } from "./filter.ts"
      export function count(rows: readonly Row[]): number {
        let n = 0
        for (const _ of rows) n++
        return n
      }
      """
    And the QML:
      """ljos
      import Ljos.Ui
      import "filter.ts" as Logic
      import "count.ts" as Count
      Item {
        objectName: "root"
        property list<Logic.Row> kept
        property real before: -1
        property real after: -1
        function choose() {
          before = Count.count(kept)
          kept = [{ tag: "a", count: 1 }]
          after = Count.count(kept)
        }
      }
      """
    When the method "choose" of "root" is called
    Then the property "before" of "root" is 0
    And the property "after" of "root" is 1

  Scenario: What a declaration typed by the module is given is checked
    Given the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "filter.ts" as Logic
      Item {
        property Logic.Tag tag: "c"
        property Logic.Row picked: ({ tag: "a", count: "1" })
        property list<Logic.Row> kept: [picked, 2]
        signal chosen(row: Logic.Row)
        function keep(row: Logic.Row): void { tag = row.tag; chosen(row.count) }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pick.ljos:4:33: error: `tag` is `"a" | "b"`; this gives it `"c"` [ts-assign-type]
      Pick.ljos:5:36: error: `picked.count` is a number; this gives it a string [ts-assign-type]
      Pick.ljos:6:40: error: `kept` is a list<Logic.Row>; this gives it a (number | Row)[] [ts-assign-type]
      Pick.ljos:8:47: error: `tag` is `"a" | "b"`; this gives it `string` [ts-assign-type]
      Pick.ljos:8:69: error: `row` is `Row`; this gives it a number [ts-assign-type]
      2 files, 5 errors, 0 warnings
      ljos: 5 errors
      """

  Scenario: A type the module does not export is reported
    Given the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "filter.ts" as Logic
      Item {
        property Logic.Rows many
        function keep(row: Logic.Line): void { }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pick.ljos:4:24: error: `Rows` is not a type filter.ts exports: it exports the types `Row` and `Tag` [unknown-type]
      Pick.ljos:5:34: error: `Line` is not a type filter.ts exports: it exports the types `Row` and `Tag` [unknown-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: An interface that extends another has the other's members too
    Given the file "caps.ts":
      """ts
      export interface Point { title: string }
      export interface Capability extends Point { icon: string }
      export const caps: readonly Capability[] = [{ title: "Run", icon: "run" }]
      """
    And the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "caps.ts" as Caps
      Item {
        property Caps.Capability picked: ({ title: "Stop", icon: "stop" })
        property Caps.Capability half: ({ icon: "half" })
        function name(cap: Caps.Capability): string { return cap.title + cap.icon }
        function all(): string { return Caps.caps.map(cap => name(cap)).join(", ") }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pick.ljos:5:40: error: `half.title` is a string, and this leaves it out [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: An interface that extends a name the checker does not know still has its own members
    Given the file "caps.ts":
      """ts
      export interface Capability extends Pointt { icon: string }
      """
    And the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "caps.ts" as Caps
      Item {
        property Caps.Capability picked: ({ icon: "stop" })
        property Caps.Capability bare: ({})
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pick.ljos:5:40: error: `bare.icon` is a string, and this leaves it out [ts-assign-type]
      caps.ts:1:43: error: `Pointt` is not a type this module declares or imports: declare it, or import it from the module that exports it [unknown-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # tsc's TS2304. A name declared further on, a generic alias's own type
  # parameter and a type of TypeScript's library are each a type.
  Scenario: A type name the module neither declares nor imports is reported where it is written
    Given the file "shapes.ts":
      """ts
      export const size: Pointt = 1
      export function area(box: Later, scale: Record<string, number>): number { return box.w * (scale["x"] ?? 1) }
      export interface Later { w: number; next?: Later; at?: Spot }
      export type Box<T> = { item: T }
      export const boxed: Box<Partial<Later>> = { item: {} }
      """
    And the file "Use.ljos":
      """ljos
      import Ljos.Ui
      import "shapes.ts" as Shapes
      Item {
        property real size: Shapes.size
        property real area: Shapes.area({ w: 2 }, { x: 3 })
      }
      """
    When the files are checked
    Then the check reports:
      """
      shapes.ts:1:26: error: `Pointt` is not a type this module declares or imports: declare it, or import it from the module that exports it [unknown-type]
      shapes.ts:3:62: error: `Spot` is not a type this module declares or imports: declare it, or import it from the module that exports it [unknown-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # tsc's TS2304 again: a generic's type arguments are types written there
  # too, whether the generic is TypeScript's, the module's own or another
  # module's.
  Scenario: A type name among a generic's type arguments is reported where it is written
    Given the file "other.ts":
      """ts
      export type Box<T> = { item: T }
      """
    And the file "shapes.ts":
      """ts
      import * as Other from "./other.ts"
      export type Box<T> = { item: T }
      export function kept(sizes: Record<string, Wibble>, box: Box<Wobble>, other: Other.Box<Wubble>): number { return 1 }
      export const size: number = 1
      """
    And the file "Use.ljos":
      """ljos
      import Ljos.Ui
      import "shapes.ts" as Shapes
      Item {
        property real size: Shapes.size
      }
      """
    When the files are checked
    Then the check reports:
      """
      shapes.ts:3:50: error: `Wibble` is not a type this module declares or imports: declare it, or import it from the module that exports it [unknown-type]
      shapes.ts:3:68: error: `Wobble` is not a type this module declares or imports: declare it, or import it from the module that exports it [unknown-type]
      shapes.ts:3:94: error: `Wubble` is not a type this module declares or imports: declare it, or import it from the module that exports it [unknown-type]
      3 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  Scenario: An interface that extends a class of the web still has its own members
    Given the file "caps.ts":
      """ts
      export interface Tagged extends Headers { count: number }
      """
    And the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "caps.ts" as Caps
      Item {
        property Caps.Tagged picked: ({ count: 1 })
        property Caps.Tagged wrong: ({ count: "many" })
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pick.ljos:5:37: error: `wrong.count` is a number; this gives it a string [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: A base interface written after what extends it keeps the alias and the interface it names
    Given the file "shapes.ts":
      """ts
      export interface Child extends Base { size: number }
      export type Id = string
      export interface Part { n: number }
      export interface Base { id: Id; part: Part }
      """
    And the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "shapes.ts" as Shapes
      Item {
        property Shapes.Child picked: ({ id: "a", part: { n: 1 }, size: 2 })
        property Shapes.Base wrongId: ({ id: 1, part: { n: 1 } })
        property Shapes.Base wrongPart: ({ id: "a", part: { n: "one" } })
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pick.ljos:5:39: error: `wrongId.id` is a string; this gives it a number [ts-assign-type]
      Pick.ljos:6:41: error: `wrongPart.part` is `Part`; this gives it `{ n: "one" }` [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: TypeScript reads a declaration typed by the module as the checker does
    Given the file "Pick.ljos":
      """ljos
      import Ljos.Ui
      import "filter.ts" as Logic
      Item {
        property Logic.Row picked: ({ tag: "a", count: 1 })
        function keep(row: Logic.Row): void { picked = row.tag }
      }
      """
    When the files are checked with TypeScript
    Then TypeScript reports the lines:
      """
      Pick.ljos:5:47: error: Type 'string' is not assignable to type 'Row'. [TS2322]
      """

  # TypeScript gives an empty array `never[]`: it goes where an array, or
  # anything at all (QML's `var` is `unknown`), or an object type an array
  # meets is wanted, and nowhere else (TS2322). An array meets an object
  # type whose every field is a member of an array that takes the array's
  # own (`length`, `push`) or is optional; one whose fields are all
  # optional shares one of them with it (TS2559).
  Scenario: An empty array goes only where something an array meets is wanted
    Given the file "empty.ts" without its indentation:
      """ts
      export const count: number | undefined = []
      export const title: string = []
      export function first(): number { return [] }
      export let later: number | undefined
      export function clear(): void { later = [] }
      export const any: unknown = []
      export const thing: object = []
      export const some: {} = []
      export const sized: { length: number } = []
      export const none: number[] | undefined = []
      export const named: { a: number } = []
      export const weak: { a?: number } = []
      export const counted: { length: number; a: string } = []
      export const mapped: { map: number } = []
      export const indexed: { [k: number]: string } = []
      export const pushes: { push(x: number): number } = []
      export const lengthy: { length?: number; a?: string } = []
      export const textual: { toString(): string } = []
      export const either: { a: number } | number[] = []
      """
    And the file "Empty.ljos":
      """ljos
      import Ljos.Ui
      import "empty.ts" as Empty
      Item {
        property unknown seen: []
        property list<string> names: []
      }
      """
    When the files are checked
    Then the check reports:
      """
      empty.ts:1:14: error: `count` is a number or undefined; this gives it a never[] [ts-assign-type]
      empty.ts:2:14: error: `title` is a string; this gives it a never[] [ts-assign-type]
      empty.ts:3:35: error: this function returns a number; this gives it a never[] [ts-assign-type]
      empty.ts:5:33: error: `later` is a number or undefined; this gives it a never[] [ts-assign-type]
      empty.ts:11:14: error: `named` is `{ a: number }`; this gives it a never[] [ts-assign-type]
      empty.ts:12:14: error: `weak` is `{ a?: number }`; this gives it a never[] [ts-assign-type]
      empty.ts:13:14: error: `counted` is `{ length: number; a: string }`; this gives it a never[] [ts-assign-type]
      empty.ts:14:14: error: `mapped` is `{ map: number }`; this gives it a never[] [ts-assign-type]
      2 files, 8 errors, 0 warnings
      ljos: 8 errors
      """

  # A member of the empty array is held to its type where an object type
  # names it, as TypeScript holds it: a method to what it takes and gives
  # (`push` gives a number, `pop` undefined, `toString` and
  # `toLocaleString` a string), and an object type wanted of a member to
  # the members the number or function has (`{ length: {} }`, `{ push:
  # { length: number } }`, a number's `toFixed`), weak or not (TS2559).
  Scenario: An empty array's members are held to their types where an object type is wanted
    Given the file "members.ts" without its indentation:
      """ts
      export const pushing: { push(x: string): string } = []
      export const pushed: { push(x: string): number } = []
      export const arrow: { push: (x: string) => string } = []
      export const sizeless: { length: {} } = []
      export const measured: { push: { length: number } } = []
      export const titled: { push: { name: string } } = []
      export const numbered: { push: { name: number } } = []
      export const worded: { length: string } = []
      export const fixed: { length: { toFixed(): string } } = []
      export const unfixed: { length: { toFixed(): number } } = []
      export const odd: { length: { foo?: string } } = []
      export const shown: { toString(): number } = []
      export const local: { toLocaleString(): number } = []
      export const localized: { toLocaleString(): string } = []
      export const popped: { pop(): string } = []
      export const emptied: { pop(): undefined } = []
      """
    And the file "Members.ljos":
      """ljos
      import Ljos.Ui
      import "members.ts" as Members
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      members.ts:1:14: error: `pushing` is `{ push: (x: string) => string }`; this gives it a never[] [ts-assign-type]
      members.ts:3:14: error: `arrow` is `{ push: (x: string) => string }`; this gives it a never[] [ts-assign-type]
      members.ts:7:14: error: `numbered` is `{ push: { name: number } }`; this gives it a never[] [ts-assign-type]
      members.ts:8:14: error: `worded` is `{ length: string }`; this gives it a never[] [ts-assign-type]
      members.ts:10:14: error: `unfixed` is `{ length: { toFixed: () => number } }`; this gives it a never[] [ts-assign-type]
      members.ts:11:14: error: `odd` is `{ length: { foo?: string } }`; this gives it a never[] [ts-assign-type]
      members.ts:12:14: error: `shown` is `{ toString: () => number }`; this gives it a never[] [ts-assign-type]
      members.ts:13:14: error: `local` is `{ toLocaleString: () => number }`; this gives it a never[] [ts-assign-type]
      members.ts:15:14: error: `popped` is `{ pop: () => string }`; this gives it a never[] [ts-assign-type]
      2 files, 9 errors, 0 warnings
      ljos: 9 errors
      """

  # A member is held to its type however deep the object types it is
  # wanted as go, and each pair of an object type and a value is compared
  # once: `toString` meets `R0` and `R1` alike wherever they come again.
  Scenario: An empty array meets an object type nested in its members' types
    Given the file "nested.ts" without its indentation:
      """ts
      type R0 = {}
      type R1 = { toString: R0; toLocaleString: R0 }
      type R2 = { toString: R1; toLocaleString: R1 }
      type R3 = { toString: R2; toLocaleString: R2 }
      export const deep: R3 = []
      type Bad1 = { toString: { length: string }; toLocaleString: R0 }
      type Bad2 = { toString: Bad1; toLocaleString: Bad1 }
      export const bad: Bad2 = []
      """
    And the file "Nested.ljos":
      """ljos
      import Ljos.Ui
      import "nested.ts" as Nested
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      nested.ts:8:14: error: `bad` is `{ toString: { toString: { length: string }; toLocaleString: {} }; toLocaleString: { toString: { length: string }; toLocaleString: {} } }`; this gives it a never[] [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # A method of the array goes where a method is wanted by what it takes
  # and gives, and what it gives meets an object type there as the array
  # does: `slice` gives a `never[]`, whose `length` is a number.
  Scenario: An empty array's methods give what meets the object type their place wants
    Given the file "methods.ts" without its indentation:
      """ts
      export const sliced: { slice(): { length: number } } = []
      export const wrong: { slice(): { length: string } } = []
      export const arrowed: { slice: () => { length: number } } = []
      export const param: { slice(start: string): { length: number } } = []
      export const nested: { concat(): { slice(): { length: number } } } = []
      """
    And the file "Methods.ljos":
      """ljos
      import Ljos.Ui
      import "methods.ts" as Methods
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      methods.ts:2:14: error: `wrong` is `{ slice: () => { length: string } }`; this gives it a never[] [ts-assign-type]
      methods.ts:4:14: error: `param` is `{ slice: (start: string) => { length: number } }`; this gives it a never[] [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # `satisfies` holds what it is written after to its type, as a place of
  # that type would (TS1360), and leaves the value its own type.
  Scenario: A value satisfies only a type it goes into
    Given the file "satisfied.ts" without its indentation:
      """ts
      export const a = [] satisfies number
      export const b = [] satisfies number[]
      export const c = [] satisfies { length: number }
      export const d = [] satisfies { a: number }
      export const e = 1 satisfies string
      export const f = "x" satisfies string
      export const g = "x" satisfies { length: number }
      export const h = 1 satisfies number | undefined
      export const i = { a: 1 } satisfies { a: string }
      export const j = { a: 1 } satisfies { a: number }
      export const k = (() => 1) satisfies () => string
      export const l = [1] satisfies string[]
      export const m = true satisfies unknown
      """
    And the file "Satisfied.ljos":
      """ljos
      import Ljos.Ui
      import "satisfied.ts" as Satisfied
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      satisfied.ts:1:21: error: this is to satisfy a number; it is a never[] [ts-assign-type]
      satisfied.ts:4:21: error: this is to satisfy `{ a: number }`; it is a never[] [ts-assign-type]
      satisfied.ts:5:20: error: this is to satisfy a string; it is a number [ts-assign-type]
      satisfied.ts:9:27: error: this is to satisfy `{ a: string }`; its `a` is a number, not a string [ts-assign-type]
      satisfied.ts:11:25: error: this function returns a string; this gives it a number [ts-assign-type]
      satisfied.ts:12:22: error: this is to satisfy a string[]; it is a number[] [ts-assign-type]
      2 files, 6 errors, 0 warnings
      ljos: 6 errors
      """

  # A method of the array is held to what each parameter wanted past its
  # own is, and to the rest wanted, by its rest parameter, either way as
  # TypeScript holds a method's (`concat` takes arrays, `push` never),
  # and `pop` and `shift` give `undefined`, which goes into no object
  # type, not even `{}`.
  Scenario: An empty array's methods are held to their rest parameters and to what they give
    Given the file "rest.ts" without its indentation:
      """ts
      export const concatNumber: { concat(x: number): { length: number } } = []
      export const concatArray: { concat(x: never[]): { length: number } } = []
      export const concatRest: { concat(...x: number[]): { length: number } } = []
      export const pushRest: { push(...x: string[]): number } = []
      export const popped: { pop(): {} } = []
      export const joined: { join(): {} } = []
      export const shifted: { shift(): { length: number } | undefined } = []
      """
    And the file "Rest.ljos":
      """ljos
      import Ljos.Ui
      import "rest.ts" as Rest
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      rest.ts:1:14: error: `concatNumber` is `{ concat: (x: number) => { length: number } }`; this gives it a never[] [ts-assign-type]
      rest.ts:3:14: error: `concatRest` is `{ concat: (...rest: number[]) => { length: number } }`; this gives it a never[] [ts-assign-type]
      rest.ts:5:14: error: `popped` is `{ pop: () => {} }`; this gives it a never[] [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # An object type meets one wanted by its fields, each compared as a
  # value is (`"x"` has a numeric `length`), an optional one as maybe
  # `undefined`; a union does where each of its parts does. What is said
  # to satisfy a type keeps its own: `[]` stays a `never[]`.
  Scenario: A value satisfies an object type by its fields and by every part of its union
    Given the file "parts.ts" without its indentation:
      """ts
      export const nested = { a: "x" } satisfies { a: { length: number } }
      export const nestedBad = { a: "x" } satisfies { a: { length: string } }
      export function sized(x: string | number[]): void {
        x satisfies { length: number }
      }
      export function unsized(x: string | number): void {
        x satisfies { length: number }
      }
      export function optional(x: { a?: number }): void {
        x satisfies { a: number }
      }
      export function maybe(x: { a?: number }): void {
        x satisfies { a?: { toFixed(): string } }
      }
      export const kept = [] satisfies { length: number }
      export const mapped = kept.map((x: number) => x)
      export const keptArray = [] satisfies number[]
      keptArray.push(1)
      """
    And the file "Parts.ljos":
      """ljos
      import Ljos.Ui
      import "parts.ts" as Parts
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      parts.ts:2:37: error: this is to satisfy `{ a: { length: string } }`; its `a` is a string, not `{ length: string }` [ts-assign-type]
      parts.ts:7:5: error: this is to satisfy `{ length: number }`; it is a number or a string [ts-assign-type]
      parts.ts:10:5: error: this is to satisfy `{ a: number }`; it is `{ a?: number }` [ts-assign-type]
      parts.ts:18:16: error: `rest` is never; this gives it a number [ts-assign-type]
      2 files, 4 errors, 0 warnings
      ljos: 4 errors
      """

  # What satisfies is given keeps its own empty arrays however deep in
  # the literal they are (`{ a: [] }`, `[[]]`), as TypeScript types them,
  # and an array satisfies an array of object types by its elements, a
  # readonly one no mutable one.
  Scenario: What satisfies is given keeps its own empty arrays however deep they are
    Given the file "kept.ts" without its indentation:
      """ts
      export const nested = { a: [] } satisfies { a: { length: number } }
      export const nestedMapped = nested.a.map((x: number) => x)
      export const nestedArray = { a: [] } satisfies { a: number[] }
      nestedArray.a.push(1)
      export const deep = { a: { b: ([]) } } satisfies { a: { b: { length: number } } }
      export const deepMapped = deep.a.b.map((x: number) => x)
      export const inArray = [[]] satisfies { length: number }[]
      export const inArrayKept: never[][] = inArray
      export const words = ["a"] satisfies string[]
      export const wordsKept: string[] = words
      export function fixedIn(x: readonly string[][]): void {
        x satisfies { length: number }[]
      }
      export function fixedRows(x: (readonly string[])[]): void {
        x satisfies { length: number }[]
      }
      """
    And the file "Kept.ljos":
      """ljos
      import Ljos.Ui
      import "kept.ts" as Kept
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      kept.ts:4:20: error: `rest` is never; this gives it a number [ts-assign-type]
      kept.ts:12:5: error: this is to satisfy a { length: number }[]; it is a readonly string[][] [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # A field the value has may be `unknown`, which goes into no `{}`, and a
  # field it may lack goes into no required one, whatever reading it gives.
  Scenario: A value satisfies an object type only by fields it surely has, of types that go there
    Given the file "fields.ts" without its indentation:
      """ts
      export function unknownIn(x: { a: unknown }): void {
        x satisfies { a: {} }
      }
      export function stringIn(x: { a: string }): void {
        x satisfies { a: {} }
      }
      export function optionalIn(x: { a?: number }): void {
        x satisfies { a: number | undefined }
      }
      export function requiredIn(x: { a: number }): void {
        x satisfies { a?: number | undefined }
      }
      """
    And the file "Fields.ljos":
      """ljos
      import Ljos.Ui
      import "fields.ts" as Fields
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      fields.ts:2:5: error: this is to satisfy `{ a: {} }`; its `a` is an unknown value, not `{}` [ts-assign-type]
      fields.ts:8:5: error: this is to satisfy `{ a: number | undefined }`; it is `{ a?: number }` [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # A function type taking three of another, sixteen deep, is compared
  # once a pair, whether it is the same type, another that goes there, or
  # one beside a field that does not; and a message that names the field
  # does not write the functions out.
  Scenario: Function types nested deep are compared once a pair
    Given the file "chain.ts" without its indentation:
      """ts
      type F0 = () => void; type G0 = (x?: number) => void
      type F1 = (a: F0, b: F0, c: F0) => void; type G1 = (a: G0, b: G0, c: G0) => void
      type F2 = (a: F1, b: F1, c: F1) => void; type G2 = (a: G1, b: G1, c: G1) => void
      type F3 = (a: F2, b: F2, c: F2) => void; type G3 = (a: G2, b: G2, c: G2) => void
      type F4 = (a: F3, b: F3, c: F3) => void; type G4 = (a: G3, b: G3, c: G3) => void
      type F5 = (a: F4, b: F4, c: F4) => void; type G5 = (a: G4, b: G4, c: G4) => void
      type F6 = (a: F5, b: F5, c: F5) => void; type G6 = (a: G5, b: G5, c: G5) => void
      type F7 = (a: F6, b: F6, c: F6) => void; type G7 = (a: G6, b: G6, c: G6) => void
      type F8 = (a: F7, b: F7, c: F7) => void; type G8 = (a: G7, b: G7, c: G7) => void
      type F9 = (a: F8, b: F8, c: F8) => void; type G9 = (a: G8, b: G8, c: G8) => void
      type F10 = (a: F9, b: F9, c: F9) => void; type G10 = (a: G9, b: G9, c: G9) => void
      type F11 = (a: F10, b: F10, c: F10) => void; type G11 = (a: G10, b: G10, c: G10) => void
      type F12 = (a: F11, b: F11, c: F11) => void; type G12 = (a: G11, b: G11, c: G11) => void
      type F13 = (a: F12, b: F12, c: F12) => void; type G13 = (a: G12, b: G12, c: G12) => void
      type F14 = (a: F13, b: F13, c: F13) => void; type G14 = (a: G13, b: G13, c: G13) => void
      type F15 = (a: F14, b: F14, c: F14) => void; type G15 = (a: G14, b: G14, c: G14) => void
      type F16 = (a: F15, b: F15, c: F15) => void; type G16 = (a: G15, b: G15, c: G15) => void
      export function same(x: { a: F16; b: string }): void { x satisfies { a: F16; b: { length: number } } }
      export function other(x: { a: G16; b: string }): void { x satisfies { a: F16; b: { length: number } } }
      export function unsized(x: { a: G16; b: number }): void { x satisfies { a: F16; b: { length: number } } }
      export function assigned(g: G16): F16 { return g }
      export function back(f: F16): G16 { return f }
      """
    And the file "Chain.ljos":
      """ljos
      import Ljos.Ui
      import "chain.ts" as Chain
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      chain.ts:20:61: error: this is to satisfy an object; its `b` is a number, not `{ length: number }` [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # What satisfies is given keeps the literals its elements were written
  # with where literals of their kind are wanted (`"a"` given `"a"`, `true`
  # given `boolean`), and widens the rest (`1` given `number`), beside an
  # empty array it keeps a `never[]`.
  Scenario: What satisfies is given keeps wanted literals beside an empty array
    Given the file "tagged.ts" without its indentation:
      """ts
      export const tagged = [{ tag: "a", xs: [] }] satisfies { tag: "a"; xs: readonly number[] }[]
      export const counted = [{ n: 1, xs: [] }] satisfies { n: number; xs: number[] }[]
      export const flags = [{ ok: true, xs: [] }] satisfies { ok: boolean; xs: number[] }[]
      export function use(): void {
        for (const row of tagged) {
          const tag: "a" = row.tag
          row.xs.push(1)
        }
        for (const row of counted) {
          row.n = 2
        }
        for (const row of flags) {
          row.ok = false
        }
      }
      export const either = [1, []] satisfies (number | number[])[]
      either.push(2)
      export const count = { n: 1 } satisfies { n: number }
      count.n = 2
      """
    And the file "Tagged.ljos":
      """ljos
      import Ljos.Ui
      import "tagged.ts" as Tagged
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      tagged.ts:7:17: error: `rest` is never; this gives it a number [ts-assign-type]
      tagged.ts:13:5: error: `ok` is `true`; this gives it `false` [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # Either branch of a conditional is what satisfies is given, so an
  # empty array there is its own `never[]` too.
  Scenario: What satisfies is given keeps the empty arrays of either branch
    Given the file "branches.ts" without its indentation:
      """ts
      export function pick(c: boolean): number[] {
        const a = (c ? [] : []) satisfies { length: number }
        return a.map((x: number) => x)
      }
      export function one(c: boolean): void {
        const a = (c ? [] : { length: 1 }) satisfies { length: number }
        a.length
      }
      export function neither(c: boolean): void {
        (c ? [] : 1) satisfies { length: number }
      }
      """
    And the file "Branches.ljos":
      """ljos
      import Ljos.Ui
      import "branches.ts" as Branches
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      branches.ts:10:16: error: this is to satisfy `{ length: number }`; it is a never[] or a number [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # An object type naming another three times, sixteen deep, is looked
  # through once for an empty array, which is still found beside it.
  Scenario: What satisfies is given is looked through once a type for empty arrays
    Given the file "wide.ts" without its indentation:
      """ts
      type R0 = { x: number }
      type R1 = { a: R0; b: R0; c: R0 }
      type R2 = { a: R1; b: R1; c: R1 }
      type R3 = { a: R2; b: R2; c: R2 }
      type R4 = { a: R3; b: R3; c: R3 }
      type R5 = { a: R4; b: R4; c: R4 }
      type R6 = { a: R5; b: R5; c: R5 }
      type R7 = { a: R6; b: R6; c: R6 }
      type R8 = { a: R7; b: R7; c: R7 }
      type R9 = { a: R8; b: R8; c: R8 }
      type R10 = { a: R9; b: R9; c: R9 }
      type R11 = { a: R10; b: R10; c: R10 }
      type R12 = { a: R11; b: R11; c: R11 }
      type R13 = { a: R12; b: R12; c: R12 }
      type R14 = { a: R13; b: R13; c: R13 }
      type R15 = { a: R14; b: R14; c: R14 }
      type R16 = { a: R15; b: R15; c: R15 }
      export function same(x: R16): void {
        [x] satisfies R16[]
      }
      export function holding(x: R16): void {
        const rows = [{ r: x, xs: [] }] satisfies { r: R16; xs: number[] }[]
        for (const row of rows) { row.xs.push(1) }
      }
      """
    And the file "Wide.ljos":
      """ljos
      import Ljos.Ui
      import "wide.ts" as Wide
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      wide.ts:23:41: error: `rest` is never; this gives it a number [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # An array where an object type is to be satisfied is read as tsc's
  # tuple to satisfy it, a member's too, and keeps its own type, an array
  # with a `map` and a `push`; a tuple short of a field required is not.
  Scenario: What satisfies is given is read as a tuple where an object type is wanted
    Given the file "tuples.ts" without its indentation:
      """ts
      type Deep = { toString: { length: number } }
      export const empty = [] satisfies { length: number }
      export const mapped = empty.map((x: number) => x)
      export const one = [1] satisfies { 0: number }
      export const oneMapped = one.map((x: number) => x)
      export const words = ["a"] satisfies { 0: string }
      words.push("b")
      export const named = [] satisfies Deep
      export const nested = { xs: [1] } satisfies { xs: { 0: number } }
      export const firsts: number[] = nested.xs.map((x: number) => x + 1)
      export const none = [] satisfies { 0: number }
      export const two = [1, 2] satisfies { 0: number; 2: number }
      export const fixed = [1] as const satisfies { 0: 1 }
      """
    And the file "Tuples.ljos":
      """ljos
      import Ljos.Ui
      import "tuples.ts" as Tuples
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      tuples.ts:11:24: error: this is to satisfy `{ 0: number }`; it is a never[] [ts-assign-type]
      tuples.ts:12:27: error: this is to satisfy `{ 0: number; 2: number }`; it is a number[] [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # tsc 7.0.2 refuses `xs` on lines 2, 3 and 5 (TS2741: property '0' is
  # missing in type 'number[]'), and nothing else.
  Scenario: Only an array satisfies is given that is read as a tuple satisfies the object type it fits
    Given the file "tuples.ts" without its indentation:
      """ts
      declare const xs: number[]
      export const both = [[1], xs] satisfies Array<{ 0: number }>
      export const first = [xs, [1]] satisfies Array<{ 0: number }>
      export const pairs = [[1], [2]] satisfies Array<{ 0: number }>
      export const either = (xs.length > 0 ? [1] : xs) satisfies { 0: number }
      export const lengths = pairs.map((pair) => pair.length)
      export const empties = [[], [1]] satisfies { 0?: number[]; 1?: number[] }
      """
    And the file "Tuples.ljos":
      """ljos
      import Ljos.Ui
      import "tuples.ts" as Tuples
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      tuples.ts:2:31: error: this is to satisfy a { 0: number }[]; it is a number[][] [ts-assign-type]
      tuples.ts:3:32: error: this is to satisfy a { 0: number }[]; it is a number[][] [ts-assign-type]
      tuples.ts:5:50: error: this is to satisfy `{ 0: number }`; it is a number[] [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # tsc 7.0.2 refuses lines 2 and 3 (TS2322) and 6 (TS1360), and nothing
  # else: `map` is generic, its `U` what the callback gives.
  Scenario: An array's methods go into an object type as the generic functions they are as values
    Given the file "methods.ts" without its indentation:
      """ts
      export const mapped: { map: (f: (x: number) => string) => string[] } = [1, 2]
      export const wrong: { map: (f: (x: string) => string) => string[] } = [1, 2]
      export const gives: { map: (f: (x: number) => string) => number[] } = [1, 2]
      export const kept: { filter: (f: (x: number) => boolean) => number[] } = [1, 2]
      export const sums: { reduce: (f: (a: number, b: number) => number) => number } = [1, 2]
      export const said = [1, 2] satisfies { map: (f: (x: number) => string) => number[] }
      export const fine = [1, 2] satisfies { map: (f: (x: number) => string) => string[] }
      """
    And the file "Methods.ljos":
      """ljos
      import Ljos.Ui
      import "methods.ts" as Methods
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      methods.ts:2:14: error: `wrong` is `{ map: (f: (x: string) => string) => string[] }`; this gives it a number[] [ts-assign-type]
      methods.ts:3:14: error: `gives` is `{ map: (f: (x: number) => string) => number[] }`; this gives it a number[] [ts-assign-type]
      methods.ts:6:28: error: this is to satisfy `{ map: (f: (x: number) => string) => number[] }`; it is a number[] [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # tsc 7.0.2 refuses lines 8 (TS2345), 9 to 12, 15, 17, 19 and 24
  # (TS2322), 14 (TS2741) and 25 (TS2559), and nothing else: an array goes
  # into an object type by its members wherever one is wanted, an
  # argument's, a field's, an element's or a return's as an assignment's
  # (lines 7 to 12), each method held to what it takes and gives (lines 15
  # to 17), `toString` and `at` as well (line 13). What a method gives goes
  # in by its members too (lines 18 and 19), a function by its `length`,
  # `name` and `toString` (lines 23 to 25), and a predicate may give
  # anything, as lib's `=> unknown` (lines 20 to 22).
  Scenario: An array goes into an object type by its members in a call, a field, an element and a return
    Given the file "members.ts" without its indentation:
      """ts
      type Push = { push(x: number): number }
      type Named = { toString(): string; at(i: number): number | undefined }
      export const words: string[] = ["a"]
      export const xs: number[] = [1]
      export const kept: readonly number[] = [1]
      function pushes(o: Push): void { o.push(1) }
      pushes(xs)
      pushes(words)
      export const held: { p: Push } = { p: words }
      export const each: Push[] = [xs, words]
      export function made(): Push { return words }
      export const later: () => Push = () => words
      export const named: { p: Named } = { p: xs }
      export const none: { p: Push } = { p: kept }
      export const joined: { p: { concat(x: string): number[] } } = { p: xs }
      export const maps: Array<{ map: (f: (x: number) => string) => string[] }> = [xs]
      export const wrong: Array<{ map: (f: (x: string) => string) => string[] }> = [xs]
      export const sliced: Array<{ slice(): { push: { length: number } } }> = [xs]
      export const badly: Array<{ slice(): { push: { length: string } } }> = [xs]
      export const tests: Array<{ every(f: (x: number) => number): boolean }> = [xs]
      export const found: number | undefined = xs.find((x) => x)
      export const some: boolean = xs.some(() => "a")
      export const counted: Array<{ length: number; name: string; toString(): string; call: unknown }> = [pushes]
      export const misnamed: Array<{ name: number }> = [pushes]
      export const weak: Array<{ size?: number }> = [pushes]
      """
    And the file "Members.ljos":
      """ljos
      import Ljos.Ui
      import "members.ts" as Members
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      members.ts:8:8: error: `o` is `{ push: (x: number) => number }`; this gives it a string[] [ts-assign-type]
      members.ts:9:14: error: `held.p` is `{ push: (x: number) => number }`; this gives it a string[] [ts-assign-type]
      members.ts:10:14: error: `each` is a { push: (x: number) => number }[]; this gives it a (string[] | number[])[] [ts-assign-type]
      members.ts:11:32: error: this function returns `{ push: (x: number) => number }`; this gives it a string[] [ts-assign-type]
      members.ts:12:14: error: `later` is `() => { push: (x: number) => number }`; this gives it `() => string[]` [ts-assign-type]
      members.ts:12:40: error: this function returns `{ push: (x: number) => number }`; this gives it a string[] [ts-assign-type]
      members.ts:14:14: error: `none.p` is `{ push: (x: number) => number }`; this gives it a readonly number[] [ts-assign-type]
      members.ts:15:14: error: `joined.p` is `{ concat: (x: string) => number[] }`; this gives it a number[] [ts-assign-type]
      members.ts:17:14: error: `wrong` is a { map: (f: (x: string) => string) => string[] }[]; this gives it a number[][] [ts-assign-type]
      members.ts:19:14: error: `badly` is a { slice: () => { push: { length: string } } }[]; this gives it a number[][] [ts-assign-type]
      members.ts:24:14: error: `misnamed` is a { name: number }[]; this gives it a ((o: { push: (x: number) => number }) => void)[] [ts-assign-type]
      members.ts:25:14: error: `weak` is a { size?: number }[]; this gives it a ((o: { push: (x: number) => number }) => void)[] [ts-assign-type]
      2 files, 12 errors, 0 warnings
      ljos: 12 errors
      """

  Scenario: An object goes where a union of records is wanted by the literal that tells them apart
    Given the file "feed.ts" without its indentation:
      """ts
      export type Feed = { status: "pending" } | { status: "done"; titles: readonly string[] }
      export const waiting: Feed = { status: "pending" }
      export const latest: Feed = { status: "done", titles: [] }
      export const odd: Feed = { status: "done" }
      """
    And the file "Feed.ljos":
      """ljos
      import Ljos.Ui
      import "feed.ts" as Feed
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      feed.ts:4:14: error: `odd` is `{ status: "pending" }` or `{ status: "done"; titles: readonly string[] }`; this gives it `{ status: "done" }` [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # The global `Promise` and its statics, as ES2024 defines them and TypeScript's lib types them.
  Scenario: A module awaits what Promise's statics make
    Given the file "later.ts":
      """ts
      export async function total(): Promise<number> {
        const one = await Promise.resolve(1)
        const parts: readonly Promise<number>[] = [Promise.resolve(2), Promise.resolve(3)]
        const both = await Promise.all(parts)
        const pair = await Promise.all([Promise.resolve(4), Promise.resolve(5)])
        return one + both.reduce((sum, n) => sum + n, 0) + pair.length
      }
      """
    And the QML:
      """ljos
      import Ljos.Ui
      import "later.ts" as Later
      Item {
        objectName: "root"
        property real shown: 0
        function load() { Later.total().then((n) => { shown = n }) }
      }
      """
    When the method "load" of "root" is called
    And 10 milliseconds pass
    Then the property "shown" of "root" is 8

  Scenario: The checker types each of Promise's statics
    Given the file "later.ts":
      """ts
      const parts: readonly Promise<number>[] = [Promise.resolve(2), Promise.resolve(3)]
      export async function settle(): Promise<string> {
        const one: number = await Promise.resolve(1)
        await Promise.resolve()
        const all: number[] = await Promise.all(parts)
        const [a, b] = await Promise.all([Promise.resolve(1), Promise.resolve("b")])
        const results: PromiseSettledResult<number>[] = await Promise.allSettled(parts)
        const kept: number = results.filter((r) => r.status === "fulfilled").length
        const fastest: number = await Promise.race(parts)
        const first: number = await Promise.any(parts)
        const failed: Promise<number> = Promise.reject(new Error("no"))
        const { promise, resolve, reject } = Promise.withResolvers<string>()
        resolve(`${one + all.length + kept + fastest + first}`)
        reject(new Error("late"))
        await failed.catch(() => 0)
        const done: PromiseWithResolvers<void> = Promise.withResolvers()
        done.resolve()
        const state: Promise<"idle" | "busy"> = Promise.resolve("idle")
        return `${await promise} ${a} ${b} ${await state}`
      }
      """
    And the file "Later.ljos":
      """ljos
      import Ljos.Ui
      import "later.ts" as Later
      Item {
        function load(): void { Later.settle() }
      }
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """

  Scenario: The checker takes Promise's written type arguments and result records
    Given the file "later.ts":
      """ts
      const parts: readonly Promise<number>[] = [Promise.resolve(2), Promise.resolve(3)]
      export async function count(): Promise<number> {
        const written: number[] = await Promise.all<number[]>([1, 2])
        const list: Promise<number>[] = [Promise.resolve(1)]
        const each: number[] = await Promise.all<Promise<number>[]>(list)
        const items: number[] = await Promise.all<number>(parts)
        const ok: PromiseFulfilledResult<number> = { status: "fulfilled", value: 1 }
        const no: PromiseRejectedResult = { status: "rejected", reason: new Error("no") }
        const both: PromiseSettledResult<number>[] = [ok, no]
        return ok.value + written.length + each.length + items.length + both.length
      }
      """
    And the file "Later.ljos":
      """ljos
      import Ljos.Ui
      import "later.ts" as Later
      Item {
        function load(): void { Later.count() }
      }
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """

  Scenario: What Promise's statics take and give is checked
    Given the file "later.ts":
      """ts
      const parts: readonly Promise<number>[] = [Promise.resolve(2), Promise.resolve(3)]
      export async function wrong(): Promise<void> {
        const text: string = await Promise.resolve(1)
        const all: string[] = await Promise.all(parts)
        const first: string = await Promise.race(parts)
        const { resolve } = Promise.withResolvers<number>()
        resolve("one")
        await Promise.all(parts, parts)
        await Promise.all(3)
        await Promise.resolve<number>()
        await Promise.resolve<number, string>(1)
        const list: string[] = await Promise.all<number[]>([1, 2])
        await Promise.all<number[]>(["a"])
        const ok: PromiseFulfilledResult<number> = { status: "fulfilled", value: "one" }
        const no: PromiseRejectedResult = { status: "fulfilled", reason: 1 }
        const shown: string = ok.value
      }
      """
    And the file "Later.ljos":
      """ljos
      import Ljos.Ui
      import "later.ts" as Later
      Item {
        function load(): void { Later.wrong() }
      }
      """
    When the files are checked
    Then the check reports:
      """
      later.ts:3:15: error: `text` is a string; this gives it a number [ts-assign-type]
      later.ts:4:15: error: `all` is a string[]; this gives it a number[] [ts-assign-type]
      later.ts:5:15: error: `first` is a string; this gives it a number [ts-assign-type]
      later.ts:7:17: error: `value` is a number or a Promise<number>; this gives it a string [ts-assign-type]
      later.ts:8:15: error: this call takes 1 arguments, and is given 2 [ts-assign-type]
      later.ts:9:27: error: `Promise.all` takes an array of promises or values; this gives it a number [ts-assign-type]
      later.ts:10:15: error: this call needs 1 arguments, and is given 0 [ts-assign-type]
      later.ts:11:30: error: this call takes 1 type argument, and is given 2 [ts-assign-type]
      later.ts:12:15: error: `list` is a string[]; this gives it a number[] [ts-assign-type]
      later.ts:13:37: error: `values` is a number[]; this gives it a string[] [ts-assign-type]
      later.ts:14:15: error: `ok.value` is a number; this gives it a string [ts-assign-type]
      later.ts:15:15: error: `no.status` is `"rejected"`; this gives it `"fulfilled"` [ts-assign-type]
      later.ts:16:15: error: `shown` is a string; this gives it a number [ts-assign-type]
      2 files, 13 errors, 0 warnings
      ljos: 13 errors
      """

  # Checked against TypeScript 5.9 and 7: lib `esnext.promise` holds only `Promise.try`, and
  # `withResolvers` is `es2024.promise`'s.
  Scenario: TypeScript reads Promise's ES2024 statics as the checker does
    Given the file "later.ts":
      """ts
      export async function settle(): Promise<number> {
        const { promise, resolve } = Promise.withResolvers<number>()
        resolve(1)
        return await promise
      }
      """
    And the file "Later.ljos":
      """ljos
      import Ljos.Ui
      import "later.ts" as Later
      Item {
        function load(): void { Later.settle() }
      }
      """
    When the files are checked with TypeScript
    Then TypeScript reports nothing

  Scenario: Promise's statics are given what tsc infers their type argument from
    Given the file "later.ts":
      """ts
      const idle: "idle" = "idle"
      export async function picked(): Promise<number> {
        const kept = Promise.resolve(idle)
        const state: Promise<"idle"> = kept
        const nested: number[][] = await Promise.all<number[]>([[1, 2]])
        const flat: number[] = await Promise.all<number[]>([1, 2])
        const letters: string[] = await Promise.all<string>("abc")
        const none: never[] = await Promise.all([])
        const settled: PromiseSettledResult<number>[] = await Promise.allSettled([])
        const fastest: number = await Promise.race([])
        const first: number = await Promise.any([])
        return (await state).length + nested.length + flat.length + letters.length + none.length + settled.length + fastest + first
      }
      """
    And the file "Later.ljos":
      """ljos
      import Ljos.Ui
      import "later.ts" as Later
      Item {
        function load(): void { Later.picked() }
      }
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """

  # Checked against TypeScript 7: it reports the same two lines. A literal checked with `satisfies`
  # is still written in place, so it widens; `[] as const` is the empty tuple each combiner takes;
  # an array of arrays, `[]` among them, goes by lib's iterable overload, since `[]` is no number.
  Scenario: Promise's statics infer through satisfies, a const empty array and arrays of arrays
    Given the file "later.ts":
      """ts
      const idle: "idle" = "idle"
      export async function picked(): Promise<number> {
        const kept: Promise<"idle"> = Promise.resolve(idle)
        const said = Promise.resolve("idle" satisfies string)
        const wide: Promise<"idle"> = said
        let mode = "idle" satisfies string
        mode = "busy"
        const none: never[] = await Promise.all([] as const)
        const settled: PromiseSettledResult<number>[] = await Promise.allSettled([] as const)
        const fastest: number = await Promise.race([] as const)
        const first: number = await Promise.any([] as const)
        const empty: number[][] = await Promise.all<number[]>([[]])
        const ragged: number[][] = await Promise.all<number[]>([[1, 2], []])
        const flat: number[] = await Promise.all<number[]>([1, 2])
        const results: PromiseSettledResult<number[]>[] = await Promise.allSettled<number[]>([[1, 2], []])
        const quick: number[] = await Promise.race<number[]>([[1, 2], []])
        const any: number[] = await Promise.any<number[]>([[]])
        const narrow: number[] = await Promise.all<number[]>([[]])
        return (await kept).length + (await wide).length + mode.length + none.length + settled.length + fastest + first + empty.length + ragged.length + flat.length + results.length + quick.length + any.length + narrow.length
      }
      """
    And the file "Later.ljos":
      """ljos
      import Ljos.Ui
      import "later.ts" as Later
      Item {
        function load(): void { Later.picked() }
      }
      """
    When the files are checked
    Then the check reports:
      """
      later.ts:5:15: error: `wide` is a Promise<"idle">; this gives it a Promise<string> [ts-assign-type]
      later.ts:18:15: error: `narrow` is a number[]; this gives it a number[][] [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: A class called without new, and what Promise's statics are not given, is reported
    Given the file "later.ts":
      """ts
      export async function wrong(): Promise<void> {
        const made = Promise((resolve: (n: number) => void) => resolve(1))
        const table = Map()
        const head = Headers()
        const fresh = Promise.resolve("idle")
        const narrow: Promise<"idle"> = fresh
        await Promise.all<number>("123")
      }
      """
    And the file "Later.ljos":
      """ljos
      import Ljos.Ui
      import "later.ts" as Later
      Item {
        function load(): void { Later.wrong() }
      }
      """
    When the files are checked
    Then the check reports:
      """
      later.ts:2:22: error: `Promise` is a class: make one with `new Promise<T>(executor)` [ts-assign-type]
      later.ts:3:23: error: `Map` is a class: make one with `new Map<K, V>()` [ts-assign-type]
      later.ts:4:22: error: `Headers` is a class: make one with `new Headers(…)` [ts-assign-type]
      later.ts:6:15: error: `narrow` is a Promise<"idle">; this gives it a Promise<string> [ts-assign-type]
      later.ts:7:35: error: `values` is a readonly (number | Promise<number>)[]; this gives it a string [ts-assign-type]
      2 files, 5 errors, 0 warnings
      ljos: 5 errors
      """

  # TypeScript gives an array literal's elements, where a union is wanted,
  # the union of the element types of the union's arrays: an empty array
  # one level down is then typed, and `mixed` still has to be one of them.
  Scenario: An array where a union of arrays is wanted gives its elements the arrays' element type
    Given the file "grid.ts" without its indentation:
      """ts
      export const rows: number[][] | undefined = [[]]
      export const kept: readonly (readonly number[])[] | undefined = [[]]
      export const either: number[][] | string[][] = [[]]
      export const some: ReadonlyArray<number[]> | string = [[1], []]
      export const mixed: number[] | string[] = [1, "a"]
      """
    And the file "Grid.ljos":
      """ljos
      import Ljos.Ui
      import "grid.ts" as Grid
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      grid.ts:5:14: error: `mixed` is a number[] or a string[]; this gives it a (number | string)[] [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # TypeScript types an array of only empty arrays, `[]` or `[[]]`, as
  # `never[]` or `never[][]`, which goes into any array at least as deep:
  # beside a typed array it does not choose among a wanted union's arrays,
  # wherever it stands and however deep. What holds a number and a string
  # is still none of them, and an empty array nested deeper than the array
  # wants goes into none of them, whatever its neighbours choose.
  Scenario: An empty array beside a typed one goes into the union's array that takes the typed one
    Given the file "grid.ts" without its indentation:
      """ts
      export const g: number[][] | string[][] = [[], ["a"]]
      export const after: number[][] | string[][] = [["a"], []]
      export const parens: number[][] | string[][] = [([]), ["a"]]
      export const deep: number[][][] | string[][][] = [[[]], [["a"]]]
      export const inner: number[][][] | string[][][] = [[[], ["a"]], []]
      export const kept: readonly (readonly number[])[] | readonly (readonly string[])[] = [[], ["a"]]
      export const loose: unknown[][] | string[][] = [[], [1]]
      export const both: number[][] | string[][] = [[], [], ["a"]]
      export const mixed: number[][] | string[][] = [[], [1], ["a"]]
      export const deeper: number[][] | number[][][] = [[], [[1]]]
      export const tooDeep: number[][] | number[][][] = [[], [[[]]]]
      export const tooDeepFirst: number[][] | number[][][] = [[[[]]], []]
      export const emptiesTooDeep: number[][] | string[][] = [[], [[]]]
      export const nested: number[][][] = [[[]], [], [[1]]]
      export const keptTooDeep: readonly (readonly number[])[] | readonly (readonly number[][])[] = [[], [[[]]]]
      export const single: number[][] = [[[]]]
      """
    And the file "Grid.ljos":
      """ljos
      import Ljos.Ui
      import "grid.ts" as Grid
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      grid.ts:9:14: error: `mixed` is a number[][] or a string[][]; this gives it a (number[] | string[])[] [ts-assign-type]
      grid.ts:11:14: error: `tooDeep` is a number[][] or a number[][][]; this gives it a (number[] | never[][][])[] [ts-assign-type]
      grid.ts:12:14: error: `tooDeepFirst` is a number[][] or a number[][][]; this gives it a (number[] | never[][][])[] [ts-assign-type]
      grid.ts:13:14: error: `emptiesTooDeep` is a number[][] or a string[][]; this gives it a (number[] | never[][])[] [ts-assign-type]
      grid.ts:15:14: error: `keptTooDeep` is a readonly (readonly number[])[] or a readonly (readonly number[][])[]; this gives it a (readonly number[] | never[][][])[] [ts-assign-type]
      grid.ts:16:14: error: `single` is a number[][]; this gives it a never[][][] [ts-assign-type]
      2 files, 6 errors, 0 warnings
      ljos: 6 errors
      """
