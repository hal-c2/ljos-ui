# Sources:
#   https://doc.qt.io/qt-6/qtqml-javascript-imports.html
#   https://doc.qt.io/qt-6/qtqml-javascript-resources.html
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen). They differ in one scenario, which says so:
# "Imports that share a qualifier are all read through it".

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

    Scenario Outline: A script with <what> does not load, imported <how>
      Given the file "js/typed.js":
        """
        function text(a<type>) { return <value> }
        """
      And the file "js/over.js":
        """
        .import "typed.js" as Typed
        function text(a) { return Typed.text(a) }
        """
      And the file "Broken.qml":
        """qml
        import QtQuick
        import "js/<script>" as Script
        Item { property string text: Script.text("a") }
        """
      Then loading "Broken.qml" is rejected

      Examples:
        | what              | how               | script   | type     | value              |
        | `satisfies`       | by the file       | typed.js |          | a satisfies string |
        | a `!`             | by the file       | typed.js |          | a!                 |
        | a type annotation | by the file       | typed.js | : string | a                  |
        | a type annotation | by another script | over.js  | : string | a                  |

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

  Rule: A script that is not a library names the types its importer imports

    What the importing file's imports bring is in a script's sight as it is
    in the file's own bindings: types and singletons by name or through a
    qualifier, their enums, the other scripts, and what a type attaches to
    an object.

    Background:
      Given the file "Swatch.qml":
        """qml
        import QtQuick
        Rectangle {
          enum Mode { Off, On }
        }
        """
      And the file "sub/Kind.qml":
        """qml
        import QtQuick
        Item {
          enum Size { Small = 4, Large = 5 }
        }
        """
      And the file "Date.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "Map.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "other.js":
        """js
        function hello() { return "hello" }
        """
      And the file "names.js":
        """js
        var atTop = Text.AlignRight
        function plain(o) { return o.button instanceof Button }
        function qualified(o) { return o.button instanceof C.Button }
        function another(o) { return o.label instanceof Button }
        function beside(o) { return o.swatch instanceof Swatch }
        function inDirectory(o) { return o.kind instanceof Sub.Kind }
        function inlineType(o) { return o.tile instanceof Tile }
        function early() { return atTop }
        function key() { return Text.AlignRight }
        function scopedKey() { return Text.HAlignment.AlignRight }
        function qualifiedKey() { return C.Popup.CloseOnEscape }
        function ownKey() { return Swatch.On }
        function directoryKey() { return Sub.Kind.Large }
        function singleton() { return Application.name === Qt.application.name }
        function script() { return Other.hello() }
        function attached(o) { return o.box.Layout.fillWidth }
        function attachedThrough(o) { return o.box.L.Layout.fillWidth }
        function attachedOptional(o) { return o.nothing?.Layout.fillWidth }
        function attachedWritten(o) { o.box.Layout.minimumWidth = 7; return o.box.Layout.minimumWidth }
        function computed(o) { return o.button instanceof C["But" + "ton"] }
        function computedKey() { const type = "Kind", key = "Large"; return Sub[type][key] }
        function computedSingle() { const type = "Application"; return Q[type].name === Qt.application.name }
        function handedOn() { return ((types) => types.Popup.CloseOnEscape)(C) }
        function destructured(o) { const { Kind } = Sub; return o.kind instanceof Kind }
        function hidden(o) { const Button = Text; return o.button instanceof Button }
        """
      And the file "misses.js":
        """js
        function tried(f) { try { return String(f()) } catch (e) { return e.name + ": " + e.message } }
        function asked() { return typeof Button + " " + typeof Nope }
        function unknown() { return tried(() => Nope) }
        function noMember() { return C.Nope }
        function bareKey() { return Text["AlignRight"] }
        function writtenKey() { return C["Popup"].CloseOnEscape }
        function writtenKeys() { return Sub["Kind"]["Large"] }
        function writtenSingleton() { return Q["Application"].name === Qt.application.name }
        function written() { return tried(() => { Button = 1 }).replace(/"/g, "'") }
        function date() { return typeof Date + " " + tried(() => new Date(5).getTime()).split(":")[0] }
        function map() { return typeof Map + " " + tried(() => new Map([[1, 2]]).get(1)).split(":")[0] }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick as Q
        import QtQuick.Layouts
        import QtQuick.Layouts as L
        import QtQuick.Controls.Basic
        import QtQuick.Controls.Basic as C
        import "sub" as Sub
        import "other.js" as Other
        import "names.js" as Names
        import "misses.js" as Misses
        Item {
          objectName: "root"
          component Tile: Item { }
          property string read
          property string out
          onReadChanged: out = String((Names[read] ?? Misses[read])({ button, label, swatch, kind, tile, box, nothing: null }))
          Button { id: button }
          Text { id: label }
          Swatch { id: swatch }
          Sub.Kind { id: kind }
          Tile { id: tile }
          RowLayout { Item { id: box; Layout.fillWidth: true } }
        }
        """

    Scenario Outline: A script reads <what>
      When the property "read" of "root" is set to "<function>"
      Then the property "out" of "root" is "<out>"

      Examples:
        | what                                             | function         | out                                             |
        | a type by its name                               | plain            | true                                            |
        | a type through a qualifier                       | qualified        | true                                            |
        | a type the object is not of                      | another          | false                                           |
        | a type of the importer's directory               | beside           | true                                            |
        | a type of a directory the importer imports       | inDirectory      | true                                            |
        | an inline component of the importer              | inlineType       | true                                            |
        | an enum key at its top level                     | early            | 2                                               |
        | an enum key                                      | key              | 2                                               |
        | an enum key through its enum                     | scopedKey        | 2                                               |
        | an enum key of a type through a qualifier        | qualifiedKey     | 16                                              |
        | an enum key a file declares                      | ownKey           | 1                                               |
        | an enum key a file of a directory declares       | directoryKey     | 5                                               |
        | a singleton                                      | singleton        | true                                            |
        | another script of the importer                   | script           | hello                                           |
        | what a type attached to an object                | attached         | true                                            |
        | what a type attached, through a qualifier        | attachedThrough  | true                                            |
        | what a type attached, where there is no object   | attachedOptional | undefined                                       |
        | what it wrote to what a type attached            | attachedWritten  | 7                                               |
        | a type of a qualifier by a computed name         | computed         | true                                            |
        | a type taken out of a qualifier                  | destructured     | true                                            |
        | an enum key by its name as a string              | bareKey          | 2                                               |
        | a type of a qualifier by a key written out       | writtenKey       | 16                                              |
        | a type and its enum key by keys written out      | writtenKeys      | 5                                               |
        | a singleton of a qualifier by a key written out  | writtenSingleton | true                                            |
        | a type and its enum key by computed names        | computedKey      | 5                                               |
        | a singleton of a qualifier by a computed name    | computedSingle   | true                                            |
        | a type of a qualifier handed on to a function    | handedOn         | 16                                              |
        | a name of its own before a type of the same name | hidden           | false                                           |
        | what typeof says of a type, and of no name       | asked            | object undefined                                |
        | a name nothing has, which is a ReferenceError    | unknown          | ReferenceError: Nope is not defined             |
        | nothing where a qualifier has no such type       | noMember         | undefined                                       |
        | the error of a write to a type's name            | written          | Error: Invalid write to global property 'Button' |

      Examples: A type of the importer before the JavaScript global of its name
        | what                                             | function         | out                                             |
        | Date, with a Date.qml beside the importer        | date             | object TypeError                                |
        | Map, with a Map.qml beside the importer          | map              | object TypeError                                |

  Rule: Each importer gives a script its own imports, and only a plain script

    A script with an `.import` of its own, a library, a module, and a script
    another script imports are given none of what the importer imports.

    # As on Qt 6.12.1. Qt 6.11.2 reads the types of only the first directory: its keys are
    # "5,5,2,3".
    Scenario: Imports that share a qualifier are all read through it
      Given the file "sub/Kind.qml":
        """qml
        import QtQuick
        Item {
          enum Size { Small = 4, Large = 5 }
        }
        """
      And the file "more/Part.qml":
        """qml
        import QtQuick
        Item {
          enum Side { Left = 8, Right = 9 }
        }
        """
      And the file "shared.js":
        """js
        function keys() { return [S.Kind.Large, S.Part.Right, S.Text.AlignRight, S["Pa" + "rt"].Left].join() }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick as S
        import "sub" as S
        import "more" as S
        import "shared.js" as Shared
        Item {
          objectName: "root"
          property string keys: Shared.keys()
        }
        """
      Then the property "keys" of "root" is "5,9,2,8"

    # A template is no control of a style: the plain import of the controls
    # only brings its style's Button, so the templates' is found first.
    Scenario Outline: Of "<first>" and "<second>" under one qualifier, the one that has the type itself is read
      Given the file "kinds.js":
        """js
        function written(o) { return o instanceof S.Button }
        function computed(o) { return o instanceof S["But" + "ton"] }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Templates as T
        import <first> as S
        import <second> as S
        import "kinds.js" as Kinds
        Item {
          objectName: "root"
          property string kinds: Kinds.written(made) + " " + Kinds.computed(made)
          T.Button { id: made }
        }
        """
      Then the property "kinds" of "root" is "true true"

      Examples:
        | first             | second            |
        | QtQuick.Controls  | QtQuick.Templates |
        | QtQuick.Templates | QtQuick.Controls  |

    Scenario: Each file that imports a script gives it its own imports
      Given the file "shows.js":
        """js
        function sees() { return typeof Button + " " + typeof Shape }
        """
      And the file "One.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import "shows.js" as Shows
        Item { property string sees: Shows.sees() }
        """
      And the file "Two.qml":
        """qml
        import QtQuick
        import QtQuick.Shapes
        import "shows.js" as Shows
        Item { property string sees: Shows.sees() }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          One { id: one }
          Two { id: two }
          property string seen: one.sees + ", " + two.sees
        }
        """
      Then the property "seen" of "root" is "object undefined, undefined object"

    # Qt 6.12 keeps the type of the file that used the script first, for both.
    @qt-diverges
    Scenario: Two files that each have a type of one name each give the script their own
      Given the file "asks.js":
        """js
        function first() { return Kind.One }
        """
      And the file "a/Kind.qml":
        """qml
        import QtQuick
        Item { enum Order { Zero, One } }
        """
      And the file "a/Asks.qml":
        """qml
        import QtQuick
        import "../asks.js" as Asks
        Item { function ask() { return Asks.first() } }
        """
      And the file "b/Kind.qml":
        """qml
        import QtQuick
        Item { enum Order { One, Zero } }
        """
      And the file "b/Asks.qml":
        """qml
        import QtQuick
        import "../asks.js" as Asks
        Item { function ask() { return Asks.first() } }
        """
      And the QML:
        """qml
        import QtQuick
        import "a" as A
        import "b" as B
        Item {
          objectName: "root"
          property string seen
          A.Asks { id: a }
          B.Asks { id: b }
          Component.onCompleted: seen = a.ask() + " " + b.ask()
        }
        """
      Then the property "seen" of "root" is "1 0"

    Scenario Outline: <which> is given none of them
      Given the file "plainlib.js":
        """js
        function kind() { return typeof Text }
        function attached(o) { return typeof o.Layout }
        """
      And the file "<file>":
        """
        <head>
        <export> function kind() { return <kind> }
        <export> function attached(o) { return <attached> }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        import "<file>" as Taken
        Item {
          objectName: "root"
          property string kind: Taken.kind()
          property string attached: Taken.attached(this)
        }
        """
      Then the property "kind" of "root" is "undefined"
      And the property "attached" of "root" is "undefined"

      Examples:
        | which                                | file       | head                        | export  | kind        | attached          |
        | A library                            | taken.js   | .pragma library             |         | typeof Text | typeof o.Layout   |
        | A script that imports a module       | taken.js   | .import QtQuick as Q        |         | typeof Text | typeof o.Layout   |
        | A script that imports another script | taken.js   | .import "plainlib.js" as P  |         | typeof Text | typeof o.Layout   |
        | A script another script imports      | taken.js   | .import "plainlib.js" as P  |         | P.kind()    | P.attached(o)     |
        | An ECMAScript module                 | taken.mjs  | // A module.                | export  | typeof Text | typeof o.Layout   |

  Rule: A script's directives are the ones at its head

    `.pragma` and `.import` are read before the script's first statement,
    whatever comments stand around them. The same words in a comment or a
    template further down are not directives.

    Scenario Outline: <what>
      Given the file "head.js":
        """js
        <first>
        <second>
        function kind() { return typeof Q + " " + typeof Text }
        """
      And the QML:
        """qml
        import QtQuick
        import "head.js" as Head
        Item {
          objectName: "root"
          property string kind: Head.kind()
        }
        """
      Then the property "kind" of "root" is "<kind>"
      And the log has no warnings

      Examples:
        | what                                              | first                         | second                       | kind                |
        | An import after a comment on its line             | /* a */ .import QtQuick as Q  | var a                        | object undefined    |
        | An import before a comment on its line            | .import QtQuick as Q // why   | var a                        | object undefined    |
        | An import where a comment ends                    | /* a                          | */ .import QtQuick as Q      | object undefined    |
        | An import that ends with a semicolon              | .import QtQuick as Q;         | var a                        | object undefined    |
        | An import with a statement after it               | .import QtQuick as Q; var a   | var b                        | object undefined    |
        | A library with a statement after the pragma       | .pragma library var Q = 1     | var b                        | number undefined    |
        | An import inside a comment is none                | /*                            | .import QtQuick as Q */      | undefined object    |
        | A pragma inside a comment is none                 | /*                            | .pragma library */           | undefined object    |

    Scenario: A template keeps a line that reads as a directive
      Given the file "text.js":
        """js
        var text = `a
        .import QtQuick as Q
        b`
        function lines() { return text.split("\n").map((line) => line.trim()).join("|") }
        """
      And the QML:
        """qml
        import QtQuick
        import "text.js" as Lines
        Item {
          objectName: "root"
          property string lines: Lines.lines()
        }
        """
      Then the property "lines" of "root" is "a|.import QtQuick as Q|b"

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
    # read as a module, and runs as one, with both, everywhere.
    @qt-diverges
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

    # Qt 6.12.1 cannot read the file ("Expected token `;'"): its engine has no
    # `await`.
    @qt-diverges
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

    # A script may name something `await`, but nothing can follow a name as
    # `{`, `!` or, inside brackets, a call on the next line follows these: the
    # file is an error as a script, and none as a module.
    @qt-diverges
    Scenario Outline: A `.js` file whose `await` could be no script's name is an ECMAScript module: <kind>
      Given the file "ready.js":
        """js
        <line>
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

      Examples:
        | kind               | line                                                |
        | an object          | const answer = await { then(done) { done(42) } }    |
        | a `!`              | const answer = await !1                             |
        | a line in brackets | const answer = String(await\n Promise.resolve(42))   |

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
