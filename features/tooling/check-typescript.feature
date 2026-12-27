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

    # TypeScript's declarations know nothing of a component of the project's own beyond what
    # the file writes: an item written in one still reads an Item's members through `parent`.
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
