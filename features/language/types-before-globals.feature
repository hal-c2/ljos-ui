# Sources:
#   https://doc.qt.io/qt-6/qtqml-documents-scope.html
#   https://doc.qt.io/qt-6/qtqml-javascript-hostenvironment.html
#   https://github.com/hal-c2/ljos-ui/issues/1893
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A type in a file's sight comes before the JavaScript global of its name
  A project may have a `Map.qml` or a `Date.qml`. In a file that sees it
  the name is the type, as every other type's is: its enums are read
  through it, and `instanceof` asks for it. JavaScript's own `Map` is then
  not to be had there, and stays what it was in the files that see no such
  type.

  Rule: The type is what the name reads

    Scenario Outline: <name>.qml beside the file is what <name> reads
      Given the file "<name>.qml":
        """qml
        import QtQuick
        Item { enum Kind { Road, Satellite } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int kind: <name>.Satellite
          property bool same: made instanceof <name>
          property bool other: root instanceof <name>
          property string asked: typeof <name>
          property int handled
          <name> { id: made }
          Component.onCompleted: handled = <name>.Satellite
        }
        """
      Then the property "kind" of "root" is 1
      And the property "same" of "root" is true
      And the property "other" of "root" is false
      And the property "asked" of "root" is "object"
      And the property "handled" of "root" is 1

      Examples:
        | name           |
        | Map            |
        | Date           |
        | Set            |
        | Object         |
        | Math           |
        | Error          |
        | Promise        |
        | Symbol         |
        | XMLHttpRequest |

    Scenario Outline: With a Date.qml beside the file, <what>
      Given the file "Date.qml":
        """qml
        import QtQuick
        Item { enum Kind { Road, Satellite } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          function tried(f) { try { return String(f()) } catch (e) { return e.name } }
          property string bound: tried(() => <expression>)
          property string handled
          Component.onCompleted: handled = tried(() => <expression>)
        }
        """
      Then the property "bound" of "root" is "<out>"
      And the property "handled" of "root" is "<out>"

      Examples:
        | what                                    | expression          | out       |
        | new Date() is a TypeError               | new Date()          | TypeError |
        | the global's functions are not there    | typeof Date.now     | undefined |
        | its key is read by its name as a string | Date["Satellite"]   | 1         |
        | a parameter of the name comes before it | ((Date) => Date)(3) | 3         |

    Scenario: A type another directory gives is the name's too
      Given the file "Bits/qmldir":
        """
        module Bits
        Date 1.0 Date.qml
        Math 1.0 math.js
        """
      And the file "Bits/Date.qml":
        """qml
        import QtQuick
        Item { enum Kind { Road, Satellite } }
        """
      And the file "Bits/math.js":
        """js
        function max(a, b) { return "mine" }
        """
      And the file "Plain.qml":
        """qml
        import QtQuick
        Item { property string out: typeof Date.now + " " + Math.max(1, 2) }
        """
      And the QML:
        """qml
        import QtQuick
        import Bits
        Item {
          objectName: "root"
          property int kind: Date.Satellite
          property string most: Math.max(1, 2)
          property string elsewhere: plain.out
          Plain { id: plain }
        }
        """
      Then the property "kind" of "root" is 1
      And the property "most" of "root" is "mine"
      And the property "elsewhere" of "root" is "function 2"

    Scenario: The name of an import comes before the global
      Given the file "bits/Road.qml":
        """qml
        import QtQuick
        Item { enum Kind { Dirt, Paved } }
        """
      And the file "plain.js":
        """js
        function size() { return "mine" }
        """
      And the QML:
        """qml
        import QtQuick
        import "bits" as Date
        import "plain.js" as Set
        Item {
          objectName: "root"
          property int kind: Date.Road.Paved
          property string size: Set.size()
        }
        """
      Then the property "kind" of "root" is 1
      And the property "size" of "root" is "mine"

    Scenario: An inline component comes before the global
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          component Map: Item { }
          property string asked: typeof Map
          property bool same: made instanceof Map
          Map { id: made }
        }
        """
      Then the property "asked" of "root" is "object"
      And the property "same" of "root" is true

  Rule: A script reads what its importer does, unless it stands alone

    Scenario Outline: With a Date.qml beside the importer, <what> reads <reads>
      Given the file "Date.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "<file>":
        """js
        <text>
        """
      And the QML:
        """qml
        import QtQuick
        import "<file>" as Script
        Item {
          objectName: "root"
          property string asked: Script.asked()
        }
        """
      Then the property "asked" of "root" is "<asked>"

      Examples:
        | what      | file      | text                                                    | reads      | asked    |
        | a script  | plain.js  | function asked() { return typeof Date }                 | the type   | object   |
        | a library | shared.js | .pragma library; function asked() { return typeof Date } | the global | function |
        | a module  | logic.mjs | export function asked() { return typeof Date }          | the global | function |
