# Sources:
#   https://doc.qt.io/qt-6/qtqml-javascript-imports.html
#   https://doc.qt.io/qt-6/qtqml-javascript-resources.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: JavaScript files imported by name
  A script file imported with `import "file.js" as Name` gives its functions
  to the importing file as members of `Name`, and what its functions are
  handed they can call.

  Background:
    Given the file "Panel.qml":
      """qml
      import QtQuick
      Item {
        property int count: 0
        function isEmpty() { return count === 0 }
      }
      """
    And the file "rules.js":
      """
      let calls = 0
      function disabled(op, panel) {
        calls = calls + 1
        if (op === "x" && panel.isEmpty())
          return true
        return false
      }
      function callCount() { return calls }
      """

  Scenario: A script function calls a function of an item it was given
    Given the QML:
      """qml
      import QtQuick
      import "rules.js" as Rules
      Item {
        objectName: "root"
        Panel { id: panel }
        property bool empty: Rules.disabled("x", panel)
        property bool other: Rules.disabled("y", panel)
        property int calls: Rules.callCount()
      }
      """
    Then the property "empty" of "root" is true
    And the property "other" of "root" is false
    And the property "calls" of "root" is at least 2

  Scenario: The same from a component that holds the item as a required property
    Given the file "Gate.qml":
      """qml
      import QtQml
      import "rules.js" as Rules
      QtObject {
        required property Panel panel
        function disabled(op) { return Rules.disabled(op, panel) }
      }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Panel { id: panel }
        Gate { id: gate; panel: panel }
        property bool empty: gate.disabled("x")
      }
      """
    Then the property "empty" of "root" is true

  Rule: What a script keeps is its importer's own, unless it is a library

    Background:
      Given the file "counter.js":
        """
        var total = 0
        let hidden = 5
        function bump() { total = total + 1; return total }
        function readHidden() { return hidden }
        """
      And the file "shared.js":
        """
        .pragma library
        var total = 0
        function bump() { total = total + 1; return total }
        """
      And the file "Bumper.qml":
        """qml
        import QtQuick
        import "counter.js" as Own
        import "shared.js" as Shared
        Item {
          property int own: 0
          property int shared: 0
          function bumpBoth() { own = Own.bump(); shared = Shared.bump() }
        }
        """

    Scenario: Each instance of a component has its own copy of a script
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Bumper { id: one }
          Bumper { id: two }
          Component.onCompleted: { one.bumpBoth(); one.bumpBoth(); two.bumpBoth() }
          property int oneOwn: one.own
          property int twoOwn: two.own
        }
        """
      Then the property "oneOwn" of "root" is 2
      And the property "twoOwn" of "root" is 1

    Scenario: A library script is one for every importer
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Bumper { id: one }
          Bumper { id: two }
          Component.onCompleted: { one.bumpBoth(); one.bumpBoth(); two.bumpBoth() }
          property int oneShared: one.shared
          property int twoShared: two.shared
        }
        """
      Then the property "oneShared" of "root" is 2
      And the property "twoShared" of "root" is 3

    Scenario: What a script declared at its top level is a member of its name
      Given the QML:
        """qml
        import QtQuick
        import "counter.js" as Own
        Item {
          objectName: "root"
          property int hidden: Own.readHidden()
          property int total: Own.total
          property int declared: Own.hidden
        }
        """
      Then the property "hidden" of "root" is 5
      And the property "total" of "root" is 0
      And the property "declared" of "root" is 5

  Rule: A script can import a module under a name

    Background:
      Given the file "status.js":
        """
        .pragma library
        .import QtQuick as QQ
        function errorStatus() { return QQ.Component.Error }
        function alignment() { return QQ.Text.AlignHCenter }
        function unknown() { return typeof QQ.Nothing }
        """
      And the file "plain.js":
        """
        .import QtQuick as Q
        function ready() { return Q.Component.Ready }
        """
      And the QML:
        """qml
        import QtQuick
        import "status.js" as Status
        import "plain.js" as Plain
        Item {
          objectName: "root"
          property int error: Status.errorStatus()
          property int alignment: Status.alignment()
          property string unknown: Status.unknown()
          property string alias: typeof Status.QQ
          property int ready: Plain.ready()
        }
        """

    Scenario Outline: The module's types are read through the name
      Then the property "<property>" of "root" is <value>

      Examples:
        | property  | value       |
        | error     | 3           |
        | alignment | 4           |
        | unknown   | "undefined" |
        | ready     | 1           |

    Scenario: The name is the script's own, not a member of it
      Then the property "alias" of "root" is "undefined"

  Rule: A script can import another script under a name

    Background:
      Given the file "js/lib.js":
        """
        .pragma library
        var total = 0
        function bump() { total = total + 1; return total }
        function dbl(n) { return n * 2 }
        """
      And the file "js/own.js":
        """
        var total = 0
        function bump() { total = total + 1; return total }
        """
      And the file "js/user.js":
        """
        .import "lib.js" as L
        .import "own.js" as O

        function twice(n) { return L.dbl(n) }
        function bumpLib() { return L.bump() }
        function bumpOwn() { return O.bump() }
        """
      And the file "User.qml":
        """qml
        import QtQuick
        import "js/user.js" as U
        Item {
          function bumpLib() { return U.bumpLib() }
          function bumpOwn() { return U.bumpOwn() }
        }
        """

    Scenario: The imported script's functions are called through its name
      Given the QML:
        """qml
        import QtQuick
        import "js/user.js" as U
        Item {
          objectName: "root"
          property int twice: U.twice(21)
          property string imported: typeof U.L
        }
        """
      Then the property "twice" of "root" is 42
      And the property "imported" of "root" is "undefined"

    Scenario: A library a script imports is the one every importer has
      Given the QML:
        """qml
        import QtQuick
        import "js/lib.js" as L
        Item {
          objectName: "root"
          User { id: one }
          User { id: two }
          property var counts: [one.bumpLib(), one.bumpLib(), two.bumpLib(), L.bump()]
        }
        """
      Then the property "counts" of "root" is [1, 2, 3, 4]

    Scenario: A script that is not a library is the importing script's own
      Given the QML:
        """qml
        import QtQuick
        import "js/own.js" as O
        Item {
          objectName: "root"
          User { id: one }
          User { id: two }
          property var counts: [one.bumpOwn(), one.bumpOwn(), two.bumpOwn(), O.bump()]
        }
        """
      Then the property "counts" of "root" is [1, 2, 1, 1]

    Scenario: A script that imports a script that is not there does not load
      Given the file "js/broken.js":
        """
        .import "missing.js" as M
        function f() { return 1 }
        """
      And the file "Broken.qml":
        """qml
        import QtQuick
        import "js/broken.js" as B
        Item { property int f: B.f() }
        """
      Then loading "Broken.qml" is rejected

    Scenario: Two scripts that import each other do not load
      Given the file "js/x.js":
        """
        .import "y.js" as Y
        function fx() { return "x" }
        """
      And the file "js/y.js":
        """
        .import "x.js" as X
        function fy() { return "y" }
        """
      And the file "Cycle.qml":
        """qml
        import QtQuick
        import "js/x.js" as X
        Item { property string f: X.fx() }
        """
      Then loading "Cycle.qml" is rejected

  Rule: A value type a script reads is a reference to where it was read

    Background:
      Given the file "grow.js":
        """
        function grow(o) { var f = o.font; f.pixelSize = 31; return o.font.pixelSize }
        function bold(o) { o.font.bold = true; return o.font.bold }
        function move(o) { const p = o.spot; p.x += 4; return String(o.spot) }
        """
      And the file "growlib.js":
        """
        .pragma library
        function grow(o) { var f = o.font; f.pixelSize = 31; return o.font.pixelSize }
        """
      And the QML:
        """qml
        import QtQuick
        import "grow.js" as Grow
        import "growlib.js" as GrowLib
        Item {
          id: root
          objectName: "root"
          property point spot: Qt.point(1, 2)
          Text { id: a; font.pixelSize: 14 }
          Text { id: b; font.pixelSize: 14 }
          Text { id: c }
          property string out
          function plain() { out = [Grow.grow(a), a.font.pixelSize].join() }
          function library() { out = [GrowLib.grow(b), b.font.pixelSize].join() }
          function member() { out = [Grow.bold(c), c.font.bold].join() }
          function point() { out = [Grow.move(root), root.spot].join() }
        }
        """

    Scenario Outline: A member written through a variable is written back from <script>
      When the method "<method>" of "root" is called
      Then the property "out" of "root" is "<out>"

      Examples:
        | script            | method  | out                          |
        | a plain script    | plain   | 31,31                        |
        | a library         | library | 31,31                        |
        | a member chain    | member  | true,true                    |
        | a compound write  | point   | QPointF(5, 2),QPointF(5, 2)  |

  Rule: A script that is not a library runs in its importer's context

    Background:
      Given the file "page.js":
        """
        function render() { label.text = "from js"; return label.text }
        function sum() { return count + width + root.count }
        function setCount() { count = 9; return count }
        function asked() { return typeof nope }
        function readUnknown() { try { return nope } catch (e) { return e.name + ": " + e.message } }
        function writeUnknown() { try { nope2 = 1; return "wrote" } catch (e) { return e.message.replace(/"/g, "'") } }
        """
      And the file "pagelib.js":
        """
        .pragma library
        function render() { try { return label.text } catch (e) { return e.name + ": " + e.message } }
        """
      And the QML:
        """qml
        import QtQuick
        import "page.js" as Page
        import "pagelib.js" as PageLib
        Item {
          id: root
          objectName: "root"
          property int count: 3
          width: 7
          Text { id: label; text: "a" }
          property string text: label.text
          property var out
          function render() { out = Page.render() }
          function sum() { out = Page.sum() }
          function setCount() { out = Page.setCount() }
          function asked() { out = Page.asked() }
          function readUnknown() { out = Page.readUnknown() }
          function writeUnknown() { out = Page.writeUnknown() }
          function library() { out = PageLib.render() }
        }
        """

    Scenario: The script reads and writes an id of the importing file
      When the method "render" of "root" is called
      Then the property "out" of "root" is "from js"
      And the property "text" of "root" is "from js"

    Scenario: The script reads the properties of the importing file's root
      When the method "sum" of "root" is called
      Then the property "out" of "root" is 13

    Scenario: The script writes a property of the importing file's root
      When the method "setCount" of "root" is called
      Then the property "out" of "root" is 9
      And the property "count" of "root" is 9

    Scenario Outline: A name nothing has is <what>
      When the method "<method>" of "root" is called
      Then the property "out" of "root" is "<out>"

      Examples:
        | what                     | method       | out                                       |
        | undefined to typeof      | asked        | undefined                                 |
        | a ReferenceError to read | readUnknown  | ReferenceError: nope is not defined       |
        | an error to write        | writeUnknown | Invalid write to global property 'nope2'  |

    Scenario: A library does not see the importing file's ids
      When the method "library" of "root" is called
      Then the property "out" of "root" is "ReferenceError: label is not defined"

  Rule: An ECMAScript module gives what it exports

    Scenario: The exports of an `.mjs` file are the members of its name
      Given the file "clock.mjs":
        """js
        export function now() {
          return "it is now"
        }
        export const step = 3
        const hidden = 1
        """
      And the QML:
        """qml
        import QtQuick
        import "clock.mjs" as Clock
        Item {
          objectName: "root"
          property string said: Clock.now()
          property int step: Clock.step
          property bool hidden: Clock.hidden === undefined
        }
        """
      Then the property "said" of "root" is "it is now"
      And the property "step" of "root" is 3
      And the property "hidden" of "root" is true
      And the log has no warnings

  Rule: A `.js` file written with a module's syntax is an ECMAScript module

    # Qt 6.12.1 loads no object from a file that imports a `.js` file written
    # with `export` ("Did not load any objects"): to Qt every `.js` file is a
    # classic script. Ljós tells a module by its syntax, as Node does (#1472):
    # an `import` or `export` at its top level, `import.meta`, or an `await`
    # at its top level, each of which a script may not hold.
    @qt-diverges
    Scenario: The exports of a `.js` file that imports and exports are the members of its name
      Given the file "units.js":
        """js
        export function metres(feet) {
          return feet * 0.3048
        }
        """
      And the file "clock.js":
        """js
        import { metres } from "./units.js"
        export function now() {
          return "it is " + metres(10)
        }
        export const step = 3
        const hidden = 1
        """
      And the QML:
        """qml
        import QtQuick
        import "clock.js" as Clock
        Item {
          objectName: "root"
          property string said: Clock.now()
          property int step: Clock.step
          property bool hidden: Clock.hidden === undefined
        }
        """
      Then the property "said" of "root" is "it is 3.048"
      And the property "step" of "root" is 3
      And the property "hidden" of "root" is true
      And the log has no warnings

    Scenario: A `.js` file that only names `import` and `export` stays a classic script
      Given the file "page.js":
        """js
        // export nothing: this file is imported as a script
        function said() { return label.text + " " + "import" + typeof importer }
        var importer = 1
        """
      And the QML:
        """qml
        import QtQuick
        import "page.js" as Page
        Item {
          objectName: "root"
          Text { id: label; text: "export" }
          property string said: Page.said()
          property int importer: Page.importer
        }
        """
      Then the property "said" of "root" is "export importnumber"
      And the property "importer" of "root" is 1
      And the log has no warnings

    # ljos-web#487: a file whose only module syntax was `import.meta`, or an
    # `await` at its top level, was read as a script and refused. Now it is
    # read as a module, and runs as one where modules have both (the web).
    # Blocked on #1496: the desktop runtime runs a module as a classic
    # function, which has neither, an `.mjs` file's included.
    @qt-diverges @blocked
    Scenario: A `.js` file that reads `import.meta` is an ECMAScript module
      Given the file "place.js":
        """js
        const here = String(import.meta.url)
        const hidden = here.length
        """
      And the QML:
        """qml
        import QtQuick
        import "place.js" as Place
        Item {
          objectName: "root"
          property bool hidden: Place.hidden === undefined
        }
        """
      Then the property "hidden" of "root" is true
      And the log has no warnings

    # Blocked on #1496, as the one above.
    @qt-diverges @blocked
    Scenario: A `.js` file that awaits at its top level is an ECMAScript module
      Given the file "ready.js":
        """js
        const answer = await Promise.resolve(42)
        const hidden = answer
        """
      And the QML:
        """qml
        import QtQuick
        import "ready.js" as Ready
        Item {
          objectName: "root"
          property bool hidden: Ready.hidden === undefined
        }
        """
      Then the property "hidden" of "root" is true
      And the log has no warnings

    # Qt 6.12.1 loads no object from a script with an `async` function in it
    # ("Did not load any objects"): its engine has none.
    @qt-diverges
    Scenario: A `.js` file that awaits only in its functions stays a classic script
      Given the file "later.js":
        """js
        async function settle() { await Promise.resolve(1) }
        const late = async x => await x
        var count = 2
        """
      And the QML:
        """qml
        import QtQuick
        import "later.js" as Later
        Item {
          objectName: "root"
          property int count: Later.count
        }
        """
      Then the property "count" of "root" is 2
      And the log has no warnings
