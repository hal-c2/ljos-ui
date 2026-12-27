# Sources:
#   docs/DIALECT.md §4.4 (the declarations are generated from the table of types the checker reads)
#   https://www.typescriptlang.org/docs/handbook/declaration-files/introduction.html
#   https://www.typescriptlang.org/tsconfig/#strict
# `Ljos.Ui`, its declarations and its checker are Ljós's own: Qt has nothing to compare them with.
# A scenario that needs TypeScript passes when the machine has none and the check says it skipped it
# (`SKIPPED: no tsc`), except on CI (`CI` set), where it fails: `deno` on the PATH, or the program
# `LJOS_TSC` names, is TypeScript.
# A reported column counts the characters of the line as it is in the file, and a file given here is
# written with the eight spaces it is indented by: the first visible column is 9. One given
# "without its indentation" starts at its first column, as a file outside a scenario does.

@ljos-only @headless
Feature: Ljós's API as TypeScript declarations, and its scripts checked by TypeScript
  The scripts of a file in Ljós's API are TypeScript, and the types they
  read and write are declared for TypeScript from the same table the
  checker reads: a renamed member is renamed in both. A file TypeScript
  accepts is one the checker accepts, so TypeScript is the checker's
  oracle, and `ljos check --tsc` asks both.

  Rule: The declarations are the table's

    Scenario: A member Ljós's API renamed is declared by its new name only
      When the declarations of Ljós's API are written
      Then the declarations have the line "interface Rectangle extends Item {"
      And the declaration of "Rectangle" has the member "fill: string;"
      And the declaration of "Rectangle" has no member "color"

    Scenario: A readonly property is declared readonly and an enum as an enum
      When the declarations of Ljós's API are written
      Then the declaration of "PointerArea" has the member "readonly pressed: boolean;"
      And the declaration of "Text" has the member "align: Text.HAlignment;"
      And the declarations have the line "const AlignLeft: Text.HAlignment;"

    # A namespace's values are declarations, and a strict script may not declare
    # `arguments`: the singleton's type is a class too, with no constructor, whose statics
    # are the names its namespace cannot hold.
    @no-qt-table
    Scenario: A member named as a word a strict script cannot declare is a static of its type
      When the declarations of Ljós's API are written
      Then the declarations have the line "declare class Application {"
      And the declarations have the line "static arguments: readonly unknown[];"

    # Qt's table gives `Application` its `arguments` through the type it inherits, as a
    # readonly list of strings: a member a singleton inherits is read through its name too.
    @qt-table
    Scenario: A member a singleton inherits named as a word a strict script cannot declare is a static of its type
      When the declarations of Ljós's API are written
      Then the declarations have the line "declare class Application {"
      And the declarations have the line "static readonly arguments: readonly string[];"

  Rule: TypeScript reads a file in Ljós's API as the checker does

    Scenario: A script that keeps to the subset is accepted by TypeScript
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          property bool full: level >= 1
          function fill(by: real) { if (full === false) { level = level + by } }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    Scenario: TypeScript's error is reported where it is in the QML file
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          function reset() { level = "0" }
        }
        """
      When the files are checked with TypeScript
      Then the check reports the lines:
        """
        Gauge.ljos:4:30: error: `level` is a real; this gives it a string [ts-assign-type]
        """
      And TypeScript reports the lines:
        """
        Gauge.ljos:4:30: error: Type 'string' is not assignable to type 'number'. [TS2322]
        """

    # What a handler is handed goes by the class its signal names, beside Ljós's table and
    # Qt's alike.
    Scenario: A handler is given the types of its signal's arguments
      Given the file "Pad.ljos":
        """ljos
        import Ljos.Ui
        PointerArea {
          property string said: ""
          onClicked: mouse => { said = mouse }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports the lines:
        """
        Pad.ljos:4:33: error: Type 'MouseEvent' is not assignable to type 'string'. [TS2322]
        """

    # `closing` is `Window`'s own in Ljós's table, and in Qt's a signal of the type it is built on.
    Scenario: A window's closing handler is given the event it can refuse the close through
      Given the file "Pad.ljos":
        """ljos
        import Ljos.Ui
        Window {
          property string said: ""
          onClosing: close => { said = close; close.accepted = 1 }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Pad.ljos:4:33: error: Type 'CloseEvent' is not assignable to type 'string'. [TS2322]
        Pad.ljos:4:47: error: Type 'number' is not assignable to type 'boolean'. [TS2322]
        """

    # A `PointerArea` has a property `pressed` beside the signal: the handler is the signal's.
    Scenario: A handler written through a property is given the types of its signal's arguments
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property real at: 0
          property PointerArea area: PointerArea { Accessible.name: "Dial" }
          area.onPressed: (event) => { root.at = event.x + event.nope }
          area.onClicked: (event) => { event.accepted = false; event.x = "no" }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Gauge.ljos:6:66: error: Property 'nope' does not exist on type 'MouseEvent'. [TS2339]
        Gauge.ljos:7:70: error: Cannot assign to 'x' because it is a read-only property. [TS2540]
        """

    # What a component declares is read in the file it is in, up the chain of components it
    # is built on: Dial's signal, Knob's under it, a property's change.
    Scenario: A handler is given the types a component of the project declares its signal with
      Given the file "Knob.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          signal pushed(by: real, how: string)
        }
        """
      And the file "Dial.ljos":
        """ljos
        import Ljos.Ui
        Knob {
          property Knob inner: Knob { }
          signal turned(by: real)
        }
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          id: root
          property real at: 0
          property string word: ""
          property Dial dial: Dial { }
          property alias knob: other.inner
          Dial { onTurned: (by) => { root.at = by } }
          Dial { onPushed: (by, how) => { root.at = by; root.word = how } }
          Dial { onLevelChanged: () => { root.at = 1 } }
          Dial { inner.onPushed: (by, how) => { root.at = by; root.word = how } }
          Dial { id: other; onTurned: { root.at = by } }
          dial.onTurned: (by) => { root.at = by }
          dial.onPushed: (by, how) => { root.at = by; root.word = how }
          dial.onLevelChanged: () => { root.at = 1 }
          dial.inner.onPushed: (by, how) => { root.at = by; root.word = how }
          knob.onPushed: (by, how) => { root.at = by; root.word = how }
          Connections { target: other; onTurned: (by) => { root.at = by } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        3 files, 0 errors, 0 warnings
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    Scenario: A handler that takes a component's signal for another type is refused
      Given the file "Knob.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          signal pushed(by: real, how: string)
        }
        """
      And the file "Dial.ljos":
        """ljos
        import Ljos.Ui
        Knob {
          property Knob inner: Knob { }
          signal turned(by: real)
        }
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          id: root
          property string word: ""
          property Dial dial: Dial { }
          property alias knob: other.inner
          Dial { onTurned: (by) => { root.word = by } }
          Dial { onPushed: (by) => { root.word = by } }
          Dial { inner.onPushed: (by) => { root.word = by } }
          Dial { id: other; onTurned: { root.word = by } }
          dial.onTurned: (by) => { root.word = by }
          dial.inner.onPushed: (by) => { root.word = by }
          knob.onPushed: (by) => { root.word = by }
          Connections { target: other; onTurned: (by) => { root.word = by } }
        }
        """
      When the files are checked with TypeScript
      Then the check reports the lines:
        """
        Gauge.ljos:8:38: error: `word` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:9:38: error: `word` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:10:44: error: `word` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:11:41: error: `word` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:12:36: error: `word` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:13:42: error: `word` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:14:36: error: `word` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:15:60: error: `word` is a string; this gives it a number [ts-assign-type]
        """
      And TypeScript reports only the lines:
        """
        Gauge.ljos:8:38: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Gauge.ljos:9:38: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Gauge.ljos:10:44: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Gauge.ljos:11:41: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Gauge.ljos:12:36: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Gauge.ljos:13:42: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Gauge.ljos:14:36: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Gauge.ljos:15:60: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    # The file that handles the signal need not know the types itself: `Rows` is List's, and
    # its `Row` goes before Ljos.Layout's.
    Scenario: A component's signal has the types its own file names
      Given the file "tsconfig.json":
        """json
        { "extends": "./.ljos/tsconfig.base.json" }
        """
      And the file "rows.lts":
        """ts
        export type Row = { name: string; size: number };
        """
      And the file "Knob.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          signal pushed(by: real, how: string)
        }
        """
      And the file "List.ljos":
        """ljos
        import Ljos.Ui
        import * as Rows from "./rows.lts"
        import { type Row } from "./rows.lts"
        Item {
          signal picked(row: Rows.Row)
          signal named(row: Row)
          signal aligned(to: Text.HAlignment)
          signal many(names: list<string>, by: Item, knob: Knob)
        }
        """
      And the file "Use.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property real at: 0
          property string word: ""
          Text { id: label }
          List { onPicked: (row) => { root.word = row.name } }
          List { onNamed: (row) => { root.at = row.size } }
          List { onAligned: (to) => { label.align = to } }
          List { onMany: (names, by, knob) => { root.word = names[0] ?? ""; root.at = by.width + knob.level } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        4 files, 0 errors, 0 warnings
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    Scenario: What a component's signal hands over is held to the types its own file names
      Given the file "rows.lts":
        """ts
        export type Row = { name: string; size: number };
        """
      And the file "Knob.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          signal pushed(by: real, how: string)
        }
        """
      And the file "List.ljos":
        """ljos
        import Ljos.Ui
        import * as Rows from "./rows.lts"
        import { type Row } from "./rows.lts"
        Item {
          signal picked(row: Rows.Row)
          signal named(row: Row)
          signal aligned(to: Text.HAlignment)
          signal many(names: list<string>, by: Item, knob: Knob)
        }
        """
      And the file "Use.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property string word: ""
          List { onPicked: (row) => { root.word = row.size } }
          List { onNamed: (row) => { root.word = row.nope } }
          List { onMany: (names, by, knob) => { root.word = names; root.word = knob.level } }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Use.ljos:5:39: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Use.ljos:6:54: error: Property 'nope' does not exist on type 'Row'. [TS2339]
        Use.ljos:7:49: error: Type 'readonly string[]' is not assignable to type 'string'. [TS2322]
        Use.ljos:7:68: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    Scenario: A component's own enum is a number to who handles its signal
      Given the file "Dial.ljos":
        """ljos
        import Ljos.Ui
        Item {
          enum Mode { Off, On }
          signal switched(mode: Dial.Mode)
        }
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property int last: 0
          property string word: ""
          Dial { onSwitched: (mode) => { root.last = mode } }
          Dial { onSwitched: (mode) => { root.word = mode } }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Gauge.ljos:7:42: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    Scenario: A component's signal and function are called with the types they declare
      Given the file "Dial.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          signal turned(by: real)
          function reset(to: real): string { level = to; return "done" }
        }
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property string word: ""
          Dial { id: dial }
          function press(): void { dial.turned(1); root.word = dial.reset(2) }
          function wrong(): void { dial.turned("x"); dial.reset("x"); root.word = dial.level }
        }
        """
      When the files are checked with TypeScript
      Then the check reports the lines:
        """
        Gauge.ljos:7:48: error: `by` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:7:65: error: `to` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:7:71: error: `word` is a string; this gives it a number [ts-assign-type]
        """
      And TypeScript reports only the lines:
        """
        Gauge.ljos:7:48: error: Argument of type 'string' is not assignable to parameter of type 'number'. [TS2345]
        Gauge.ljos:7:65: error: Argument of type 'string' is not assignable to parameter of type 'number'. [TS2345]
        Gauge.ljos:7:71: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    # `Text.HAlignment` and `Gauge.Mode` are Dial's own `rows.ts`, though a type in scope has an enum
    # of each name: they were read as the enums where Dial is used, and as the records in Dial.
    Scenario: A component's script types are not taken for the enums of their names
      Given the file "rows.ts":
        """ts
        export type HAlignment = { label: string }
        export type Mode = { level: number }
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item { enum Mode { Off, On } }
        """
      And the file "Dial.ljos":
        """ljos
        import Ljos.Ui
        import * as Text from "./rows.ts"
        import * as Gauge from "./rows.ts"
        Item {
          signal picked(value: Text.HAlignment, mode: Gauge.Mode)
          function take(value: Text.HAlignment): string { return value.label }
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import * as Rows from "./rows.ts"
        Item {
          id: root
          property string word: ""
          function first(): Rows.Mode { return { level: 1 } }
          Dial { id: dial; onPicked: (value, mode) => { root.word = value.label; root.word = mode.level } }
          function press(): void { dial.picked({ label: "a" }, first()); root.word = dial.take({ label: "a" }) }
          function wrong(): void { dial.take({ label: 1 }) }
        }
        """
      When the files are checked with TypeScript
      Then the check reports the lines:
        """
        Main.ljos:7:82: error: `word` is a string; this gives it a number [ts-assign-type]
        Main.ljos:9:48: error: `value.label` is a string; this gives it a number [ts-assign-type]
        """
      And TypeScript reports only the lines:
        """
        Main.ljos:7:82: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Main.ljos:9:48: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    # TypeScript refuses a list of parameters that says `class` or one name twice. What `ljos check`
    # writes for it says neither, whatever the component calls its own.
    Scenario: A component's parameters may have any names for TypeScript
      Given the file "Log.ljos":
        """ljos
        import Ljos.Ui
        Item {
          signal odd(arg1: int, class: int)
          signal twice(a: int, a: string)
          function write(rest: string, ...more: number[]): void { console.log(rest, more) }
          function pick({ a }: { a: number }, arg0: number): number { return a + arg0 }
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Log { id: log }
          function good(): void { log.odd(1, 2); log.twice(1, "x"); log.write("x", 1, 2); log.pick({ a: 1 }, 2) }
          function wrong(): void { log.write("x", "y"); log.odd(1, "x") }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Main.ljos:5:51: error: Argument of type 'string' is not assignable to parameter of type 'number'. [TS2345]
        Main.ljos:5:68: error: Argument of type 'string' is not assignable to parameter of type 'number'. [TS2345]
        """

    # Dial is not given to TypeScript itself, so what is wrong with its signal is seen only where
    # Dial is used. It was said nowhere.
    Scenario: What TypeScript says of a component it is not given is said once, in the component's file
      Given the file "rows.ts":
        """ts
        export type Box<T> = { item: T }
        """
      And the file "Dial.ljos":
        """ljos
        pragma Scripts: JavaScript; import Ljos.Ui
        import * as Rows from "./rows.ts"
        Item {
          signal picked(value: Rows.Box)
        }
        """
      And the file "Panel.ljos":
        """ljos
        import Ljos.Ui
        Item { Dial { } }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item { Panel { } Dial { } }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Dial.ljos:1:1: error: Generic type 'Box' requires 1 type argument(s). [TS2314]
        """

    Scenario: What TypeScript says of a component in its own file is not said again
      Given the file "rows.ts":
        """ts
        export type Box<T> = { item: T }
        """
      And the file "Dial.ljos":
        """ljos
        import Ljos.Ui
        import * as Rows from "./rows.ts"
        Item {
          signal picked(value: Rows.Box)
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item { Dial { } }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Dial.ljos:4:11: error: Generic type 'Box' requires 1 type argument(s). [TS2314]
        """

    # What a file reads of a type is typed whichever module it imports it from, not only as the
    # prelude's: the members of a control, a model and a singleton were `unknown`.
    Scenario: The types of every module a file imports have their members for TypeScript
      Given the file "Gauge.ljos":
        """ljos
        Item { property real level: 0 }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Controls
        import Ljos.Design
        import Ljos.Models
        Item {
          TabBar { id: tabs }
          Gauge { level: tabs.currentIndex }
          JsonListModel { id: rows }
          property bool empty: rows.count === 0
          property real first: rows.count + 1
          property real spring: Motion.enterPanel
          property string said: tabs.currentIndex
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Main.ljos:11:33: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    # The same types under an alias, and the one a file sees first where two modules have the
    # name: `Button` is Ljos.Controls' own, and `T.Button` the bare one below it.
    Scenario: A type imported under an alias has its members for TypeScript
      Given the file "Main.ljos":
        """ljos
        import Ljos.Controls
        import QtQuick.Templates as T
        Item {
          Button { id: styled; text: "Go" }
          T.Button { id: bare; text: "Stop" }
          function hovered(one: Button, other: T.Button): boolean { return one.hovered || other.hovered }
          property bool over: hovered(styled, bare)
          property string said: styled.hovered
          property string told: bare.hovered
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Main.ljos:8:33: error: Type 'boolean' is not assignable to type 'string'. [TS2322]
        Main.ljos:9:33: error: Type 'boolean' is not assignable to type 'string'. [TS2322]
        """

    Scenario: A value a file imports by its name has its module's type for TypeScript
      Given the file "tsconfig.json":
        """json
        { "extends": "./.ljos/tsconfig.base.json" }
        """
      And the file "rows.lts":
        """ts
        export type Row = { size: number };
        export const first = 1;
        export function twice(n: number): number { return n * 2; }
        export function sized(row: Row): number { return row.size; }
        """
      And the file "Main.ljos":
        """ljos
        import { first, twice as doubled, sized, type Row } from "./rows.lts"
        Item {
          id: root
          property real wide: doubled(first)
          function size(row: Row): number { return sized(row) }
          Item { width: doubled(root.wide) }
          property string said: doubled(first)
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Main.ljos:7:33: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    # The times, the platform's hints and `list` are the checker's own; TypeScript has them in
    # the declarations.
    Scenario: The clock, an instant, the platform's hints and a list are known to TypeScript
      Given the file "Main.ljos":
        """ljos
        Item {
          property real hour: Clock.now(Clock.Minute).local.hours
          property real past: Instant.of(0).ms
          property bool dark: App.hints.colorScheme === ColorScheme.Dark
          function longest(rows: list<string>): number { return rows.length }
          property string said: Instant.of(0).ms
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Main.ljos:6:33: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    # A delegate that requires a property reads the rest by name, and what it does not find there
    # is the global: `plural` and `t` hid behind an `unknown` of their name.
    Scenario: A delegate with a required property calls the globals of Ljos.Core for TypeScript
      Given the file "Main.ljos":
        """ljos
        Item {
          Repeater {
            model: 3
            delegate: Text {
              required property int index
              text: plural(index, { one: "# row", other: "# rows" })
              visible: t`Row` !== ""
              width: t`Row`
            }
          }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Main.ljos:8:22: error: Type 'string' is not assignable to type 'number'. [TS2322]
        """

    # A component is a type by its file's name, a singleton a value by it, and the keys of a
    # component's enum are read through it.
    Scenario: A script names the project's own components for TypeScript
      Given the file "Dial.ljos":
        """ljos
        Item {
          enum Kind { Round, Flat }
          property real level: 0
        }
        """
      And the file "Look.ljos":
        """ljos
        pragma Singleton
        Item { readonly property real gap: 4 }
        """
      And the file "kit/Knob.ljos":
        """ljos
        Item { property real turn: 0 }
        """
      And the file "Main.ljos":
        """ljos
        import "kit" as Kit
        Item {
          function level(dial: Dial): number { return dial.level }
          function turn(knob: Kit.Knob): number { return knob.turn }
          property int kind: Dial.Kind.Flat
          property int key: Dial.Flat
          property real gap: Look.gap
          property string said: Look.gap
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Main.ljos:8:33: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    # `font`, `point` and the like are written without an import; a file's own signals and
    # properties of them have their members, as those of another file have.
    Scenario: A value type a file declares something with has its members for TypeScript too
      Given the file "Face.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property string word: ""
          property font face
          signal moved(to: point, area: rect, face: font)
          signal turned(by: quaternion, along: vector3d)
          onMoved: (to, area, face) => { root.x = to.x + area.width; root.word = face.family }
          onTurned: (by, along) => { root.x = by.scalar + along.z }
          Item { width: root.face.pixelSize; height: root.face.family }
        }
        """
      And the file "Use.ljos":
        """ljos
        import Ljos.Ui
        Face {
          id: root
          onMoved: (to, area, face) => { root.x = to.x + area.width; root.word = face.family }
          onTurned: (by, along) => { root.x = by.scalar + along.z; root.word = along.z }
        }
        """
      When the files are checked with TypeScript
      Then the check reports the lines:
        """
        Face.ljos:10:54: error: `height` is a real; this gives it a string [ts-assign-type]
        Use.ljos:5:68: error: `word` is a string; this gives it a number [ts-assign-type]
        """
      And TypeScript reports only the lines:
        """
        Face.ljos:10:54: error: Type 'string' is not assignable to type 'number'. [TS2322]
        Use.ljos:5:68: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    Scenario: A component built on a control is accepted in an item
      Given the file "Ask.ljos":
        """ljos
        import Ljos.Controls
        Dialog { property int answers: 1 }
        """
      And the file "Page.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property int count: ask.answers
          Ask { id: ask }
        }
        """
      When the files are checked with TypeScript
      Then the check reports the lines:
        """
        2 files, 0 errors, 0 warnings
        """
      And TypeScript reports nothing

    # The target says whose signal it is, as a property that holds the object too.
    Scenario: A handler in a Connections on a property has its signal's types
      Given the file "Watch.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          id: root
          property string word: ""
          property PointerArea area: PointerArea { Accessible.name: "press" }
          Connections { target: root.area; onClicked: (event: MouseEvent) => { root.x = event.x } }
          Connections { target: root.area; onClicked: (event: MouseEvent) => { root.word = event.x } }
          Connections { target: root.area; onClicked: (event) => { root.word = event.x } }
        }
        """
      When the files are checked with TypeScript
      Then the check reports the lines:
        """
        Watch.ljos:8:80: error: `word` is a string; this gives it a number [ts-assign-type]
        Watch.ljos:9:68: error: `word` is a string; this gives it a number [ts-assign-type]
        """
      And TypeScript reports only the lines:
        """
        Watch.ljos:8:80: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Watch.ljos:9:68: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    # A component of the project's own is one too, by its property's name or through the id.
    Scenario: A handler in a Connections on a property that holds a component has its signal's types
      Given the file "Dial.ljos":
        """ljos
        Item {
          property real level: 0
          signal turned(by: number)
        }
        """
      And the file "Main.ljos":
        """ljos
        Item {
          id: root
          property Dial dial: Dial {}
          property string word: ""
          Connections { target: root.dial; function onTurned(by) { root.width = by } }
          Connections { target: dial; onTurned: (by) => { root.width = by } }
          Connections { target: root.dial; onTurned: (by) => { root.word = by } }
          Connections { target: dial; function onTurned(by) { root.word = by } }
          Connections { id: twice; target: dial; function onTurned(by) { return by * 2 } }
          function press(): void { root.width = twice.onTurned(1); root.word = twice.onTurned(2) }
        }
        """
      When the files are checked with TypeScript
      Then the check reports the lines:
        """
        Main.ljos:7:64: error: `word` is a string; this gives it a number [ts-assign-type]
        Main.ljos:8:63: error: `word` is a string; this gives it a number [ts-assign-type]
        Main.ljos:10:68: error: `word` is a string; this gives it a number [ts-assign-type]
        """
      And TypeScript reports only the lines:
        """
        Main.ljos:7:64: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Main.ljos:8:63: error: Type 'number' is not assignable to type 'string'. [TS2322]
        Main.ljos:10:68: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    # A `.ljos` file sees Ljos.Ui, Ljos.Layout and Ljos.Core without importing them, its
    # prelude, and TypeScript reads it against the declarations of all three: `Timer` is
    # Ljos.Core's, and what the file reads off one is typed as the checker types it.
    Scenario: A type of the prelude a file writes is declared for TypeScript too
      Given the file "Holder.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property Timer held: Timer {}
          property string every: held.interval
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports the lines:
        """
        Holder.ljos:4:34: error: Type 'number' is not assignable to type 'string'. [TS2322]
        """

    # Without its prelude a file sees only what it imports: `Timer` is Ljos.Core's, which
    # the file does not import, and TypeScript suggests the declared name nearest the one
    # it cannot find.
    @no-qt-table
    Scenario: A type a file writes is one of the modules it imports, for TypeScript too
      Given the file "Holder.ljos":
        """ljos
        pragma Prelude: none
        import Ljos.Ui
        Item {
          property Timer held
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports the lines:
        """
        Holder.ljos:4:11: error: Cannot find name 'Timer'. Did you mean 'TimerId'? [TS2552]
        """

    # `TextEdit` declares the `HAlignment` of the base it shares with `TextInput` again,
    # with `AlignJustify`, as Qt's `TextEdit` alone has it: the `horizontalAlignment` it
    # inherits holds its own.
    Scenario: A property holds the enum its type declares again
      Given the file "Page.ljos":
        """ljos
        import Ljos.Ui
        Item {
          TextEdit { id: body; horizontalAlignment: TextEdit.AlignJustify }
          function left(): void { body.horizontalAlignment = TextEdit.AlignLeft }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    # QML reads a key of an enum a type inherits through the type's own name, as qml6 does
    # (`TextInput.AlignRight` is 2): without Qt's table the editors inherit their enums from
    # the base they share, beside it every item inherits `Item`'s.
    Scenario: A key of an enum the type inherits is read through the type's name
      Given the file "Page.ljos":
        """ljos
        import Ljos.Ui
        Item {
          TextInput { id: field; horizontalAlignment: TextInput.AlignRight }
          TextEdit { wrapMode: TextEdit.Wrap; horizontalAlignment: TextEdit.AlignJustify }
          Rectangle { transformOrigin: Rectangle.TopLeft }
          function wrap(): void { field.wrapMode = TextInput.WordWrap }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    Scenario: A key only another type's enum has is no key of the type
      Given the file "Field.ljos":
        """ljos
        import Ljos.Ui
        TextInput {
          horizontalAlignment: TextInput.AlignJustify
        }
        """
      When the files are checked with TypeScript
      Then the check reports the lines:
        """
        Field.ljos:3:42: error: `AlignJustify` has no type: the type TextInput has no member of that name [ts-no-any]
        """
      And TypeScript reports the lines:
        """
        Field.ljos:3:42: error: Property 'AlignJustify' does not exist on type 'typeof TextInput'. [TS2339]
        """

    Scenario: A type of the project's own a file writes is found, for TypeScript too
      Given the file "Card.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {}
        """
      And the file "Deck.ljos":
        """ljos
        import Ljos.Ui
        Item {
          component Slot: Item {}
          property Card first
          property list<Slot> slots
        }
        """
      When the files are checked
      Then the check reports:
        """
        2 files, 0 errors, 0 warnings
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    # Ljós's own table gives an Item's `parent` as the object that owns it; what a script
    # reads there is the visual parent, an Item, as the checker reads it and Qt documents it.
    Scenario: An item's parent is an Item, inside a delegate too
      Given the file "Bars.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Column {
          width: 100
          Rectangle { width: parent.width; height: 4 }
          Repeater {
            model: 3
            Rectangle {
              width: 100
              height: 36
              Rectangle { width: 4; height: parent.height }
            }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    # An item written straight inside one whose children are its own has that one for its parent
    # (features/language/item-parent.feature): what it declares is read there. A script still
    # sets the parent to any item.
    Scenario: An item's parent is the item it is written in, for TypeScript too
      Given the file "Notes.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          Column {
            readonly property string why: "not measured"
            Text { id: note; text: parent.why }
          }
          function move(): void { note.parent = root }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    # A Timer is no item: it reads the item it is written in as its parent and never sets it, so
    # what is declared of this one has no setter.
    Scenario: A Timer's parent is declared to be read and not written
      Given the file "Notes.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          Column {
            readonly property string why: "not measured"
            Text { id: note }
            Timer { id: tick; onTriggered: { note.text = parent.why } }
          }
          function move(): void { tick.parent = root }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Notes.ljos:9:40: error: `parent` is readonly: a script reads it and never writes it [ts-readonly]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        Notes.ljos:9:40: error: Cannot assign to 'parent' because it is a read-only property. [TS2540]
        """

    # A component of the project's own is what its file says and an Item besides: an item
    # written in one reads both through `parent`.
    Scenario: An item written in a component of the project reads an Item's members through its parent, for TypeScript too
      Given the file "Shelf.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Column {
          readonly property string why: "kept"
        }
        """
      And the file "Page.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          Shelf {
            Rectangle { id: mark; width: parent.width; height: 4 }
          }
          function move(): void { mark.parent = root }
        }
        """
      When the files are checked
      Then the check reports:
        """
        2 files, 0 errors, 0 warnings
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    # What a view attaches to its delegate is read through the view's name, and through
    # the name of the object it is attached to.
    Scenario: What a type attaches is read through its name, for TypeScript too
      Given the file "Rows.ljos":
        """ljos
        import Ljos.Ui
        ListView {
          model: 3
          delegate: Rectangle {
            id: row
            width: 100
            height: 20
            fill: ListView.isCurrentItem ? "steelblue" : "white"
            opacity: row.ListView.isCurrentItem ? 1 : 0.5
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    Scenario: What a type attaches has the type its attached type declares
      Given the file "Rows.ljos":
        """ljos
        import Ljos.Ui
        ListView {
          model: 3
          delegate: Rectangle {
            id: row
            width: 100
            height: 20
            property string current: ListView.isCurrentItem
            property string again: row.ListView.isCurrentItem
          }
        }
        """
      When the files are checked with TypeScript
      Then the check reports the lines:
        """
        Rows.ljos:8:38: error: `current` is a string; this gives it a boolean [ts-assign-type]
        Rows.ljos:9:36: error: `again` is a string; this gives it a boolean [ts-assign-type]
        """
      And TypeScript reports the lines:
        """
        Rows.ljos:8:38: error: Type 'boolean' is not assignable to type 'string'. [TS2322]
        Rows.ljos:9:36: error: Type 'boolean' is not assignable to type 'string'. [TS2322]
        """

    # `arguments` and `eval` are names a strict script may not declare (TS1100 in
    # TypeScript 7), and `default` or `delete` none may: such a member of a singleton is
    # no value of its namespace. It is still read through the singleton's name, with the
    # type the table gives it, and TypeScript reads the declarations without an error.
    @no-qt-table
    Scenario: A singleton's member named as a word a strict script cannot declare is read through its name
      Given the file "Launcher.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string first: Application.arguments
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports the lines:
        """
        Launcher.ljos:3:34: error: Type 'readonly unknown[]' is not assignable to type 'string'. [TS2322]
        """

    # Qt's table has `arguments` on the type `Application` inherits, a readonly list of
    # strings.
    @qt-table
    Scenario: A singleton's inherited member named as a word a strict script cannot declare is read through its name
      Given the file "Launcher.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string first: Application.arguments
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports the lines:
        """
        Launcher.ljos:3:34: error: Type 'readonly string[]' is not assignable to type 'string'. [TS2322]
        """

  Rule: A file in Qt's QML is not given to TypeScript

    Scenario: The same script in Qt's QML has nothing for TypeScript to report
      Given the file "Gauge.qml":
        """qml
        import QtQuick
        Item {
          property real level: 0
          function reset() { level = "0" }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    Scenario: A file whose scripts are still JavaScript is not given to TypeScript
      Given the file "Gauge.ljos":
        """ljos
        pragma Scripts: JavaScript; import Ljos.Ui
        Item {
          property real level: 0
          function reset() { level = "0" }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

  Rule: A module's body is TypeScript, whatever file reads it

    # The runtime gives every script `console`, and a module's body reads it whether or not
    # a file of the project is in Ljós's API: here the only file that imports the module is
    # Qt's QML.
    Scenario: A module only a file in Qt's QML imports logs to the console, for TypeScript too
      Given the file "logic.lts":
        """ts
        console.log("logic ran")
        export const answer: number = 42
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "logic.lts" as Logic
        Item {
          width: Logic.answer
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

    # A module's body is checked against what the runtime gives every module and what it
    # imports, never against a file's prelude: `plural` is a name of every `.ljos` file through
    # Ljos.Core, but a module imports it from `@ljos/core`, and the runtime binds no bare one.
    Scenario: A module's body sees no name of the prelude of the file that imports it
      Given the file "logic.lts":
        """ts
        console.log("logic ran")
        export const label: string = plural(2, { other: "many" })
        export const answer: number = 42
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "logic.lts" as Logic
        Item {
          width: Logic.answer
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        logic.lts:2:38: error: Cannot find name 'plural'. [TS2304]
        """

    # A `.ts` module is a module's body as well, read by TypeScript as it is written.
    Scenario: A TypeScript module sees no name of the prelude of the file that imports it
      Given the file "logic.ts":
        """ts
        console.log("logic ran")
        export const label: string = plural(2, { other: "many" })
        export const answer: number = 42
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "logic.ts" as Logic
        Item {
          width: Logic.answer
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        logic.ts:2:38: error: Cannot find name 'plural'. [TS2304]
        """

    # TypeScript reads a `.ts` module twice, checking it alone and as what a file imports: what
    # it says of the module is said once.
    Scenario: What TypeScript says of a module a file imports is said once
      Given the file "logic.ts":
        """ts
        export const answer: number = "many"
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "logic.ts" as Logic
        Item {
          width: Logic.answer
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        logic.ts:1:22: error: Type 'string' is not assignable to type 'number'. [TS2322]
        """

    # Read as what a file imports, a `.ts` module sees that file's prelude, so TypeScript can
    # say something else of the same line there: `plural` is found, and what it gives is a
    # string, not a number. What the module's importers read is not the module, which the
    # runtime runs without their prelude: only what it says of the module alone is said.
    Scenario: What TypeScript says of a module only as a file's import is not said
      Given the file "logic.ts":
        """ts
        export const answer: number = plural(2, { other: "many" })
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "logic.ts" as Logic
        Item {
          width: Logic.answer
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        logic.ts:1:39: error: Cannot find name 'plural'. [TS2304]
        """

    # Given from its first column, a module's lines are as a file outside a scenario has them:
    # what TypeScript says past the first line is at the line and column of the text written.
    Scenario: What TypeScript says of a TypeScript module is at its own line and column
      Given the file "logic.ts" without its indentation:
        """ts
        console.log("logic ran")
        export const label: string = 42
        export const answer: number = plural(2, { other: "many" })
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import "logic.ts" as Logic
        Item {
          width: Logic.answer
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        logic.ts:2:14: error: Type 'number' is not assignable to type 'string'. [TS2322]
        logic.ts:3:31: error: Cannot find name 'plural'. [TS2304]
        """

    # A `match` is desugared before TypeScript reads the body: what it says after one is
    # moved back to the line and column written.
    Scenario: What TypeScript says of an `.lts` module after a match is at its own line and column
      Given the file "logic.lts" without its indentation:
        """ts
        export function size(thick: boolean): string {
          const name: string = match (thick) {
            when true: "thick";
            when false: "thin";
          }
          return name
        }
        export const answer: number = plural(2, { other: "many" })
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import "logic.lts" as Logic
        Item {
          width: Logic.answer
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports only the lines:
        """
        logic.lts:8:31: error: Cannot find name 'plural'. [TS2304]
        """

    # The only file in Ljós's API is one whose scripts are still JavaScript, which is not given
    # to TypeScript: the module's body is checked with the runtime's declarations all the same.
    Scenario: A module only a file of JavaScript scripts imports logs to the console, for TypeScript too
      Given the file "logic.lts":
        """ts
        console.log("logic ran")
        export const answer: number = 42
        """
      And the file "Main.ljos":
        """ljos
        pragma Scripts: JavaScript; import Ljos.Ui
        import "logic.lts" as Logic
        Item {
          width: Logic.answer
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing
