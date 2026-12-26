# Sources:
#   docs/ARCHITECTURE.md (section 5.4: the tiers a binding runs in)
#   features/language/own-names.feature (what a file's own names mean, which Qt answers the same)
# Qt has no such tiers, so this runs on Ljós only.
# https://github.com/hal-c2/ljos-ui/issues/1703

@ljos-only
Feature: A file's own names mean the same however its code runs
  Which property a name means does not depend on what runs the code: a
  binding run in place, one compiled ahead of time and a script all give
  the base file its own property, and everyone else the derived one.

  Background:
    Given the file "Base.qml":
      """qml
      import QtQuick
      Item {
        id: b
        property int p: 1
        property int twice: p * 2
        property int byId: b.p
        function sum(more: int): int { return p + b.p + more }
        property int summed: sum(100)
        function write(v: int) { p = v }
        function raise() { b.p += 1; p++ }
        property string row
        property int asked: 0
        Repeater {
          model: 1
          Item {
            property string seen: p + " " + b.p + " " + b.sum(100)
            onSeenChanged: b.row = seen
            property int asked: b.asked
            onAskedChanged: p = asked
          }
        }
      }
      """
    And the file "Derived.qml":
      """qml
      import QtQuick
      Base {
        id: d
        property int p: 5
        property int thrice: p * 3
      }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Derived { id: used }
        property string got: used.twice + " " + used.byId + " " + used.summed
        property string outside: used.p + " " + used.thrice
        property string row: used.row
        function write() { used.write(3) }
        function raise() { used.raise() }
        function writeRow() { used.asked = 7 }
        function writeOutside() { used.p = 6 }
      }
      """

  Rule: Bindings run in place agree with the script they stand for

    Background:
      Given the tier 1 cross-check is on

    Scenario: The base file's own property is read and written
      When "Main.qml" is loaded
      Then the property "got" of "root" is "2 1 102"
      And the property "outside" of "root" is "5 15"
      When the method "write" of "root" is called
      Then the property "got" of "root" is "6 3 106"
      When the method "raise" of "root" is called
      Then the property "got" of "root" is "10 5 110"
      When the method "writeOutside" of "root" is called
      Then the property "got" of "root" is "10 5 110"
      And the property "outside" of "root" is "6 18"
      And the log has no warning matching "tier 1 and tier 2 differ"

    Scenario: A delegate finds the base's property by its bare name alone
      When "Main.qml" is loaded
      Then the property "row" of "root" is "1 5 102"
      When the method "writeRow" of "root" is called
      Then the property "row" of "root" is "7 5 114"
      And the property "outside" of "root" is "5 15"
      And the log has no warning matching "tier 1 and tier 2 differ"

    Scenario: A script finds the property everyone does, whichever file calls it
      Given the file "names.js":
        """js
        .pragma library
        function read(o) { return o.p }
        function keyed(o, key) { return o[key] }
        """
      And the file "Asks.qml":
        """qml
        import QtQuick
        import "names.js" as Names
        Item {
          id: b
          property int p: 1
          property string handed: Names.read(b) + " " + Names.keyed(b, "p") + " " + b["p"] + " " + p
        }
        """
      And the file "Told.qml":
        """qml
        import QtQuick
        Asks {
          objectName: "told"
          property int p: 5
        }
        """
      When "Told.qml" is loaded
      Then the property "handed" of "told" is "5 5 1 1"
      And the log has no warning matching "tier 1 and tier 2 differ"

    Scenario: A var is given the base's list of objects itself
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
      And the file "Main.qml":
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
      When "Main.qml" is loaded
      And the method "act" of "root" is called
      Then the property "got" of "root" is "1 1 1 1 1, 2 2 2 2 2, 3 3 3"
      And the log has no warning matching "tier 1 and tier 2 differ"

  Rule: Code compiled ahead of time agrees with the script it stands for

    Background:
      Given the files are compiled ahead of time

    Scenario Outline: The base file's own property is read and written <how>
      Given <given>
      When "Main.qml" is loaded
      Then the property "got" of "root" is "2 1 102"
      When the method "write" of "root" is called
      Then the property "got" of "root" is "6 3 106"
      When the method "raise" of "root" is called
      Then the property "got" of "root" is "10 5 110"
      When the method "writeOutside" of "root" is called
      Then the property "got" of "root" is "10 5 110"
      And the property "outside" of "root" is "6 18"
      And the log has no warning matching "compiled code and the dynamic tiers differ"

      Examples:
        | how                          | given                                              |
        | under the cross-check        | the compiled code cross-check is on                |
        | without a JavaScript engine  | the program is built without the JavaScript engine |

    Scenario Outline: A delegate reads the base's property by its bare name <how>
      Given <given>
      When "Main.qml" is loaded
      Then the property "row" of "root" is "1 5 102"
      When the method "write" of "root" is called
      Then the property "row" of "root" is "3 5 106"
      And the log has no warning matching "compiled code and the dynamic tiers differ"

      Examples:
        | how                          | given                                              |
        | under the cross-check        | the compiled code cross-check is on                |
        | without a JavaScript engine  | the program is built without the JavaScript engine |

    # A model may give an unbound delegate a role of the name, so a bare name
    # it assigns to is looked for when the program runs, which is JavaScript's.
    Scenario: A delegate writes the base's property by its bare name
      Given the compiled code cross-check is on
      When "Main.qml" is loaded
      And the method "writeRow" of "root" is called
      Then the property "row" of "root" is "7 5 114"
      And the property "outside" of "root" is "5 15"
      And the log has no warning matching "compiled code and the dynamic tiers differ"

    Scenario Outline: A bound delegate reads and writes the base's property by its bare name <how>
      Given <given>
      And the file "Base.qml":
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          id: b
          property int p: 1
          property int twice: p * 2
          property int byId: b.p
          function sum(more: int): int { return p + b.p + more }
          property int summed: sum(100)
          function write(v: int) { p = v }
          function raise() { b.p += 1; p++ }
          property string row
          property int asked: 0
          Repeater {
            model: 1
            Item {
              property var both: [p, b.p]
              property string seen: p + " " + b.p + " " + b.sum(100) + " " + both[0] + " " + both[1]
              onSeenChanged: b.row = seen
              property var asked: b.asked
              onAskedChanged: p = asked
            }
          }
        }
        """
      When "Main.qml" is loaded
      Then the property "row" of "root" is "0 5 100 0 5"
      When the method "writeRow" of "root" is called
      Then the property "row" of "root" is "7 5 114 7 5"
      And the property "outside" of "root" is "5 15"
      And the log has no warning matching "compiled code and the dynamic tiers differ"

      Examples:
        | how                          | given                                              |
        | under the cross-check        | the compiled code cross-check is on                |
        | without a JavaScript engine  | the program is built without the JavaScript engine |

    # Each of these bindings is one name of a type the file declares, which is
    # the code that asks for the property once, before it runs.
    Scenario Outline: A bound delegate's typed bindings read the base's properties by their bare names <how>
      Given <given>
      And the file "Base.qml":
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          id: b
          property int p: 1
          property bool on: true
          property string named: "base"
          function write(v: int) { p = v; on = !on; named = "written" }
          property string row
          Repeater {
            model: 1
            Item {
              property int bare: p
              property int byId: b.p
              property bool off: !on
              property string called: named
              property string seen: bare + " " + byId + " " + off + " " + called
              onSeenChanged: b.row = seen
            }
          }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base {
          property int p: 5
          property bool on: false
          property int named: 7
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string row: used.row
          property string outside: used.p + " " + used.on + " " + used.named
          function write() { used.write(3) }
        }
        """
      When "Main.qml" is loaded
      Then the property "row" of "root" is "1 5 false base"
      When the method "write" of "root" is called
      Then the property "row" of "root" is "3 5 true written"
      And the property "outside" of "root" is "5 false 7"
      And the log has no warning matching "compiled code and the dynamic tiers differ"

      Examples:
        | how                          | given                                              |
        | under the cross-check        | the compiled code cross-check is on                |
        | without a JavaScript engine  | the program is built without the JavaScript engine |

    Scenario: A var is given the base's list of objects by compiled code
      Given the compiled code cross-check is on
      And the file "Lists.qml":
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
      And the file "Main.qml":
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
      When "Main.qml" is loaded
      And the method "act" of "root" is called
      Then the property "got" of "root" is "1 1 1 1 1, 2 2 2 2 2, 3 3 3"
      And the log has no warning matching "compiled code and the dynamic tiers differ"

    Scenario Outline: A script finds the property everyone does <how>
      Given <given>
      And the file "names.ts":
        """ts
        export interface Held { p: number }
        export function read(o: Held): number { return o.p }
        export function keyed(o: Held, key: keyof Held): number { return o[key] }
        """
      And the file "Asks.qml":
        """qml
        import QtQuick
        import "names.ts" as Names
        Item {
          id: b
          property int p: 1
          property string handed: Names.read(b) + " " + Names.keyed(b, "p") + " " + b["p"] + " " + p
        }
        """
      And the file "Told.qml":
        """qml
        import QtQuick
        Asks {
          objectName: "told"
          property int p: 5
        }
        """
      When "Told.qml" is loaded
      Then the property "handed" of "told" is "5 5 1 1"
      And the log has no warning matching "compiled code and the dynamic tiers differ"

      Examples:
        | how                          | given                                              |
        | under the cross-check        | the compiled code cross-check is on                |
        | without a JavaScript engine  | the program is built without the JavaScript engine |

    # `tint` keeps a `Map`, so it stays a script, and what it gives is not
    # known until it is called. Putting a colour in a text is then the
    # script's to do: it takes over from compiled code half way.
    Scenario: The script that takes over from compiled code finds the same properties
      Given the compiled code cross-check is off
      And the file "Base.qml":
        """qml
        import QtQuick
        Item {
          id: b
          property real p: 1
          property int calls: 0
          property string said
          property string shown: "is " + b.tint(p) + " " + p + " " + b.p
          function tint(red: real): color {
            const tints = new Map()
            tints.set("it", Qt.rgba(red, 0, 0, 1))
            return tints.get("it") ?? "blue"
          }
          function counted(red: real): color {
            p -= 1
            b.calls++
            return b.tint(red)
          }
          function say() { said = "is " + b.counted(p) + " " + p + " " + b.p }
        }
        """
      And the file "Derived.qml":
        """qml
        import QtQuick
        Base { property real p: 0.2 }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Derived { id: used }
          property string shown: used.shown
          property string said: used.said + ", " + used.calls
          property real outside: used.p
          function say() { used.say() }
        }
        """
      When "Main.qml" is loaded
      Then the property "shown" of "root" is "is #ff0000 1 1"
      When the method "say" of "root" is called
      Then the property "said" of "root" is "is #ff0000 0 0, 1"
      And the property "shown" of "root" is "is #000000 0 0"
      And the property "outside" of "root" is 0.2
      And the log has no warning matching "compiled code stopped"
