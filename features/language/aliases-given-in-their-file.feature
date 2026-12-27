# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#property-aliases
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A file gives a value to an alias it declares
  A file can declare an alias of a property of an object in it and give that alias a value
  itself. The object can be given one for the same property where it is written. The alias's
  wins, whichever of the two is a binding, if the object is written inside the one that
  declares the alias. One that is written after it keeps its own.

  Background:
    Given the file "Box.qml":
      """qml
      import QtQuick
      Item { property real size: 1; property Item held }
      """

  Scenario Outline: The alias is given <alias>, the object <target>
    Given the file "Has.qml":
      """qml
      import QtQuick
      Item {
        id: own
        property real src: 20
        property string log: ""
        property alias a: box.size
        a: <alias>
        onAChanged: log += "own " + a + ";"
        Box { id: box; <target> }
      }
      """
    And the QML:
      """qml
      import QtQuick
      Has {
        objectName: "root"
        property string shown
        function show() { shown = a + " " + children[0].size }
        Component.onCompleted: show()
        onAChanged: log += "outside " + a + ";"
      }
      """
    Then the property "shown" of "root" is "<shown>"
    And the property "log" of "root" is "<told>"
    When the property "src" of "root" is set to 40
    And the method "show" of "root" is called
    Then the property "shown" of "root" is "<then>"
    And the log has no warnings

    Examples:
      | alias       | target             | shown | told               | then  |
      | 8           | size: 5            | 8 8   | own 8;             | 8 8   |
      | 8           | size: own.src / 2  | 8 8   | own 8;             | 8 8   |
      | 8           |                    | 8 8   | own 8;             | 8 8   |
      | own.src * 2 | size: 5            | 40 40 | own 40;outside 40; | 80 80 |
      | own.src * 2 | size: own.src / 2  | 40 40 | own 40;outside 40; | 80 80 |

  Scenario: Only the object is given a value, and the alias's handler is not told
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string log: ""
        property alias a: box.size
        onAChanged: log += a + ";"
        Box { id: box; size: 5 }
      }
      """
    Then the property "log" of "root" is ""
    When the property "a" of "root" is set to 6
    Then the property "log" of "root" is "6;"

  Scenario: The members of an object or a group the alias stands for
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: own
        objectName: "root"
        property real src: 20
        property alias label: t
        property alias edge: b.border
        property alias face: t.font
        label.text: "own"
        label.z: 4
        label.x: own.src
        edge.width: 3
        face.pixelSize: 20
        property string shown: [t.text, t.z, t.x, b.border.width, t.font.pixelSize].join(" ")
        Text { id: t; text: "its"; z: 2; x: 1; font.pixelSize: 10 }
        Rectangle { id: b; border.width: 2 }
      }
      """
    Then the property "shown" of "root" is "own 4 20 3 20"
    And the log has no warnings

  Scenario: An object, a list, and an alias of an alias
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property alias it: box.held
        it: Item { objectName: "own" }
        property alias kids: list.data
        kids: [ Item { objectName: "second" } ]
        property alias outer: inner.a
        outer: 9
        property string shown: [it.objectName, list.children.length, list.children[0].objectName, outer, last.size].join(" ")
        Box { id: box; held: Item { objectName: "its" } }
        Item { id: list; Item { objectName: "first" } }
        Item { id: inner; property alias a: last.size; a: 7 }
        Box { id: last; size: 5 }
      }
      """
    Then the property "shown" of "root" is "own 2 first 9 9"
    And the log has no warnings

  # The object an alias leads to is only sure to be there when what is
  # written in the alias's own object is.
  Scenario: The alias is declared on an object that is written before the one it leads to
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property alias shown: first.a
        Item { id: first; property alias a: box.size; a: 8 }
        Box { id: box; size: 5 }
      }
      """
    Then the property "shown" of "root" is 5

  Scenario Outline: A file that uses the component gives the alias and the property, <order>
    Given the file "Has.qml":
      """qml
      import QtQuick
      Box { id: own; property alias a: own.size }
      """
    And the QML:
      """qml
      import QtQuick
      Has { objectName: "root"; property real src: 2; <given> }
      """
    Then the property "size" of "root" is <size>

    Examples:
      | order                     | given              | size |
      | the alias first           | a: 3; size: 4      | 3    |
      | the property first        | size: 4; a: 3      | 3    |
      | the property by a binding | a: 3; size: src    | 3    |
      | the alias by a binding    | a: src; size: 4    | 2    |
