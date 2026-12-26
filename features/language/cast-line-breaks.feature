# Sources:
#   https://doc.qt.io/qt-6/qtqml-javascript-hostenvironment.html
#   https://doc.qt.io/qt-6/qtqml-javascript-imports.html
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html
#   https://www.typescriptlang.org/docs/handbook/2/everyday-types.html#type-assertions
#   docs/DIALECT.md section 4.24
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: A line of a script may start with the `as` of a cast
  A long value is often written with its cast on the next line. QML reads
  that as the cast. TypeScript ends the statement at the line break, so a
  script that is TypeScript is refused there.

  @qt-parity
  Rule: In QML the cast goes on over the line break

    Scenario Outline: A cast <where>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property Item held: label
          property string seen: read()
          Text { id: label; text: "found" }
          function item() { return label }
          function read() {
            <first>
              <second>
            return got.text
          }
        }
        """
      Then the property "seen" of "root" is "found"

      Examples:
        | where                        | first                        | second             |
        | on a line of its own         | const got = held             | as Text            |
        | after a comment              | const got = held // the item | /* it is */ as Text |
        | of what a call gives         | const got = item()           | as Text            |
        | of a value in parentheses    | const got = (held            | as Text)           |
        | before the next declaration  | const got = held             | as Text, other = 2 |

    Scenario: A cast over a line break in a binding and in what a function returns
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property Item held: label
          property Text bound: held
            as Text
          property string first: bound.text
          property string second: found().text
          Text { id: label; text: "found" }
          function found() {
            return held
              as Text
          }
        }
        """
      Then the property "first" of "root" is "found"
      And the property "second" of "root" is "found"

    # The script has no import of its own, so the types it names are its importer's.
    Scenario Outline: A cast over a line break in a JavaScript file the document imports, to <what>
      Given the file "held.js":
        """
        function text(item) {
          try {
            const got = item
              as <type>
            return got ? got.text : "nothing"
          } catch (e) {
            return e.name + ": " + e.message
          }
        }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick as Q
        import "held.js" as Held
        Item {
          objectName: "root"
          property string seen: Held.text(label)
          Text { id: label; text: "found" }
        }
        """
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | what                                    | type      | seen                                |
        | a type the document imports             | Text      | found                               |
        | a type through the document's qualifier | Q.Text    | found                               |
        | a type the object is not of             | Rectangle | nothing                             |
        | a type the document does not import     | Nope      | ReferenceError: Nope is not defined |

    Scenario: An exception after the cast is logged at its own line
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int run: 0
          onRunChanged: {
            const got = label
              as Text
            throw new Error("after " + got.text)
          }
          Text { id: label; text: "found" }
        }
        """
      When the property "run" of "root" is set to 1
      Then the log has a warning matching "Scenario.qml:8: Error: after found"

    # Qt casts what `count()` gives to what `(value).run()` gives, and never calls `as`. Ljós calls
    # `as`. Both run `run` once, wherever the line breaks.
    Scenario Outline: A line `as(value)` that goes on with a member of it, <where>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int ran: 0
          function run() { ran += 1 }
          function count() { return 3 }
          function read() {
            const value = root
            const as = (item) => item
            count()
            as(value)<first>
              <second>
          }
        }
        """
      When the method "read" of "root" is called
      Then the property "ran" of "root" is 1

      Examples:
        | where            | first  | second |
        | on the same line | .run() |        |
        | on the next line |        | .run() |

    Scenario: After a semicolon a line that starts with a name `as` is a statement
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int seen: read()
          function read() {
            var as = 1;
            as = 2;
            as += 3;
            return as
          }
        }
        """
      Then the property "seen" of "root" is 5

  # `ljos check` is Ljós's own program: Qt has nothing to compare it with. A reported column counts
  # the characters of the line in the file, which is written with the eight spaces it is indented by.
  @ljos-only @headless
  Rule: The mode of a script says whether the break is allowed

    Scenario: The scripts of a file that says they are JavaScript are QML's
      Given the file "Main.ljos":
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        Item {
          Text { id: label }
          function found() {
            return label
              as Text
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A typed script ends the statement at the break
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Text { id: label }
          function found(): Item {
            return label
              as Item
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:6:17: error: Expected a semicolon or an implicit semicolon after a statement, but found none [syntax]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A line of a typed script that calls a function named `as` is a statement of its own
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"
          property int seen: read()
          function count(): number { return 3 }
          function read(): number {
            let got = 0
            const value = 4
            const as = (n: number): void => { got = n }
            count()
            as(value)
            return got
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A line of a typed script that calls a function named `as` is called when it runs
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"
          property int seen: read()
          function count(): number { return 3 }
          function read(): number {
            let got = 0
            const value = 4
            const as = (n: number): void => { got = n }
            count()
            as(value)
            return got
          }
        }
        """
      Then the property "seen" of "root" is 4

    Scenario: A typed script keeps its messages where a call of `as` goes on on the next line
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          function count(): number { return 3 }
          function read(): string {
            const value = 4
            const as = (n: number): string => `${n} `
            count()
            as(value)
              .trim()
            return t`Hello`
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """
      When the author runs "ljos i18n extract . -o is.po --language is"
      Then the command prints:
        """
        is.po: 1 messages, 1 new, 0 translated, 0 obsolete
        """

    # `ljos check` refuses the `!` (`ts-no-cast`), but the file reads whole, so it gives its
    # messages. Read as QML's, the two lines are a cast that a `!` cannot follow.
    Scenario: A typed script keeps its messages where a `!` follows a call of `as`
      Given the file "Main.ljos":
        """ljos
        Item {
          function count(): number { return 3 }
          function read(): string {
            const value = 4
            const as = (n: number): string | undefined => `${n} `
            count()
            as(value)!.trim()
            return t`Hello`
          }
        }
        """
      When the author runs "ljos i18n extract . -o is.po --language is"
      Then the command prints:
        """
        is.po: 1 messages, 1 new, 0 translated, 0 obsolete
        """

    Scenario Outline: A TypeScript module, <file>, ends the statement at the break
      Given the file "<file>":
        """ts
        export function wide(held: unknown): number {
          const got = held
            as number
          return got
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "<file>" as Size
        Item { }
        """
      And the file "tsconfig.json":
        """json
        { "extends": "./.ljos/tsconfig.base.json" }
        """
      When the files are checked
      Then the check reports:
        """
        <file>:3:15: error: Expected a semicolon or an implicit semicolon after a statement, but found none [syntax]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

      Examples:
        | file     |
        | size.ts  |
        | size.lts |

    Scenario: A cast in a JavaScript file is no finding
      Given the file "held.js":
        """
        function near(item) { return (item as Text).text }
        function far(item) {
          const got = item
            as Text
          return got.text
        }
        """
      And the file "held.d.ts":
        """ts
        export declare function near(item: unknown): string;
        export declare function far(item: unknown): string;
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "held.js" as Held
        Text { text: Held.near("a") + Held.far("b") }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:2:16: warning: `held.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `held.ts`, which it holds as it holds this file [js-script]
        2 files, 0 errors, 1 warnings
        """

    Scenario Outline: A JavaScript file may write no other TypeScript: <what>
      Given the file "held.js":
        """
        <script>
        """
      And the file "held.d.ts":
        """ts
        export declare function text(item: unknown): string;
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "held.js" as Held
        Text { text: Held.text("a") }
        """
      When the files are checked
      Then the check reports the lines:
        """
        held.js:2:<column>: error: the script does not parse as JavaScript: <why> [script-syntax]
        """

      Examples:
        | what              | script                                          | column | why                                                                             |
        | a type annotation | function text(item: Text) { return item.text }  | 19     | Expected `,` or `)` but found `:`                                               |
        | an interface      | interface Held { text: string }                 | 10     | Expected a semicolon or an implicit semicolon after a statement, but found none |
        | `satisfies`       | function text(item) { return item satisfies x } | 30     | Type satisfaction expressions can only be used in TypeScript files.             |

    Scenario: A script that does not parse is told in the script for a file in Qt's QML too
      Given the file "typed.js":
        """
        function text(item: Text) { return item.text }
        """
      And the file "over.js":
        """
        .import "typed.js" as Typed
        function text(item) { return Typed.text(item) }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "over.js" as Over
        Text { text: Over.text("a") }
        """
      When the files are checked
      Then the check reports:
        """
        typed.js:2:19: error: the script does not parse as JavaScript: Expected `,` or `)` but found `:` [script-syntax]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: And so is one a qmldir lists, for a file that reads it
      Given the file "Shop/qmldir":
        """
        module Shop
        Typed 1.0 typed.js
        """
      And the file "Shop/typed.js":
        """
        function text(item: Text) { return item.text }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import Shop
        Text { text: Typed.text("a") }
        """
      When the files are checked
      Then the check reports the lines:
        """
        Shop/typed.js:2:19: error: the script does not parse as JavaScript: Expected `,` or `)` but found `:` [script-syntax]
        """

  # Hot reload and `ljos i18n` are Ljós's own too.
  @ljos-only
  Rule: What reads a JavaScript file after it has run takes the cast as what runs it does

    Scenario Outline: A saved JavaScript file is taken with a cast <where>
      Given the file "held.js":
        """
        .pragma library
        .import QtQuick as Q
        function text(item) { return "before " + item.text }
        """
      And the QML:
        """qml
        import QtQuick
        import "held.js" as Held
        Item {
          objectName: "root"
          property string seen
          function read() { seen = Held.text(label) }
          Text { id: label; text: "found" }
        }
        """
      When the method "read" of "root" is called
      And the file "held.js" is changed to:
        """
        .pragma library
        .import QtQuick as Q
        function text(item) {
          const got = item
            <cast>
          return "after " + got.text
        }
        """
      And a reload happens
      And the method "read" of "root" is called
      Then there is no reload error
      And the property "seen" of "root" is "after found"

      Examples:
        | where                | cast                   |
        | on a line of its own | as Q.Text              |
        | on the value's line  | ; (got as Q.Text).text |

    @headless
    Scenario: The texts of a JavaScript file with a cast are extracted
      Given the file "held.js":
        """
        function text(item) {
          const got = item
            as Text
          return qsTr("Open") + got.text
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "held.js" as Held
        Text { id: label; text: Held.text(label) }
        """
      When the author runs "ljos i18n extract . -o is.ts --language is"
      Then the command's output does not mention "syntax"
      And the file "is.ts" mentions "<source>Open</source>"
      And the file "is.ts" mentions "<name>held</name>"
