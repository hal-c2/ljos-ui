# Sources:
#   https://doc.qt.io/qt-6/qtqml-javascript-hostenvironment.html
#   https://doc.qt.io/qt-6/qtqml-javascript-imports.html
#   https://www.typescriptlang.org/docs/handbook/2/generics.html
#   docs/DIALECT.md section 4.24
#   https://github.com/hal-c2/ljos-ui/issues/2144
# Verified on Qt 6.11.2 (qml, offscreen), and against tsc 7.0.2 where a script is typed.

Feature: `a < b > (c)` compares in QML's JavaScript
  TypeScript reads `a < b > (c)` as a call of `a` with the type `b`. QML's
  scripts are JavaScript, which has no types there: the same text is two
  comparisons. So is everything else TypeScript would find type arguments in.

  @qt-parity
  Rule: A script of a QML document has no type arguments

    Scenario Outline: `<script>` gives <seen>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int low: 1
          property int mid: 2
          property int high: 0
          property var bound: <script>
          property string first: String(bound)
          property string second: read()
          function pair(a, b) { return [a, b, arguments.length].join(" ") }
          function read() {
            const got = <script>
            return String(got)
          }
        }
        """
      Then the property "first" of "root" is "<seen>"
      And the property "second" of "root" is "<seen>"

      Examples:
        | script                                | seen         |
        | low < mid > (high)                    | true         |
        | low < mid > `0`                       | true         |
        | low < (mid) > (high)                  | true         |
        | low < 2 > (high)                      | true         |
        | low < "2" > (high)                    | true         |
        | low < [2][0] > (high)                 | true         |
        | low < mid \| high > (low)             | 1            |
        | low < mid < high > (low)              | false        |
        | high < low < mid > (high)             | true         |
        | low * low < mid > (high)              | true         |
        | !low < mid > (high)                   | true         |
        | low << mid > (high)                   | true         |
        | low < mid > /0/                       | false        |
        | new Number(1) < mid > (high)          | true         |
        | new Number < mid > (high)             | true         |
        | low < mid > (low < mid > (high))      | false        |
        | low < mid > (high) ? "yes" : "no"     | yes          |
        | [low < mid, high > (low)]             | true,false   |
        | pair(low < mid, high > (low))         | true false 2 |
        | pair(...[low < mid, high > (low)])    | true false 2 |
        | pair(low < mid > (high), low)         | true 1 2     |

    Scenario Outline: `<script>` in a JavaScript file gives <seen>
      Given the file "held.js":
        """
        function pair(a, b) { return [a, b, arguments.length].join(" ") }
        function read(low, mid, high) { return String(<script>) }
        """
      And the QML:
        """qml
        import QtQuick
        import "held.js" as Held
        Item {
          objectName: "root"
          property string seen: Held.read(1, 2, 0)
        }
        """
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | script                        | seen         |
        | low < mid > (high)            | true         |
        | low < mid > `0`               | true         |
        | new Number < mid > (high)     | true         |
        | [low < mid, high > (low)]     | true,false   |
        | pair(low < mid, high > (low)) | true false 2 |

    Scenario: The comparison goes on on the next line
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int low: 1
          property int mid: 2
          property int high: 0
          property bool first: low < mid
            > (high)
          property bool second: read()
          function read() {
            const got = low < mid >
              high
            return got
          }
        }
        """
      Then the property "first" of "root" is true
      And the property "second" of "root" is true

    # The line before has no `;`, and is not called with what follows it.
    Scenario: A statement of its own is a comparison
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int low: 1
          property int mid: 2
          property int high: 0
          property int seen: read()
          function read() {
            let out = 5
            low < mid > (high)
            low < mid, high > (low)
            return out
          }
        }
        """
      Then the property "seen" of "root" is 5

    Scenario: The name of a type is a name as any other
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string seen: read()
          function pick(a) { return a }
          function read() {
            try {
              return String(pick<int>(1))
            } catch (e) {
              return e.name + ": " + e.message
            }
          }
        }
        """
      Then the property "seen" of "root" is "ReferenceError: int is not defined"

    Scenario Outline: `<value>` is no value
      Given the file "Bad.qml":
        """qml
        import QtQuick
        Item {
          id: root
          property int low: 1
          function pick(a) { return a }
          property var held: <value>
        }
        """
      Then loading "Bad.qml" is rejected

      Examples:
        | value               |
        | <int>low            |
        | (<T>(x) => x)(1)    |
        | root.pick?.<int>(1) |

  @ljos-only
  Rule: What Ljós adds to a script reads the comparison too

    Scenario Outline: `<script>` gives <seen>
      Given the QML:
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        Item {
          objectName: "root"
          property int low: 1
          property int mid: 2
          property int high: 0
          property string seen: String(<script>)
        }
        """
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | script                                                       | seen |
        | low < mid > (high)                                           | true |
        | low < mid > (high) is true                                   | true |
        | match (low < mid > (high)) { when true: "yes"; default: 0; } | yes  |
        | low < mid > (high) \|> Number(%) + 1                         | 2    |

    Scenario: A typed script has type arguments
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"
          property string seen: read()
          function read(): string {
            const pick = <T>(value: T): T => value
            const held = new Map<string, number>([["a", 1]])
            return pick<string>("a") + (held.get("a") ?? 0)
          }
        }
        """
      Then the property "seen" of "root" is "a1"

  # `ljos check` and `ljos migrate` are Ljós's own programs: Qt has nothing to compare them with. A
  # reported column counts the characters of the line in the file, which is written with the eight
  # spaces it is indented by.
  @ljos-only @headless
  Rule: The mode of a script says whether it has type arguments

    Scenario: A typed script has them
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function read(): string {
            const pick = <T>(value: T): T => value
            const held = new Map<string, number>([["a", 1]])
            return pick<string>("a") + (held.get("a") ?? 0)
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario Outline: A TypeScript module, <file>, has them
      Given the file "<file>":
        """ts
        export function wide(held: number): number {
          const pick = (value: number | string): number => Number(value)
          return pick(held) + new <map>([["a", held]]).size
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
        2 files, 0 errors, 0 warnings
        """

      Examples:
        | file     | map                 |
        | size.ts  | Map<string, number> |
        | size.lts | Map<string, number> |

    Scenario: A cast before the value is told to be written after it
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property int low: 1
          property int wide: <int>low
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:4:30: error: A value does not start with `<` in QML's JavaScript, which has neither TypeScript's `<T>value` nor its `<T>(x) => …`: cast with `value as T` [syntax]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

  @ljos-only @headless
  Rule: `ljos migrate` keeps what a comparison is

    Scenario: A migrated file whose scripts are typed has the comparison in parentheses
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          id: root
          property int low: 1
          property int mid: 2
          property int high: 0
          property bool ordered: [root.low < root.mid, root.high > (root.low)].includes(false)
          onLowChanged: {
            const seen = low
            root.low < root.mid, root.high > (root.low)
          }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property int low: 1
          property int mid: 2
          property int high: 0
          property bool ordered: [(root.low < root.mid), root.high > (root.low)].includes(false)
          onLowChanged: {
            const seen = low
            ;(root.low < root.mid), root.high > (root.low)
          }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0

    Scenario: One whose scripts stay JavaScript has it as it was written
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          id: root
          property int low: 1
          property int mid: 2
          property int high: 0
          property bool between: root.low < root.mid > (root.high)
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Main.qml (1 edits)
        scripts of ./Main.qml stay JavaScript: typed, ljos check finds 1
        renamed ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "Main.ljos" is:
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        Item {
          id: root
          property int low: 1
          property int mid: 2
          property int high: 0
          property bool between: root.low < root.mid > (root.high)
        }
        """
