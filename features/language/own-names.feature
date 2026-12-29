# Sources:
#   https://doc.qt.io/qt-6/qtqml-documents-scope.html
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html
#   https://doc.qt.io/qt-6/qtqml-documents-definetypes.html
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1703

@qt-parity
Feature: A file's own names mean the properties that file can see
  A file may be the base of another one, and the other one may declare a
  property under a name the base file already uses for its own. The object
  then has both. The base file was written without knowing of the second:
  its code goes on reading and writing its own. The derived file, and
  whoever uses it, has the derived one.

  Rule: The base file's code reads and writes its own property

    Scenario: Each file's bindings read the property that file declares
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: base
          property int p: 1
          property string baseReads: [p, base.p, this.p, base["p"]].join(" ")
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base {
          id: derived
          property int p: 5
          property string derivedReads: [p, derived.p, this.p, derived["p"]].join(" ")
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: [used.baseReads, used.derivedReads, used.p, used["p"]].join(", ")
        }
        """
      Then the property "got" of "root" is "1 1 1 1, 5 5 5 5, 5, 5"

    Scenario Outline: The base file's <how> changes its own property only
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: base
          property int p: 1
          property int twice: p * 2
          function write() { <write> }
          function read() { return p + " " + twice }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5; property int thrice: p * 3 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          function write() { used.write(); got = used.read() + ", " + used.p + " " + used.thrice }
          Derived { id: used }
        }
        """
      When the method "write" of "root" is called
      Then the property "got" of "root" is "<own>, 5 15"

      Examples:
        | how                         | write                               | own   |
        | write by the bare name      | p = 3                               | 3 6   |
        | write through its id        | base.p = 3                          | 3 6   |
        | write through this          | this.p = 3                          | 3 6   |
        | write by a computed name    | base["p"] = 3                       | 3 6   |
        | addition by the bare name   | p += 9                              | 10 20 |
        | addition through its id     | base.p += 9                         | 10 20 |
        | increment by the bare name  | p++                                 | 2 4   |
        | increment through its id    | ++base.p                            | 2 4   |
        | binding by the bare name    | p = Qt.binding(() => 7)             | 7 14  |
        | binding through its id      | base.p = Qt.binding(() => 7)        | 7 14  |
        | write from an inner closure | [4].forEach(function(n) { p = n })  | 4 8   |

    Scenario: The derived file and an outside file write the derived property
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item { property int p: 1; function read() { return p } }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5; function write() { p += 1 } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          Derived { id: given; p: 50 }
          property string got
          function write() {
            used.write()
            used.p *= 2
            got = [used.read(), used.p, given.read(), given.p].join(" ")
          }
        }
        """
      When the method "write" of "root" is called
      Then the property "got" of "root" is "1 12 1 50"

    Scenario: A binding follows the property of the file it is written in
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          property int p: 1
          property int twice: p * 2
          function change() { p = 4 }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5; property int thrice: p * 3 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got: [used.twice, used.thrice, used.p].join(" ")
          function changeBase() { used.change() }
          function changeDerived() { used.p = 6 }
          Derived { id: used }
        }
        """
      Then the property "got" of "root" is "2 15 5"
      When the method "changeDerived" of "root" is called
      Then the property "got" of "root" is "2 18 6"
      When the method "changeBase" of "root" is called
      Then the property "got" of "root" is "8 18 6"

    Scenario: A change is told to the handlers of the file whose property changed
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          property var seen: []
          property int p: 1
          onPChanged: seen.push("base " + p)
          function change() { p = 2 }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5; onPChanged: seen.push("derived " + p) }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Derived { id: used; onPChanged: seen.push("outside " + p) }
          function change() {
            used.seen = []
            used.change()
            used.p = 6
            got = used.seen.join(", ")
          }
        }
        """
      When the method "change" of "root" is called
      Then the property "got" of "root" is "base 2, derived 6, outside 6"

    Scenario: Children of the base file read and write the base's property
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: base
          property int p: 1
          property alias reads: child.reads
          function write() { child.write() }
          Item {
            id: child
            property string reads: [p, base.p, parent.p].join(" ")
            function write() { p += 1; base.p += 1; parent.p += 1 }
          }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: used.reads + ", " + used.p
          function write() { used.write() }
        }
        """
      Then the property "got" of "root" is "1 1 1, 5"
      When the method "write" of "root" is called
      Then the property "got" of "root" is "4 4 4, 5"

    Scenario: JavaScript's own functions read for the file that calls them
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: base
          property int p: 1
          function read() {
            const { p: taken } = base
            return [Reflect.get(base, "p"), taken, [base].map(o => o.p), ["p"].map(k => base[k])].join(" ")
          }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { id: derived; property int p: 5; function readDerived() { return [derived].map(o => o.p) } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: [used.read(), used.readDerived(), Reflect.get(used, "p")].join(", ")
        }
        """
      Then the property "got" of "root" is "1 1 1 1, 5, 5"

    Scenario: A function called later still reads its own file's property
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: base
          property int p: 1
          function reader() { return () => p + " " + base.p }
          property string later
          Timer { interval: 10; running: true; onTriggered: later = p + " " + base.p }
          Component.onCompleted: Qt.callLater(() => { p += 1; base.p += 1 })
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got
          Timer { interval: 50; running: true; onTriggered: got = [used.reader()(), used.later, used.p].join(", ") }
        }
        """
      When 200 milliseconds pass
      Then the property "got" of "root" is "3 3, 3 3, 5"

    Scenario: The base file finds a member only the derived file declares
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: base
          property int p: 1
          function read() { return p + " " + base.extra }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5; property int extra: 7 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: used.read()
        }
        """
      Then the property "got" of "root" is "1 7"

    Scenario: A var the base file gives its list of objects holds that list
      Given the file "Lists.qml":
        """qml
        import QtQml
        QtObject {
          id: b
          property list<QtObject> p: [QtObject {}]
          property var bound: p
          property var byId: b.p
          property var kept
          property var inside
          function hold() { kept = p; inside = { of: b.p } }
          function grow() { p.push(kept[0]) }
          function lengths(): string {
            return [p.length, bound.length, byId.length, kept.length, inside.of.length].join(" ")
          }
        }
        """
      And the file "Longer.qml":
        """qml
        import QtQml
        Lists {
          id: d
          property list<QtObject> p: [QtObject {}, QtObject {}, QtObject {}]
          property var own: p
          property var ownById: d.p
        }
        """
      And the QML:
        """qml
        import QtQml
        Longer {
          id: used
          objectName: "root"
          property string got
          function act() {
            hold()
            const before = lengths()
            grow()
            got = before + ", " + lengths() + ", " + own.length + " " + ownById.length + " " + used.p.length
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "got" of "root" is "1 1 1 1 1, 2 2 2 2 2, 3 3 3"

  Rule: What the base file makes finds the base's property by its bare name

    Scenario: A component of another file, placed in the base file
      Given the file "Inner.qml":
        """qml
        import QtQuick
        Item {
          property int seen: p
          function write() { p = 7 }
        }
        """
      And the file "Base.qml":
        """qml
        import QtQuick
        Item {
          property int p: 1
          readonly property string got: p + " " + inner.seen
          function write() { inner.write() }
          Inner { id: inner }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: used.got + ", " + used.p
          function write() { used.write() }
        }
        """
      Then the property "got" of "root" is "1 1, 5"
      When the method "write" of "root" is called
      Then the property "got" of "root" is "7 7, 5"

    Scenario: An object the base file makes from a text
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: b
          property int p: 1
          function make() { return Qt.createQmlObject("import QtQuick; Item { property int seen: p }", b) }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property int got: used.make().seen
        }
        """
      Then the property "got" of "root" is 1

    Scenario: A script the base file imports
      Given the file "names.js":
        """js
        function read() { return p }
        function write(v) { p = v }
        """
      And the file "Base.qml":
        """qml
        import QtQuick
        import "names.js" as Names
        Item {
          property int p: 1
          function read() { return p + " " + Names.read() }
          function write() { Names.write(7) }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          function run() { got = used.read(); used.write(); got += ", " + used.read() + ", " + used.p }
          Derived { id: used }
        }
        """
      When the method "run" of "root" is called
      Then the property "got" of "root" is "1 1, 7 7, 5"

    Scenario: The object a bare name was found on is the object itself
      Given the file "same.js":
        """js
        function same() { return (receiver() === receiver()) + " " + (receiver() === b) }
        """
      And the file "Base.qml":
        """qml
        import QtQuick
        import "same.js" as Same
        Item {
          id: b
          property int p: 1
          property var receiver: function () { return this }
          function g() { return p }
          function same() { return Same.same() + ", " + (g === g) + " " + (g === b.g) + " " + g() }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          function run() { got = used.same() }
          Derived { id: used }
        }
        """
      When the method "run" of "root" is called
      Then the property "got" of "root" is "true true, true true 1"

  Rule: Everyone else has the derived property

    Scenario: Another object of the base file's type
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          property int p: 1
          function readOf(other) { return other.p }
          function own() { return p }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Base { id: plain }
          Derived { id: used }
          property string got: plain.readOf(used) + " " + used.own()
        }
        """
      Then the property "got" of "root" is "5 1"

    Scenario Outline: A value given <where> is the derived property's
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          property int p: 1
          readonly property int own: p
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string got
          function show(made) { got = made.own + " " + made.p }
          Component { id: comp; Derived {} }
          Component { id: written; Derived { p: 9 } }
          Loader { id: loader; onLoaded: root.show(item) }
          function run() { <give> }
        }
        """
      When the method "run" of "root" is called
      Then the property "got" of "root" is "1 9"

      Examples:
        | where           | give                                      |
        | where it is used | show(written.createObject(root))         |
        | to createObject | show(comp.createObject(root, {p: 9}))     |
        | to a Loader     | loader.setSource("Derived.qml", {p: 9})  |

    Scenario: The change signal the base file names in its code
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: b
          property int p: 1
          property int heard: 0
          function change() { p += 1 }
          Component.onCompleted: b.pChanged.connect(() => { heard += 1 })
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property int got: used.heard
          function changeBase() { used.change() }
          function changeDerived() { used.p += 1 }
        }
        """
      When the method "changeBase" of "root" is called
      Then the property "got" of "root" is 0
      When the method "changeDerived" of "root" is called
      Then the property "got" of "root" is 1

  Rule: Each of several files has its own

    Scenario: Three files that declare one name each read and write their own
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item { id: b; property int p: 1; property string one: p + " " + b.p; function add1() { p += 1; b.p += 1 } }
        """
      And the file "Middle.qml":
        """qml
        import QtQuick
        Base { id: m; property int p: 5; property string two: p + " " + m.p; function add2() { p += 1; m.p += 1 } }
        """
      And the file "Top.qml":
        """qml
        import QtQuick
        Middle { id: t; property int p: 9; property string three: p + " " + t.p; function add3() { p += 1; t.p += 1 } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Top { id: used }
          property string got: [used.one, used.two, used.three, used.p].join(", ")
          function add() { used.add1(); used.add2(); used.add3() }
        }
        """
      Then the property "got" of "root" is "1 1, 5 5, 9 9, 9"
      When the method "add" of "root" is called
      Then the property "got" of "root" is "3 3, 7 7, 11 11, 11"

    Scenario: A file between gives the value of the property it can see
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item { property int p: 1; property int q: 2; property int sum: p + q }
        """
      And the file "Middle.qml":
        """qml
        import QtQuick
        Base { p: 10; q: p + 1 }
        """
      And the file "Top.qml":
        """qml
        import QtQuick
        Middle { property int p: 5; property int q: 6 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Top { id: used }
          property string got: [used.sum, used.p, used.q].join(" ")
        }
        """
      Then the property "got" of "root" is "21 5 6"

    Scenario: An inline component keeps its own property
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          component Plain: Item {
            id: plain
            property int p: 1
            property string reads: [p, plain.p, this.p].join(" ")
            function add() { p += 1; plain.p += 1 }
          }
          component More: Plain { property int p: 5; property string moreReads: p + "" }
          More { id: used }
          property string got: [used.reads, used.moreReads, used.p].join(", ")
          function add() { used.add() }
        }
        """
      Then the property "got" of "root" is "1 1 1, 5, 5"
      When the method "add" of "root" is called
      Then the property "got" of "root" is "3 3 3, 5, 5"

    Scenario: A delegate in the base file finds the base's property by its bare name
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: base
          property int p: 1
          property var seen: []
          Repeater { model: 1; Item { Component.onCompleted: { p += 1; base.seen.push(p) } } }
          Loader { sourceComponent: Item { Component.onCompleted: { p += 1; base.seen.push(p) } } }
          function read() { return seen.join(" ") + ", " + p }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Derived { id: used }
          Component.onCompleted: got = used.read() + ", " + used.p
        }
        """
      Then the property "got" of "root" is "2 3, 3, 5"

    Scenario: A script library sees the derived property
      Given the file "lib.js":
        """js
        .pragma library
        function read(o) { return o.p }
        function keyed(o, key) { return o[key] }
        """
      And the file "Base.qml":
        """qml
        import QtQuick
        import "lib.js" as Lib
        Item {
          id: base
          property int p: 1
          function read() { return [p, Lib.read(base), Lib.keyed(base, "p"), base["p"]].join(" ") }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: used.read()
        }
        """
      Then the property "got" of "root" is "1 5 5 1"

  Rule: What the derived file declares may be of another kind

    Scenario: A derived property of another type leaves the base's own
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item { id: b; property int p: 1; function read() { return typeof p + " " + (p + 1) + " " + (b.p + 1) } }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property string p: "text"; function readDerived() { return typeof p + " " + p } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: [used.read(), used.readDerived(), used.p].join(", ")
        }
        """
      Then the property "got" of "root" is "number 2 2, string text, text"

    Scenario Outline: <what> over a base's property leaves the base its own
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item { id: b; property int f: 1; function read() { return [typeof f, f, typeof b.f, b.f].join(" ") } }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base {
          id: d
          <declares>
          function readDerived() { return typeof f + " " + typeof d.f }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: [used.read(), used.readDerived(), typeof used.f, used.read()].join(", ")
        }
        """
      Then the property "got" of "root" is "number 1 number 1, function function, function, number 1 number 1"

      Examples:
        | what       | declares                     |
        | A function | function f() { return "f" }  |
        | A signal   | signal f(int n)              |

    Scenario: A derived function over a base's property is one function
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item { id: b; property int f: 7; property int calls: 0; function read() { return f + " " + b.f } }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { function f() { calls++ } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          property int calls: used.calls
          function run() {
            got = used.read() + ", " + (used.f === used.f) + ", " + used.read()
            Qt.callLater(used.f)
            Qt.callLater(used.f)
          }
          Derived { id: used }
        }
        """
      When the method "run" of "root" is called
      Then the property "got" of "root" is "7 7, true, 7 7"
      When 100 milliseconds pass
      Then the property "calls" of "root" is 1

    Scenario: A derived function is the one the base file calls
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: base
          function f() { return "base" }
          property string bound: f()
          function read() { return [f(), base.f(), this.f(), bound].join(" ") }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { function f() { return "derived" } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Base { id: plain }
          Derived { id: used }
          property string got: plain.read() + ", " + used.read()
        }
        """
      Then the property "got" of "root" is "base base base base, derived derived derived derived"

    Scenario Outline: A derived property over a base's <what> is what the base file finds
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: b
          <declares>
          function read() { return [typeof f, f, typeof b.f, b.f].join(" ") }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int f: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: used.read()
        }
        """
      Then the property "got" of "root" is "number 5 number 5"

      Examples:
        | what     | declares                       |
        | function | function f() { return "base" } |
        | signal   | signal f(int n)                |

    Scenario: A derived signal over a base's function is what the base file emits
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: b
          function f(n) { return "base" }
          function call() { f(1); b.f(2) }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { signal f(int n); property var seen: []; onF: (n) => seen.push(n) }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Derived { id: used }
          Component.onCompleted: { used.call(); got = used.seen.join(" ") }
        }
        """
      Then the property "got" of "root" is "1 2"

    Scenario: A property over one the native type has
      Given the file "Base.qml":
        """qml
        import QtQuick
        Rectangle { id: base; radius: 2; function read() { return radius + " " + base.radius } }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property real radius: 9 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: used.read() + ", " + used.radius
        }
        """
      Then the property "got" of "root" is "2 2, 9"

    Scenario: The members of a value belong to the property the file sees
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: base
          property font f: Qt.font({ pixelSize: 11 })
          function grow() { f.pixelSize += 1; base.f.pixelSize += 1 }
          function read() { return f.pixelSize + " " + base.f.pixelSize }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property font f: Qt.font({ pixelSize: 55 }) }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Derived { id: used }
          Component.onCompleted: { used.grow(); got = used.read() + ", " + used.f.pixelSize }
        }
        """
      Then the property "got" of "root" is "13 13, 55"

    Scenario Outline: One member of the base's value given by <what> leaves the others following
      Given the file "names.js":
        """js
        function write() { face.italic = true }
        """
      And the file "Base.qml":
        """qml
        import QtQuick
        import "names.js" as Names
        Item {
          id: b
          property real n: 12
          property bool on: false
          property font face
          face.pixelSize: n
          readonly property string own: face.pixelSize + " " + face.italic
          <base>
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base {
          property font face
          face.pixelSize: n * 2
          readonly property string theirs: face.pixelSize + " " + face.italic
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: used.own + ", " + used.theirs
          function give() { used.on = true }
          function grow() { used.n = 24 }
        }
        """
      When the method "give" of "root" is called
      Then the property "got" of "root" is "12 true, 24 false"
      When the method "grow" of "root" is called
      Then the property "got" of "root" is "24 true, 48 false"

      Examples:
        | what                              | base                                                                                |
        | its bare name                     | onOnChanged: face.italic = true                                                     |
        | the object's id                   | onOnChanged: b.face.italic = true                                                   |
        | a variable that holds the value   | onOnChanged: { const f = face; f.italic = true }                                    |
        | Qt.binding                        | onOnChanged: face.italic = Qt.binding(() => b.on)                                   |
        | a script file's bare name         | onOnChanged: Names.write()                                                          |
        | a state                           | states: State { when: b.on; PropertyChanges { b.face.italic: true } }               |
        | a state's change with a target    | states: State { when: b.on; PropertyChanges { target: b; face.italic: true } }      |
        | a Binding                         | Binding { target: b; property: "face.italic"; value: true; when: b.on }             |

    Scenario: An alias stands for the property of the file it is written in
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item { id: b; property int p: 1; property alias own: b.p; function read() { return p } }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { id: d; property int p: 5; property alias derived: d.p }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property alias outside: used.p
          property string got: [used.own, used.derived, outside].join(" ")
          function write() { used.own = 3; used.derived = 7; got = [used.read(), used.p, outside].join(" ") }
          Derived { id: used }
        }
        """
      Then the property "got" of "root" is "1 5 5"
      When the method "write" of "root" is called
      Then the property "got" of "root" is "3 7 7"

    Scenario Outline: "<base>" in the base file and "<derived>" in the derived one, given <given>
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item { <base>; function read() { return m } }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { <derived> }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Component.onCompleted: {
            const o = Qt.createComponent("Derived.qml").createObject(this, <given>)
            got = o ? o.read() + " " + o.m : "not made"
          }
        }
        """
      Then the property "got" of "root" is "<got>"

      Examples: What one file requires, the other file's property does not answer for
        | base                    | derived                 | given    | got      |
        | property int m: 1       | required property int m | {}       | not made |
        | property int m: 1       | required property int m | { m: 4 } | 1 4      |
        | required property int m | property int m: 2       | {}       | not made |
        | required property int m | property int m: 2       | { m: 4 } | not made |
        | required property int m | required property int m | { m: 4 } | not made |
        | required property int m | m: 3                    | {}       | 3 3      |

    Scenario: What an alias of an object leads to is the object its own file sees
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: b
          property Rectangle p: Rectangle { width: 1 }
          property alias own: b.p
          function read() { return p.width }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property Rectangle p: Rectangle { width: 5 } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got: [used.read(), used.own.width, used.p.width].join(" ")
          Derived { id: used; own.width: 3 }
        }
        """
      Then the property "got" of "root" is "3 3 5"

    Scenario: An alias through an object of a property goes through the one its own file sees
      Given the file "Sub.qml":
        """qml
        import QtQuick
        Item { property real open: 1 }
        """
      And the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: b
          property Sub sub: Sub { open: 2 }
          property alias open: b.sub.open
          function read() { return [open, sub.open].join(" ") }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property Sub sub: Sub { open: 5 } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got: [plain, given].map(o => [o.read(), o.open, o.sub.open].join(" ")).join(", ")
          function write() { plain.open = 7; given.sub.open = 8 }
          Derived { id: plain }
          Derived { id: given; open: 3 }
        }
        """
      Then the property "got" of "root" is "2 2 2 5, 3 3 3 5"
      When the method "write" of "root" is called
      Then the property "got" of "root" is "7 7 7 5, 3 3 3 8"

    Scenario: An alias of an object the base file has none of leads to none
      A value for a member of it is refused, and is not given to the derived
      file's object.
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item { id: b; property Rectangle p: null; property alias own: b.p }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property Rectangle p: Rectangle { width: 5 } }
        """
      And the file "Placed.qml":
        """qml
        import QtQuick
        Derived { own.width: 3 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got: used.own + " " + used.p.width
          Derived { id: used }
          Loader { objectName: "loader"; source: "Placed.qml" }
        }
        """
      When 50 milliseconds pass
      Then the property "got" of "root" is "null 5"
      And the property "item" of "loader" is null
      And the log has a warning matching "Placed.qml:2:19: Cannot set properties on own as it is null$"

    Scenario Outline: <what> in the derived file
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          <base> p: 1
          function write() { try { p = 3 } catch (e) { return "refused" } return p }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base {
          <derived> p: 5
          function writeDerived() { try { p = 6 } catch (e) { return "refused" } return p }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Derived { id: used }
          Component.onCompleted: got = [used.write(), used.writeDerived(), used.p].join(", ")
        }
        """
      Then the property "got" of "root" is "<got>"

      Examples:
        | what                             | base                  | derived               | got           |
        | A readonly property over another | property int          | readonly property int | 3, refused, 5 |
        | A property over a readonly one   | readonly property int | property int          | refused, 6, 6 |

  Rule: What names a property acts on the one its own file sees

    Scenario Outline: A state's changes written in the <where> file
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item { id: b; property int p: 1; property string own: p + ""; <base> }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { id: d; property int p: 5; <derived> }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: used.own + " " + used.p
          function enter() { used.state = "on" }
          function leave() { used.state = "" }
        }
        """
      When the method "enter" of "root" is called
      Then the property "got" of "root" is "<on>"
      When the method "leave" of "root" is called
      Then the property "got" of "root" is "1 5"

      Examples:
        | where   | base                                                                   | derived                                                                | on   |
        | base    | states: State { name: "on"; PropertyChanges { target: b; p: 11 } }     |                                                                        | 11 5 |
        | base    | states: State { name: "on"; PropertyChanges { b.p: 12 } }              |                                                                        | 12 5 |
        | derived |                                                                        | states: State { name: "on"; PropertyChanges { target: d; p: 51 } }     | 1 51 |
        | derived |                                                                        | states: State { name: "on"; PropertyChanges { d.p: 52 } }              | 1 52 |

    Scenario Outline: <what> in the <where> file
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item { id: b; property int p: 1; property string own: p + ""; <base> }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { id: d; property int p: 5; <derived> }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: used.own + " " + used.p
        }
        """
      When 200 milliseconds pass
      Then the property "got" of "root" is "<got>"

      Examples:
        | what             | where   | base                                                                               | derived                                                                            | got  |
        | A Binding        | base    | Binding { target: b; property: "p"; value: 20 }                                    |                                                                                    | 20 5 |
        | A Binding        | derived |                                                                                    | Binding { target: d; property: "p"; value: 20 }                                    | 1 20 |
        | An animation     | base    | NumberAnimation { target: b; property: "p"; to: 30; duration: 50; running: true }  |                                                                                    | 30 5 |
        | An animation     | derived |                                                                                    | NumberAnimation { target: d; property: "p"; to: 30; duration: 50; running: true }  | 1 30 |
        | An animation on  | base    | NumberAnimation on p { to: 30; duration: 50 }                                      |                                                                                    | 30 5 |
        | An animation on  | derived |                                                                                    | NumberAnimation on p { to: 30; duration: 50 }                                      | 1 30 |
        | A PropertyAction | base    | PropertyAction { target: b; property: "p"; value: 40; running: true }              |                                                                                    | 40 5 |
        | A PropertyAction | derived |                                                                                    | PropertyAction { target: d; property: "p"; value: 40; running: true }              | 1 40 |

    Scenario Outline: A Behavior in the <where> file holds back only that file's property
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: b
          property int p: 0
          property string own: p + ""
          function change() { p = 100 }
          <base>
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 0; <derived> }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: used.own + " " + used.p
          function change() { used.change(); used.p = 100 }
        }
        """
      When the method "change" of "root" is called
      Then the property "got" of "root" is "<at once>"
      When 1500 milliseconds pass
      Then the property "got" of "root" is "100 100"

      Examples:
        | where   | base                                               | derived                                            | at once |
        | base    | Behavior on p { NumberAnimation { duration: 1000 } } |                                                    | 0 100   |
        | derived |                                                    | Behavior on p { NumberAnimation { duration: 1000 } } | 100 0   |

    Scenario: A transition animates the property its state changes
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: b
          property real p: 0
          property string own: p + ""
          states: State { name: "on"; PropertyChanges { target: b; p: 100 } }
          transitions: Transition { NumberAnimation { property: "p"; duration: 1000 } }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property real p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property real own: Number(used.own)
          property real derived: used.p
          function enter() { used.state = "on" }
        }
        """
      When the method "enter" of "root" is called
      And 500 milliseconds pass
      Then the property "own" of "root" is within 15 of 50
      And the property "derived" of "root" is 5
      When 1000 milliseconds pass
      Then the property "own" of "root" is 100
      And the property "derived" of "root" is 5

    Scenario: A Connections in the base file hears the derived property
      Given the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: b
          property int p: 1
          property int heard: 0
          function change() { p += 1 }
          Connections { target: b; function onPChanged() { heard += 1 } }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property int got: used.heard
          function changeBase() { used.change() }
          function changeDerived() { used.p += 1 }
        }
        """
      When the method "changeBase" of "root" is called
      Then the property "got" of "root" is 0
      When the method "changeDerived" of "root" is called
      Then the property "got" of "root" is 1

    Scenario Outline: <what> kept in a file of its own, placed <where>
      Given the file "Mover.qml":
        """qml
        import QtQuick
        <mover>
        """
      And the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: b
          property int p: 1
          readonly property int own: p
          function run() { <run> }
          <placed>
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property int p: 5 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string got: used.own + " " + used.p
          function run() { used.run() }
        }
        """
      When the method "run" of "root" is called
      And 200 milliseconds pass
      Then the property "got" of "root" is "<got>"

      Examples:
        | what         | where         | mover                                                | run                       | placed                                                                       | got  |
        | An animation | in the base   | NumberAnimation { property: "p"; to: 9; duration: 1 } | m.start()                 | Mover { id: m; target: b }                                                   | 9 5  |
        | An animation | in a delegate | NumberAnimation { property: "p"; to: 9; duration: 1 } | r.itemAt(0).m.start()     | Repeater { id: r; model: 1; Item { property alias m: m; Mover { id: m; target: b } } } | 1 9  |
        | A Binding    | in the base   | Binding { property: "p"; value: 9; when: false }      | m.when = true             | Mover { id: m; target: b }                                                   | 9 5  |
        | A Binding    | in a delegate | Binding { property: "p"; value: 9; when: false }      | r.itemAt(0).m.when = true | Repeater { id: r; model: 1; Item { property alias m: m; Mover { id: m; target: b } } } | 1 9  |
